use log::info;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use crate::db::DbState;
use crate::services::poller::PollerState;
use crate::services::binance::{
    get_saved_config, save_config, clear_config,
    get_raw_credentials, fetch_public_market_snapshot,
    fetch_binance_payment_methods, fetch_binance_crypto_assets,
    BinanceConfigResponse, FundingWalletResponse, SyncResult, SyncProgressEvent,
    PublicMarketSnapshot, BinancePaymentMethod, BinanceCryptoAsset, P2PUserAd,
    P2PAdDetailResponse,
};

#[derive(Debug, Deserialize)]
pub struct CredentialsPayload {
    pub api_key: String,
    pub api_secret: String,
}

#[derive(Debug, Deserialize)]
pub struct SyncOrdersPayload {
    pub api_key: Option<String>,
    pub api_secret: Option<String>,
    pub force_full_180d: Option<bool>,
    pub force_full_90d: Option<bool>,
    pub fast_mode: Option<bool>,
    pub days: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ManualFundingPayload {
    pub free: Option<f64>,
    pub locked: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PublicMarketConfig {
    pub fiat: String,
    pub asset: String,
    pub trade_type: String,
    pub payment_methods: Vec<String>,
    pub rows: usize,
}

#[derive(Debug, Deserialize)]
pub struct PublicMarketStatsQuery {
    pub asset: Option<String>,
    pub fiat: Option<String>,
    pub bank: Option<String>,
    pub amount: Option<f64>,
    pub only_merchants: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct PollerConfigPayload {
    pub interval_seconds: Option<u64>,
    pub ads_tab_active: Option<bool>,
    pub window_visible: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct PollerWakePayload {
    pub force_reconcile: Option<bool>,
    pub respect_cooldown: Option<bool>,
}

#[tauri::command]
pub fn set_poller_config(
    payload: PollerConfigPayload,
    poller: State<'_, PollerState>,
) -> Result<(), String> {
    poller.update_config(
        payload.interval_seconds,
        payload.ads_tab_active,
        payload.window_visible,
    );
    Ok(())
}

#[tauri::command]
pub fn trigger_poller_wake(
    payload: Option<PollerWakePayload>,
    poller: State<'_, PollerState>,
) -> Result<(), String> {
    let p = payload.unwrap_or(PollerWakePayload {
        force_reconcile: Some(false),
        respect_cooldown: Some(true),
    });
    poller.request_wake(
        p.force_reconcile.unwrap_or(false),
        p.respect_cooldown.unwrap_or(true),
    );
    Ok(())
}

#[tauri::command]
pub fn get_binance_config(state: State<'_, DbState>) -> Result<BinanceConfigResponse, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    get_saved_config(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_binance_config(
    payload: CredentialsPayload,
    state: State<'_, DbState>,
    poller: State<'_, PollerState>,
) -> Result<BinanceConfigResponse, String> {
    let k = payload.api_key.trim().to_string();
    let s = payload.api_secret.trim().to_string();
    if k.is_empty() || s.is_empty() {
        return Err("API Key y Secret Key son obligatorias".to_string());
    }

    let k_verify = k.clone();
    let s_verify = s.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::services::binance::verify_merchant_credentials(&k_verify, &s_verify)
    })
    .await
    .map_err(|e| format!("Error validando credenciales de comerciante: {}", e))??;

    let res = {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        save_config(&conn, &k, &s).map_err(|e| e.to_string())?;
        get_saved_config(&conn).map_err(|e| e.to_string())?
    };
    poller.request_wake(true, false);
    Ok(res)
}

#[tauri::command]
pub fn delete_binance_config(state: State<'_, DbState>) -> Result<BinanceConfigResponse, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    clear_config(&conn).map_err(|e| e.to_string())?;
    Ok(BinanceConfigResponse {
        configured: false,
        masked_api_key: String::new(),
    })
}

#[tauri::command]
pub async fn get_funding_wallet(state: State<'_, DbState>) -> Result<FundingWalletResponse, String> {
    info!("[Binance] Solicitando balance de la Funding Wallet (USDT)...");
    // 1. Obtener credenciales soltando el Mutex de SQLite de inmediato
    let creds = {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        crate::services::binance::get_raw_credentials(&conn).map_err(|e| e.to_string())?
    };

    // 2. Realizar la llamada HTTP a Binance en un hilo secundario sin retener el Mutex ni bloquear el IPC
    let res = tauri::async_runtime::spawn_blocking(move || {
        crate::services::binance::fetch_funding_asset_balance_with_creds(creds, "USDT")
    })
    .await
    .map_err(|e| format!("Error en tarea de funding wallet: {}", e))??;

    info!("[Binance] Balance obtenido ({}): Libre={:.2}, Bloqueado={:.2}, Total={:.2}", res.source, res.free, res.locked, res.total);
    Ok(res)
}

#[tauri::command]
pub fn set_funding_wallet_manual(payload: ManualFundingPayload) -> Result<FundingWalletResponse, String> {
    let free = payload.free.unwrap_or(0.0).max(0.0);
    let locked = payload.locked.unwrap_or(0.0).max(0.0);
    let total = free + locked;

    Ok(FundingWalletResponse {
        asset: "USDT".to_string(),
        free,
        locked,
        total,
        source: "MANUAL".to_string(),
        updated_at: chrono::Local::now().to_rfc3339(),
    })
}

struct OrderSyncGuard<'a>(&'a PollerState);

impl<'a> Drop for OrderSyncGuard<'a> {
    fn drop(&mut self) {
        self.0.release_order_sync();
    }
}

#[tauri::command]
pub async fn sync_binance_orders(
    app: AppHandle,
    payload: Option<SyncOrdersPayload>,
    state: State<'_, DbState>,
    poller: State<'_, PollerState>,
) -> Result<SyncResult, String> {
    if !poller.try_acquire_order_sync() {
        return Err("Ya hay una sincronización de órdenes en curso".to_string());
    }
    let _sync_guard = OrderSyncGuard(&poller);

    info!("[Binance] Iniciando sincronización de órdenes P2P con Binance...");
    let payload = payload.unwrap_or(SyncOrdersPayload {
        api_key: None,
        api_secret: None,
        force_full_180d: None,
        force_full_90d: None,
        fast_mode: None,
        days: None,
    });

    let force_full = payload.force_full_180d.unwrap_or(false) || payload.force_full_90d.unwrap_or(false);
    let fast_mode = payload.fast_mode.unwrap_or(false) && !force_full;

    let has_new_credentials = matches!(
        (&payload.api_key, &payload.api_secret),
        (Some(k), Some(s)) if !k.trim().is_empty() && !s.trim().is_empty()
    );

    // 1. Obtener credenciales, rango, órdenes activas rezagadas y caché de nicks sin retener el Mutex durante HTTP
    let (api_key, api_secret, start_ms, sync_mode, stale_active_orders, known_unmasked_orders) = {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;

        let (k, s) = if let (Some(k), Some(s)) = (&payload.api_key, &payload.api_secret) {
            if !k.trim().is_empty() && !s.trim().is_empty() {
                (k.trim().to_string(), s.trim().to_string())
            } else {
                return Err("Credenciales de API vacías".to_string());
            }
        } else {
            match get_raw_credentials(&conn).map_err(|e| e.to_string())? {
                Some(creds) => creds,
                None => return Err("No se han configurado credenciales de API de Binance".to_string()),
            }
        };

        let now_ms = crate::services::binance::current_timestamp_ms() as i64;
        let days_back = payload.days.unwrap_or(180).clamp(1, 180);
        let full_range_ms = now_ms - (days_back * 24 * 60 * 60 * 1000);

        let latest_ts: Option<i64> = conn
            .query_row(
                "SELECT MAX(create_timestamp) FROM binance_orders WHERE source = 'API'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(None);

        let (st_ms, mode) = if force_full || latest_ts.is_none() || latest_ts.unwrap_or(0) <= 0 {
            (full_range_ms, format!("FULL_{}D", days_back))
        } else if fast_mode {
            // Carril rápido: últimos 30 minutos (las órdenes activas más antiguas se refrescan vía stale_active_orders)
            let fast_window_ms = 30 * 60 * 1000;
            let fast_start = std::cmp::max(full_range_ms, now_ms - fast_window_ms);
            (fast_start, "FAST".to_string())
        } else {
            // Carril de reconciliación: últimas 12 horas
            let overlap_ms = 12 * 3600 * 1000;
            let inc_start = std::cmp::max(full_range_ms, latest_ts.unwrap() - overlap_ms);
            (inc_start, "INCREMENTAL".to_string())
        };

        // Detectar órdenes no terminales antiguas (ej. IN_APPEAL o TRADING > 30m) que quedaron antes de st_ms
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

        // Órdenes en la ventana que ya tienen nick completo en SQLite (evita re-consultar Merchant API listOrders)
        let known_unmasked: std::collections::HashSet<String> = conn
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

        (k, s, st_ms, mode, stale_active, known_unmasked)
    }; // <- AQUÍ SE LIBERA EL MUTEX DE SQLITE! La app sigue respondiendo sin congelarse.

    let _ = app.emit(
        "binance-sync-progress",
        &SyncProgressEvent {
            stage: "VALIDATING".to_string(),
            current_window: 0,
            total_windows: 1,
            percent: 5,
            orders_found: 0,
            message: "Verificando acceso de Comerciante P2P en Binance...".to_string(),
        },
    );

    if has_new_credentials {
        let k_verify = api_key.clone();
        let s_verify = api_secret.clone();
        let verify_res = tauri::async_runtime::spawn_blocking(move || {
            crate::services::binance::verify_merchant_credentials(&k_verify, &s_verify)
        })
        .await
        .map_err(|e| format!("Error validando credenciales de comerciante: {}", e))?;

        if let Err(err) = verify_res {
            let _ = app.emit(
                "binance-sync-progress",
                &SyncProgressEvent {
                    stage: "ERROR".to_string(),
                    current_window: 0,
                    total_windows: 1,
                    percent: 0,
                    orders_found: 0,
                    message: err.clone(),
                },
            );
            return Err(err);
        }

        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        save_config(&conn, &api_key, &api_secret).map_err(|e| e.to_string())?;
    }

    // 2. Descargar órdenes en un hilo secundario sin retener el Mutex de la base de datos
    let end_ms = crate::services::binance::current_timestamp_ms() as i64;
    let app_for_thread = app.clone();
    let api_key_clone = api_key.clone();
    let api_secret_clone = api_secret.clone();

    let verify_access = !has_new_credentials && sync_mode != "INCREMENTAL" && sync_mode != "FAST";

    let orders_res = tauri::async_runtime::spawn_blocking(move || {
        let fetched = crate::services::binance::fetch_c2c_orders_range(
            &api_key_clone,
            &api_secret_clone,
            start_ms,
            end_ms,
            verify_access,
            &known_unmasked_orders,
            move |cur_w, tot_w, found, msg| {
                let calculated_pct = 10 + (((cur_w as f64) / (tot_w as f64)) * 75.0) as u8;
                let percent = calculated_pct.clamp(10, 85);
                let _ = app_for_thread.emit(
                    "binance-sync-progress",
                    &SyncProgressEvent {
                        stage: "FETCHING".to_string(),
                        current_window: cur_w,
                        total_windows: tot_w,
                        percent,
                        orders_found: found,
                        message: msg.to_string(),
                    },
                );
            },
        )?;

        let fetched_ids: std::collections::HashSet<&str> =
            fetched.iter().map(|o| o.order_number.as_str()).collect();
        let remaining_stale: Vec<String> = stale_active_orders
            .into_iter()
            .filter(|id| !fetched_ids.contains(id.as_str()))
            .collect();

        let stale_updates = if !remaining_stale.is_empty() {
            crate::services::binance::fetch_stale_order_status_updates(
                &api_key_clone,
                &api_secret_clone,
                &remaining_stale,
            )
        } else {
            Vec::new()
        };

        Ok::<_, String>((fetched, stale_updates))
    })
    .await
    .map_err(|e| format!("Error en tarea de descarga: {}", e))?;

    let (orders, stale_updates) = match orders_res {
        Ok(res) => res,
        Err(e) => {
            let _ = app.emit(
                "binance-sync-progress",
                &SyncProgressEvent {
                    stage: "ERROR".to_string(),
                    current_window: 0,
                    total_windows: 1,
                    percent: 0,
                    orders_found: 0,
                    message: e.clone(),
                },
            );
            return Err(e);
        }
    };

    let _ = app.emit(
        "binance-sync-progress",
        &SyncProgressEvent {
            stage: "SAVING".to_string(),
            current_window: 1,
            total_windows: 1,
            percent: 90,
            orders_found: orders.len(),
            message: format!("Guardando {} órdenes en SQLite...", orders.len()),
        },
    );

    // 3. Volver a abrir SQLite brevemente para hacer el commit en bloque
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    let mut sync_result = crate::services::binance::save_orders_batch(&conn, &orders, start_ms, end_ms, &sync_mode)?;
    if !stale_updates.is_empty() {
        let refreshed = crate::services::binance::apply_order_status_updates(&conn, &stale_updates);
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

    let _ = app.emit(
        "binance-sync-progress",
        &SyncProgressEvent {
            stage: "DONE".to_string(),
            current_window: 1,
            total_windows: 1,
            percent: 100,
            orders_found: orders.len(),
            message: format!(
                "Sincronización completada: {} órdenes ({} nuevas).",
                orders.len(),
                sync_result.new_orders
            ),
        },
    );

    Ok(sync_result)
}

#[tauri::command]
pub fn get_stored_my_ads(state: State<'_, DbState>) -> Result<Vec<P2PUserAd>, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    crate::services::binance::load_stored_ads_with_stats(&conn)
}

#[tauri::command]
pub async fn get_my_ads(state: State<'_, DbState>) -> Result<Vec<P2PUserAd>, String> {
    info!("[Binance] Sincronizando anuncios P2P del usuario...");
    // 1. Obtener credenciales soltando el Mutex de SQLite de inmediato
    let creds = {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        crate::services::binance::get_raw_credentials(&conn).map_err(|e| e.to_string())?
    };

    let has_creds = creds
        .as_ref()
        .map(|(k, s)| !k.trim().is_empty() && !s.trim().is_empty())
        .unwrap_or(false);

    if !has_creds {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        return crate::services::binance::load_stored_ads_with_stats(&conn);
    }

    // 2. Realizar la llamada HTTP a Binance en un hilo secundario sin retener el Mutex ni bloquear el IPC
    let fetched_ads = tauri::async_runtime::spawn_blocking(move || {
        crate::services::binance::fetch_user_p2p_ads_with_creds(creds)
    })
    .await
    .map_err(|e| format!("Error en tarea de consulta de anuncios: {}", e))??;

    // 3. Persistir anuncios en SQLite, marcar cerrados y devolverlos enriquecidos con métricas de órdenes
    let enriched_ads = {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        if !fetched_ads.is_empty() {
            let _ = crate::services::binance::save_ads_batch(&conn, &fetched_ads);
        }
        let _ = crate::services::binance::reconcile_closed_ads(&conn, &fetched_ads);
        crate::services::binance::load_stored_ads_with_stats(&conn)?
    };

    info!("[Binance] Anuncios P2P sincronizados: {} anuncios", enriched_ads.len());
    Ok(enriched_ads)
}

#[tauri::command]
pub async fn get_my_ad_detail(
    adv_no: String,
    state: State<'_, DbState>,
) -> Result<P2PAdDetailResponse, String> {
    let clean_adv_no = adv_no.trim().to_string();
    if clean_adv_no.is_empty() {
        return Err("adv_no es obligatorio".to_string());
    }

    let creds = {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        crate::services::binance::get_raw_credentials(&conn).map_err(|e| e.to_string())?
    };

    let adv_for_thread = clean_adv_no.clone();
    let api_detail_res = tauri::async_runtime::spawn_blocking(move || {
        crate::services::binance::fetch_user_p2p_ad_detail_with_creds(creds, &adv_for_thread)
    })
    .await
    .map_err(|e| format!("Error en tarea de detalle de anuncio: {}", e))?;

    let mut detail_source = "CACHE".to_string();
    let conn = state.conn.lock().map_err(|e| e.to_string())?;

    if let Ok(Some(fetched_ad)) = api_detail_res {
        let _ = crate::services::binance::save_ads_batch(&conn, &[fetched_ad]);
        detail_source = "API".to_string();
    }

    let all_ads = crate::services::binance::load_stored_ads_with_stats(&conn)?;
    let ad = all_ads
        .into_iter()
        .find(|a| a.adv_no == clean_adv_no)
        .ok_or_else(|| format!("No se encontró el anuncio {}", clean_adv_no))?;

    let recent_orders = crate::services::binance::load_orders_for_ad(&conn, &clean_adv_no, 50)?;

    Ok(P2PAdDetailResponse {
        ad,
        recent_orders,
        detail_source,
    })
}

#[tauri::command]
pub fn get_public_market_config(state: State<'_, DbState>) -> Result<PublicMarketConfig, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare(
        "SELECT fiat, asset, trade_type, payment_methods, rows FROM public_market_config ORDER BY id DESC LIMIT 1"
    ).map_err(|e| e.to_string())?;

    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    if let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let pm_str: String = row.get(3).unwrap_or_else(|_| "[]".to_string());
        let payment_methods: Vec<String> = serde_json::from_str(&pm_str).unwrap_or_default();
        Ok(PublicMarketConfig {
            fiat: row.get(0).unwrap_or_else(|_| "VES".to_string()),
            asset: row.get(1).unwrap_or_else(|_| "USDT".to_string()),
            trade_type: row.get(2).unwrap_or_else(|_| "BUY".to_string()),
            payment_methods,
            rows: row.get::<_, i64>(4).unwrap_or(10) as usize,
        })
    } else {
        Ok(PublicMarketConfig {
            fiat: "VES".to_string(),
            asset: "USDT".to_string(),
            trade_type: "BUY".to_string(),
            payment_methods: vec![],
            rows: 10,
        })
    }
}

#[tauri::command]
pub fn save_public_market_config(
    payload: PublicMarketConfig,
    state: State<'_, DbState>,
) -> Result<PublicMarketConfig, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    let pm_json = serde_json::to_string(&payload.payment_methods).unwrap_or_else(|_| "[]".to_string());

    conn.execute("DELETE FROM public_market_config", []).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO public_market_config (fiat, asset, trade_type, payment_methods, rows)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            payload.fiat,
            payload.asset,
            payload.trade_type,
            pm_json,
            payload.rows as i64
        ],
    ).map_err(|e| e.to_string())?;

    Ok(payload)
}

#[tauri::command]
pub async fn get_public_market_stats(
    query: Option<PublicMarketStatsQuery>,
) -> Result<PublicMarketSnapshot, String> {
    let q = query.unwrap_or(PublicMarketStatsQuery {
        asset: None,
        fiat: None,
        bank: None,
        amount: None,
        only_merchants: None,
    });

    let fiat = q.fiat.unwrap_or_else(|| "VES".to_string());
    let asset = q.asset.unwrap_or_else(|| "USDT".to_string());
    let mut pay_types = Vec::new();
    if let Some(b) = q.bank {
        let b_clean = b.trim();
        if !b_clean.is_empty() && !b_clean.eq_ignore_ascii_case("ALL") {
            pay_types.push(b_clean.to_string());
        }
    }

    let only_merchants = q.only_merchants.unwrap_or(false);
    let amount = q.amount;
    info!("[Market] Consultando mercado P2P público: {}/{} ({})...", asset, fiat, if only_merchants { "solo merchants" } else { "todos" });

    // Ejecutar petición HTTP a Binance en un hilo secundario sin bloquear el hilo principal de la ventana
    tauri::async_runtime::spawn_blocking(move || {
        fetch_public_market_snapshot(&fiat, &asset, &pay_types, amount, only_merchants)
    })
    .await
    .map_err(|e| format!("Error en tarea de mercado público: {}", e))?
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BinancePaymentMethodsResponse {
    pub fiat: String,
    pub total: usize,
    pub methods: Vec<BinancePaymentMethod>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BinanceCryptoAssetsResponse {
    pub fiat: String,
    pub total: usize,
    pub assets: Vec<BinanceCryptoAsset>,
}

#[tauri::command]
pub async fn get_payment_methods(
    fiat: Option<String>,
) -> Result<BinancePaymentMethodsResponse, String> {
    let f = fiat.unwrap_or_else(|| "VES".to_string());
    let f_clone = f.clone();
    let methods = tauri::async_runtime::spawn_blocking(move || {
        fetch_binance_payment_methods(&f_clone)
    })
    .await
    .map_err(|e| format!("Error en tarea de métodos de pago: {}", e))??;

    let total = methods.len();
    Ok(BinancePaymentMethodsResponse {
        fiat: f.to_uppercase(),
        total,
        methods,
    })
}

#[tauri::command]
pub async fn get_crypto_assets(
    fiat: Option<String>,
) -> Result<BinanceCryptoAssetsResponse, String> {
    let f = fiat.unwrap_or_else(|| "VES".to_string());
    let f_clone = f.clone();
    let assets = tauri::async_runtime::spawn_blocking(move || {
        fetch_binance_crypto_assets(&f_clone)
    })
    .await
    .map_err(|e| format!("Error en tarea de activos cripto: {}", e))??;

    let total = assets.len();
    Ok(BinanceCryptoAssetsResponse {
        fiat: f.to_uppercase(),
        total,
        assets,
    })
}
