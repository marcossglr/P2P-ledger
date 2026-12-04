use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use log::{info, warn};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::db::DbState;
use crate::services::binance::{
    apply_order_status_updates, current_timestamp_ms, fetch_c2c_orders_range,
    fetch_stale_order_status_updates, fetch_user_p2p_ads_with_creds, get_raw_credentials,
    load_stored_ads_with_stats, reconcile_closed_ads, save_ads_batch, save_orders_batch,
    P2PUserAd,
};

const RECONCILE_INTERVAL_SECS: u64 = 5 * 60; // Reconciliación completa (12h) cada 5 minutos
const ADS_POLL_INTERVAL_SECS: u64 = 10;      // Anuncios cada 10s cuando la pestaña está activa
const WAKE_COOLDOWN_SECS: u64 = 3;           // Cooldown mínimo entre wakes por focus/Alt+Tab

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrdersChangedEvent {
    pub sync_mode: String,
    pub new_orders: usize,
    pub updated_orders: usize,
    pub has_in_progress: bool,
    pub in_progress_count: usize,
    pub last_synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdsChangedEvent {
    pub ads: Vec<P2PUserAd>,
    pub synced_at: String,
    pub reason: String, // "POLL" | "ORDER_CHANGED" | "WAKE"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStatusEvent {
    pub syncing: bool,
    pub error: Option<String>,
    pub last_synced_at: Option<String>,
    pub sync_mode: Option<String>,
}

#[derive(Debug, Clone)]
struct PollerInner {
    interval_seconds: u64,
    ads_tab_active: bool,
    window_visible: bool,
    wake_requested: bool,
    force_reconcile: bool,
    reset_ads_fingerprint: bool,
    last_wake_at: Option<Instant>,
}

impl Default for PollerInner {
    fn default() -> Self {
        Self {
            interval_seconds: 15,
            ads_tab_active: false,
            window_visible: true,
            wake_requested: false,
            force_reconcile: true,
            reset_ads_fingerprint: true,
            last_wake_at: None,
        }
    }
}

pub struct PollerState {
    inner: Arc<(Mutex<PollerInner>, Condvar)>,
    pub is_syncing_orders: Arc<AtomicBool>,
}

impl Default for PollerState {
    fn default() -> Self {
        Self {
            inner: Arc::new((Mutex::new(PollerInner::default()), Condvar::new())),
            is_syncing_orders: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl PollerState {
    pub fn update_config(
        &self,
        interval_seconds: Option<u64>,
        ads_tab_active: Option<bool>,
        window_visible: Option<bool>,
    ) {
        let (lock, cvar) = &*self.inner;
        if let Ok(mut guard) = lock.lock() {
            let mut should_notify = false;

            if let Some(secs) = interval_seconds {
                if guard.interval_seconds != secs {
                    guard.interval_seconds = secs;
                    should_notify = true;
                }
            }

            if let Some(ads_active) = ads_tab_active {
                if guard.ads_tab_active != ads_active {
                    guard.ads_tab_active = ads_active;
                    if ads_active {
                        guard.reset_ads_fingerprint = true;
                        guard.wake_requested = true;
                    }
                    should_notify = true;
                }
            }

            if let Some(visible) = window_visible {
                if guard.window_visible != visible {
                    guard.window_visible = visible;
                    if visible {
                        should_notify = true;
                    }
                }
            }

            if should_notify {
                cvar.notify_all();
            }
        }
    }

    pub fn request_wake(&self, force_reconcile: bool, respect_cooldown: bool) {
        let (lock, cvar) = &*self.inner;
        if let Ok(mut guard) = lock.lock() {
            if respect_cooldown {
                if let Some(prev) = guard.last_wake_at {
                    if prev.elapsed() < Duration::from_secs(WAKE_COOLDOWN_SECS) {
                        return;
                    }
                }
            }
            guard.wake_requested = true;
            if force_reconcile {
                guard.force_reconcile = true;
                guard.reset_ads_fingerprint = true;
            }
            guard.last_wake_at = Some(Instant::now());
            cvar.notify_all();
        }
    }

    /// Intenta adquirir el candado atómico de sincronización de órdenes (evita solapamiento con sync manual).
    pub fn try_acquire_order_sync(&self) -> bool {
        self.is_syncing_orders
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    pub fn release_order_sync(&self) {
        self.is_syncing_orders.store(false, Ordering::SeqCst);
    }
}

/// Calcula el backoff exponencial ante HTTP 429 o errores de red: 5s -> 10s -> 20s -> 40s -> max 60s.
pub fn compute_backoff_secs(consecutive_errors: u32, is_rate_limit: bool) -> u64 {
    if consecutive_errors == 0 {
        return 0;
    }
    let exp = (consecutive_errors.saturating_sub(1)).min(4);
    let base = if is_rate_limit { 10u64 } else { 5u64 };
    (base.saturating_mul(1u64 << exp)).min(60)
}

/// Calcula el intervalo efectivo del próximo ciclo de órdenes según estado activo y errores.
pub fn compute_next_delay_secs(
    interval_seconds: u64,
    has_in_progress: bool,
    consecutive_errors: u32,
    is_rate_limit: bool,
) -> u64 {
    if interval_seconds == 0 {
        return 0;
    }
    let base = if has_in_progress {
        interval_seconds.min(5).max(1)
    } else {
        interval_seconds.max(1)
    };
    let backoff = compute_backoff_secs(consecutive_errors, is_rate_limit);
    base.max(backoff)
}

/// Firma determinista ligera de la lista de anuncios para emitir `binance:ads-changed`
/// únicamente cuando cambian precios, liquidez, estado o métricas vinculadas.
pub fn compute_ads_fingerprint(ads: &[P2PUserAd]) -> String {
    let mut parts = Vec::with_capacity(ads.len());
    for ad in ads {
        parts.push(format!(
            "{}:{}:{:.4}:{:.4}:{:.2}:{}:{}:{}",
            ad.adv_no,
            ad.status_code,
            ad.price,
            ad.surplus_amount,
            ad.dynamic_max_fiat,
            ad.stats.total_orders,
            ad.stats.in_progress_orders,
            ad.stats.completed_orders
        ));
    }
    parts.join("|")
}

/// Arranca el hilo en segundo plano del Poller de Binance vinculado al ciclo de vida de la app.
pub fn spawn_background_poller(app: AppHandle) {
    let poller_state = app.state::<PollerState>();
    let inner = Arc::clone(&poller_state.inner);
    let is_syncing_orders = Arc::clone(&poller_state.is_syncing_orders);

    std::thread::Builder::new()
        .name("binance-poller".to_string())
        .spawn(move || {
            info!("[Poller] Motor de sincronización en segundo plano iniciado (Rust + Push Events)");

            let mut last_orders_sync: Option<Instant> = None;
            let mut last_reconcile_at: Option<Instant> = None;
            let mut last_ads_sync: Option<Instant> = None;
            let mut last_ads_fingerprint: Option<String> = None;
            let mut last_in_progress_count: Option<usize> = None;
            let mut has_in_progress = false;
            let mut consecutive_errors: u32 = 0;
            let mut last_error_was_rate_limit = false;

            // Breve espera inicial para dejar que la ventana termine de montar listeners
            std::thread::sleep(Duration::from_millis(900));

            loop {
                // 1. Leer configuración actual y calcular cuánto dormir
                let (interval_secs, ads_active, visible, woke, force_rec, reset_fp) = {
                    let (lock, cvar) = &*inner;
                    let Ok(mut guard) = lock.lock() else {
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    };

                    // Calcular espera hasta el próximo evento debido
                    loop {
                        let wants_wake = guard.wake_requested;
                        let is_vis = guard.window_visible;
                        let int_s = guard.interval_seconds;
                        let ads_on = guard.ads_tab_active;

                        if wants_wake && is_vis {
                            break;
                        }

                        if !is_vis || (int_s == 0 && !ads_on) {
                            guard = match cvar.wait(guard) {
                                Ok(g) => g,
                                Err(poisoned) => poisoned.into_inner(),
                            };
                            continue;
                        }

                        let mut wait_dur = Duration::from_secs(60);

                        if int_s > 0 {
                            let order_delay = Duration::from_secs(compute_next_delay_secs(
                                int_s,
                                has_in_progress,
                                consecutive_errors,
                                last_error_was_rate_limit,
                            ));
                            let rem = match last_orders_sync {
                                None => Duration::ZERO,
                                Some(t) => order_delay.saturating_sub(t.elapsed()),
                            };
                            wait_dur = wait_dur.min(rem);
                        }

                        if ads_on {
                            let ads_delay = Duration::from_secs(
                                ADS_POLL_INTERVAL_SECS.max(compute_backoff_secs(
                                    consecutive_errors,
                                    last_error_was_rate_limit,
                                )),
                            );
                            let rem = match last_ads_sync {
                                None => Duration::ZERO,
                                Some(t) => ads_delay.saturating_sub(t.elapsed()),
                            };
                            wait_dur = wait_dur.min(rem);
                        }

                        if wait_dur.is_zero() {
                            break;
                        }

                        let (new_guard, _) = match cvar.wait_timeout(guard, wait_dur) {
                            Ok(res) => res,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        guard = new_guard;
                    }

                    let cfg = (
                        guard.interval_seconds,
                        guard.ads_tab_active,
                        guard.window_visible,
                        guard.wake_requested,
                        guard.force_reconcile,
                        guard.reset_ads_fingerprint,
                    );
                    guard.wake_requested = false;
                    guard.force_reconcile = false;
                    guard.reset_ads_fingerprint = false;
                    cfg
                };

                if !visible {
                    continue;
                }

                if reset_fp {
                    last_ads_fingerprint = None;
                }

                // 2. Comprobar credenciales rápidamente soltando el Mutex de SQLite
                let creds = {
                    let db_state = app.state::<DbState>();
                    let Ok(conn) = db_state.conn.lock() else {
                        continue;
                    };
                    get_raw_credentials(&conn).ok().flatten()
                };

                let Some((api_key, api_secret)) = creds else {
                    // Sin credenciales configuradas: resetear timestamps y dormir hasta que se configuren
                    last_orders_sync = Some(Instant::now());
                    last_ads_sync = Some(Instant::now());
                    continue;
                };

                if api_key.trim().is_empty() || api_secret.trim().is_empty() {
                    last_orders_sync = Some(Instant::now());
                    last_ads_sync = Some(Instant::now());
                    continue;
                }

                let mut orders_changed_this_tick = false;

                // 3. Ciclo de Órdenes (Carril rápido vs Reconciliación cada 5 min)
                let order_delay_secs = compute_next_delay_secs(
                    interval_secs,
                    has_in_progress,
                    consecutive_errors,
                    last_error_was_rate_limit,
                );
                let orders_due = interval_secs > 0
                    && (woke
                        || force_rec
                        || last_orders_sync
                            .map(|t| t.elapsed() >= Duration::from_secs(order_delay_secs))
                            .unwrap_or(true));

                if orders_due
                    && is_syncing_orders
                        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                        .is_ok()
                {
                    let needs_reconcile = force_rec
                        || last_reconcile_at
                            .map(|t| t.elapsed() >= Duration::from_secs(RECONCILE_INTERVAL_SECS))
                            .unwrap_or(true);
                    let fast_mode = !needs_reconcile;

                    let _ = app.emit(
                        "binance:sync-status",
                        &SyncStatusEvent {
                            syncing: true,
                            error: None,
                            last_synced_at: None,
                            sync_mode: Some(if fast_mode { "FAST" } else { "INCREMENTAL" }.to_string()),
                        },
                    );

                    let sync_outcome = run_poller_orders_cycle(&app, &api_key, &api_secret, fast_mode);
                    is_syncing_orders.store(false, Ordering::SeqCst);
                    last_orders_sync = Some(Instant::now());

                    match sync_outcome {
                        Ok(res) => {
                            consecutive_errors = 0;
                            last_error_was_rate_limit = false;
                            if !fast_mode {
                                last_reconcile_at = Some(Instant::now());
                            }
                            let active_changed = last_in_progress_count
                                .map(|prev| prev != res.in_progress_count)
                                .unwrap_or(res.in_progress_count > 0);
                            last_in_progress_count = Some(res.in_progress_count);
                            has_in_progress = res.has_in_progress;

                            let _ = app.emit(
                                "binance:sync-status",
                                &SyncStatusEvent {
                                    syncing: false,
                                    error: None,
                                    last_synced_at: Some(res.last_synced_at.clone()),
                                    sync_mode: Some(res.sync_mode.clone()),
                                },
                            );

                            if res.new_orders > 0 || res.updated_orders > 0 || active_changed {
                                orders_changed_this_tick = true;
                                let _ = app.emit(
                                    "binance:orders-changed",
                                    &OrdersChangedEvent {
                                        sync_mode: res.sync_mode,
                                        new_orders: res.new_orders,
                                        updated_orders: res.updated_orders,
                                        has_in_progress: res.has_in_progress,
                                        in_progress_count: res.in_progress_count,
                                        last_synced_at: res.last_synced_at,
                                    },
                                );
                            }
                        }
                        Err(err) => {
                            consecutive_errors = consecutive_errors.saturating_add(1);
                            let lower = err.to_lowercase();
                            last_error_was_rate_limit = lower.contains("429")
                                || lower.contains("rate limit")
                                || lower.contains("too many requests")
                                || lower.contains("-1003");
                            warn!(
                                "[Poller] Error sincronizando órdenes (intento #{}, backoff {}s): {}",
                                consecutive_errors,
                                compute_backoff_secs(consecutive_errors, last_error_was_rate_limit),
                                err
                            );
                            let _ = app.emit(
                                "binance:sync-status",
                                &SyncStatusEvent {
                                    syncing: false,
                                    error: Some(err),
                                    last_synced_at: None,
                                    sync_mode: None,
                                },
                            );
                        }
                    }
                }

                // 4. Ciclo de Mis Anuncios (si la pestaña está visible cada 10s, o inmediato tras cambio de orden)
                let ads_delay_secs = ADS_POLL_INTERVAL_SECS.max(compute_backoff_secs(
                    consecutive_errors,
                    last_error_was_rate_limit,
                ));
                let ads_due = orders_changed_this_tick
                    || (ads_active
                        && (woke
                            || reset_fp
                            || last_ads_sync
                                .map(|t| t.elapsed() >= Duration::from_secs(ads_delay_secs))
                                .unwrap_or(true)));

                if ads_due {
                    let reason = if orders_changed_this_tick {
                        "ORDER_CHANGED"
                    } else if woke {
                        "WAKE"
                    } else {
                        "POLL"
                    };

                    match run_poller_ads_cycle(&app, &api_key, &api_secret) {
                        Ok(enriched_ads) => {
                            last_ads_sync = Some(Instant::now());
                            let fp = compute_ads_fingerprint(&enriched_ads);
                            let changed = last_ads_fingerprint
                                .as_deref()
                                .map(|prev| prev != fp)
                                .unwrap_or(true);

                            if changed || orders_changed_this_tick {
                                last_ads_fingerprint = Some(fp);
                                let _ = app.emit(
                                    "binance:ads-changed",
                                    &AdsChangedEvent {
                                        ads: enriched_ads,
                                        synced_at: chrono::Utc::now().to_rfc3339(),
                                        reason: reason.to_string(),
                                    },
                                );
                            }
                        }
                        Err(err) => {
                            last_ads_sync = Some(Instant::now());
                            warn!("[Poller] Error sincronizando anuncios: {}", err);
                        }
                    }
                }
            }
        })
        .expect("No se pudo iniciar el hilo de binance-poller");
}

fn run_poller_orders_cycle(
    app: &AppHandle,
    api_key: &str,
    api_secret: &str,
    fast_mode: bool,
) -> Result<crate::services::binance::SyncResult, String> {
    let db_state = app.state::<DbState>();
    let (start_ms, sync_mode, stale_active_orders, known_unmasked_orders) = {
        let conn = db_state.conn.lock().map_err(|e| e.to_string())?;
        let now_ms = current_timestamp_ms() as i64;
        let full_range_ms = now_ms - (180 * 24 * 60 * 60 * 1000);

        let latest_ts: Option<i64> = conn
            .query_row(
                "SELECT MAX(create_timestamp) FROM binance_orders WHERE source = 'API'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(None);

        let (st_ms, mode) = if latest_ts.is_none() || latest_ts.unwrap_or(0) <= 0 {
            (full_range_ms, "FULL_180D".to_string())
        } else if fast_mode {
            let fast_window_ms = 30 * 60 * 1000;
            (std::cmp::max(full_range_ms, now_ms - fast_window_ms), "FAST".to_string())
        } else {
            let overlap_ms = 12 * 3600 * 1000;
            (std::cmp::max(full_range_ms, latest_ts.unwrap() - overlap_ms), "INCREMENTAL".to_string())
        };

        let stale_active: Vec<String> = conn
            .prepare(
                "SELECT order_number FROM binance_orders
                 WHERE source = 'API'
                   AND COALESCE(order_status, 'COMPLETED') NOT IN ('COMPLETED', 'CANCELLED', 'CANCELLED_BY_SYSTEM')
                   AND create_timestamp < ?1
                 ORDER BY create_timestamp DESC
                 LIMIT 25",
            )
            .and_then(|mut stmt| {
                let rows = stmt.query_map([st_ms], |row| row.get::<_, String>(0))?;
                Ok(rows.filter_map(|r| r.ok()).collect())
            })
            .unwrap_or_default();

        let known_unmasked: HashSet<String> = conn
            .prepare(
                "SELECT order_number FROM binance_orders
                 WHERE source = 'API'
                   AND create_timestamp >= ?1
                   AND counterparty IS NOT NULL
                   AND TRIM(counterparty) != ''
                   AND TRIM(counterparty) != '-'
                   AND instr(counterparty, '*') = 0",
            )
            .and_then(|mut stmt| {
                let rows = stmt.query_map([st_ms], |row| row.get::<_, String>(0))?;
                Ok(rows.filter_map(|r| r.ok()).collect())
            })
            .unwrap_or_default();

        (st_ms, mode, stale_active, known_unmasked)
    };

    let end_ms = current_timestamp_ms() as i64;
    let verify_access = sync_mode != "INCREMENTAL" && sync_mode != "FAST";
    let fetched = fetch_c2c_orders_range(
        api_key,
        api_secret,
        start_ms,
        end_ms,
        verify_access,
        &known_unmasked_orders,
        |_, _, _, _| {},
    )?;

    let fetched_ids: HashSet<&str> = fetched.iter().map(|o| o.order_number.as_str()).collect();
    let remaining_stale: Vec<String> = stale_active_orders
        .into_iter()
        .filter(|id| !fetched_ids.contains(id.as_str()))
        .collect();

    let stale_updates = if !remaining_stale.is_empty() {
        fetch_stale_order_status_updates(api_key, api_secret, &remaining_stale)
    } else {
        Vec::new()
    };

    let conn = db_state.conn.lock().map_err(|e| e.to_string())?;
    let mut sync_result = save_orders_batch(&conn, &fetched, start_ms, end_ms, &sync_mode)?;
    if !stale_updates.is_empty() {
        let refreshed = apply_order_status_updates(&conn, &stale_updates);
        sync_result.updated_orders += refreshed;
        let active_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM binance_orders WHERE COALESCE(order_status, 'COMPLETED') NOT IN ('COMPLETED', 'CANCELLED', 'CANCELLED_BY_SYSTEM')",
                [],
                |row| row.get(0),
            )
            .unwrap_or(sync_result.in_progress_count as i64);
        sync_result.in_progress_count = usize::try_from(active_count).unwrap_or(0);
        sync_result.has_in_progress = sync_result.in_progress_count > 0;
    }

    Ok(sync_result)
}

fn run_poller_ads_cycle(
    app: &AppHandle,
    api_key: &str,
    api_secret: &str,
) -> Result<Vec<P2PUserAd>, String> {
    let fetched_ads = fetch_user_p2p_ads_with_creds(Some((
        api_key.to_string(),
        api_secret.to_string(),
    )))?;

    let db_state = app.state::<DbState>();
    let conn = db_state.conn.lock().map_err(|e| e.to_string())?;
    if !fetched_ads.is_empty() {
        let _ = save_ads_batch(&conn, &fetched_ads);
    }
    let _ = reconcile_closed_ads(&conn, &fetched_ads);
    load_stored_ads_with_stats(&conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::binance::AdOrderStats;

    #[test]
    fn test_compute_backoff_secs_exponential_and_capped() {
        assert_eq!(compute_backoff_secs(0, false), 0);
        assert_eq!(compute_backoff_secs(1, false), 5);
        assert_eq!(compute_backoff_secs(2, false), 10);
        assert_eq!(compute_backoff_secs(3, false), 20);
        assert_eq!(compute_backoff_secs(4, false), 40);
        assert_eq!(compute_backoff_secs(5, false), 60);
        assert_eq!(compute_backoff_secs(10, false), 60);

        // Rate limit (HTTP 429) starts higher (10s) and caps at 60s
        assert_eq!(compute_backoff_secs(1, true), 10);
        assert_eq!(compute_backoff_secs(2, true), 20);
        assert_eq!(compute_backoff_secs(3, true), 40);
        assert_eq!(compute_backoff_secs(4, true), 60);
    }

    #[test]
    fn test_compute_next_delay_secs_accelerates_on_active_trades() {
        assert_eq!(compute_next_delay_secs(0, true, 0, false), 0);
        assert_eq!(compute_next_delay_secs(15, false, 0, false), 15);
        assert_eq!(compute_next_delay_secs(15, true, 0, false), 5);
        assert_eq!(compute_next_delay_secs(3, true, 0, false), 3);
        // Backoff overrides fast active cadence on consecutive errors
        assert_eq!(compute_next_delay_secs(15, true, 3, false), 20);
    }

    #[test]
    fn test_compute_ads_fingerprint_detects_price_and_surplus_changes() {
        let mut ad = P2PUserAd {
            adv_no: "ADV-1".to_string(),
            adv_type: "VENTA".to_string(),
            adv_type_raw: "SELL".to_string(),
            asset: "USDT".to_string(),
            fiat_unit: "VES".to_string(),
            price: 60.50,
            price_type: 1,
            price_floating_ratio: 100.0,
            surplus_amount: 500.0,
            init_amount: 1000.0,
            tradable_quantity: 500.0,
            fill_pct: 50.0,
            min_fiat: 1000.0,
            max_fiat: 30000.0,
            dynamic_max_fiat: 30000.0,
            status_code: "1".to_string(),
            status_label: "ACTIVO".to_string(),
            is_active: true,
            pay_time_limit: 15,
            classify: "mass".to_string(),
            trade_methods: vec!["Banesco".to_string()],
            trade_method_details: vec![],
            remarks: String::new(),
            auto_reply_msg: String::new(),
            buyer_kyc_limit: 0,
            buyer_reg_days_limit: 0,
            buyer_btc_position_limit: 0.0,
            create_time: 0,
            adv_update_time: 0,
            updated_at: String::new(),
            stats: AdOrderStats::default(),
        };

        let fp1 = compute_ads_fingerprint(&[ad.clone()]);
        let fp2 = compute_ads_fingerprint(&[ad.clone()]);
        assert_eq!(fp1, fp2);

        ad.surplus_amount = 420.0;
        let fp3 = compute_ads_fingerprint(&[ad]);
        assert_ne!(fp1, fp3);
    }
}
