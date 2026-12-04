use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

use super::client::{
    BINANCE_BASE_URL, current_timestamp_ms, get_raw_credentials, save_config, shared_http_client,
    sign_query,
};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NormalizedC2cOrder {
    pub order_number: String,
    pub adv_no: String,
    pub order_type: String, // COMPRA o VENTA
    pub asset: String,
    pub fiat_currency: String,
    pub fiat_amount: f64,
    pub crypto_amount: f64,
    pub unit_price: f64,
    pub commission_usdt: f64,
    pub pay_method: String,
    pub counterparty: String,
    pub create_timestamp: i64,
    pub order_date: String,
    pub order_status: String, // Estado oficial de Binance C2C (PENDING, TRADING, BUYER_PAYED, DISTRIBUTING, COMPLETED, IN_APPEAL, CANCELLED, CANCELLED_BY_SYSTEM)
    pub source: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncResult {
    pub status: String,
    pub sync_mode: String,
    pub fetched_count: usize,
    pub new_orders: usize,
    pub updated_orders: usize,
    pub has_in_progress: bool,
    pub in_progress_count: usize,
    pub last_synced_at: String,
    pub period: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SyncProgressEvent {
    pub stage: String, // "VALIDATING", "FETCHING", "SAVING", "DONE", "ERROR"
    pub current_window: usize,
    pub total_windows: usize,
    pub percent: u8,
    pub orders_found: usize,
    pub message: String,
}

// ---------------------------------------------------------------------------
// 2. Merchant API Helpers & Fetch C2C Orders Range
// ---------------------------------------------------------------------------

pub fn is_unmasked_nickname(nick: &str) -> bool {
    let trimmed = nick.trim();
    !trimmed.is_empty() && trimmed != "-" && !trimmed.contains('*')
}

pub fn extract_merchant_counterparty(item: &serde_json::Value) -> Option<String> {
    let trade_type = item
        .get("tradeType")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_uppercase();

    let candidate = match trade_type.as_str() {
        "BUY" => item.get("sellerNickname").and_then(|v| v.as_str()),
        "SELL" => item.get("buyerNickname").and_then(|v| v.as_str()),
        _ => None,
    };

    candidate
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != "-")
}

pub(super) fn check_merchant_api_response(status: reqwest::StatusCode, raw_body: &str) -> Result<serde_json::Value, String> {
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(
            "Acceso denegado por Binance Merchant API (HTTP 401/403). P2P Ledger requiere una cuenta de Comerciante P2P Verificado con API Key válida y permisos de lectura."
                .to_string(),
        );
    }

    if !status.is_success() {
        let lower = raw_body.to_lowercase();
        if lower.contains("merchant") || lower.contains("not authorized") || lower.contains("permission") || lower.contains("-2015") {
            return Err(format!(
                "Binance Merchant API rechazó las credenciales. Verifica que tu cuenta sea Comerciante P2P Verificado y que la API Key tenga permisos de lectura (Enable Reading). Detalle: {}",
                raw_body
            ));
        }
        return Err(format!("Binance Merchant API Error ({}): {}", status.as_u16(), raw_body));
    }

    let json_data: serde_json::Value = serde_json::from_str(raw_body)
        .map_err(|e| format!("Error parseando respuesta de Binance Merchant API: {}", e))?;

    let code = json_data.get("code").and_then(|v| v.as_str()).unwrap_or("");
    let success = json_data.get("success").and_then(|v| v.as_bool()).unwrap_or(code == "000000");

    if !success || (!code.is_empty() && code != "000000") {
        let msg = json_data
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("Sin detalle");
        return Err(format!(
            "Binance Merchant API no autorizó la consulta (código {}: {}). Esta aplicación requiere una cuenta de Comerciante P2P Verificado.",
            if code.is_empty() { "desconocido" } else { code },
            msg
        ));
    }

    Ok(json_data)
}

pub(super) fn post_merchant_c2c(
    client: &reqwest::blocking::Client,
    api_key: &str,
    api_secret: &str,
    path: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let ts = current_timestamp_ms();
    let query_str = format!("timestamp={}&recvWindow=10000", ts);
    let signature = sign_query(&query_str, api_secret);
    let url = format!("{}{}?{}&signature={}", BINANCE_BASE_URL, path, query_str, signature);

    let resp = client
        .post(&url)
        .header("X-MBX-APIKEY", api_key)
        .header("Content-Type", "application/json")
        .header("User-Agent", "P2PLedgerDesktop/1.0")
        .header("clientType", "WEB")
        .json(body)
        .send()
        .map_err(|e| format!("Error conectando a Binance Merchant API: {}", e))?;

    let status = resp.status();
    let raw_body = resp.text().unwrap_or_default();
    check_merchant_api_response(status, &raw_body)
}

pub fn verify_merchant_api_access(
    client: &reqwest::blocking::Client,
    api_key: &str,
    api_secret: &str,
) -> Result<(), String> {
    let body = serde_json::json!({
        "page": 1,
        "rows": 1
    });
    post_merchant_c2c(client, api_key, api_secret, "/sapi/v1/c2c/orderMatch/listOrders", &body)?;
    Ok(())
}

pub fn verify_merchant_credentials(api_key: &str, api_secret: &str) -> Result<(), String> {
    let client = shared_http_client()?;
    verify_merchant_api_access(client, api_key, api_secret)
}

fn fetch_merchant_nicknames_window(
    client: &reqwest::blocking::Client,
    api_key: &str,
    api_secret: &str,
    start_ms: i64,
    end_ms: i64,
) -> Result<HashMap<String, String>, String> {
    let mut nicknames: HashMap<String, String> = HashMap::new();
    let mut page: usize = 1;
    let mut fetched_total: usize = 0;
    let mut expected_page_size: usize = 20;

    loop {
        let body = serde_json::json!({
            "page": page,
            "rows": 50,
            "startDate": start_ms,
            "endDate": end_ms
        });

        let json_data = post_merchant_c2c(
            client,
            api_key,
            api_secret,
            "/sapi/v1/c2c/orderMatch/listOrders",
            &body,
        )?;

        let total = json_data.get("total").and_then(|v| v.as_u64()).map(|n| n as usize);
        let items = json_data.get("data").and_then(|v| v.as_array());

        let Some(items_array) = items else {
            break;
        };

        if items_array.is_empty() {
            break;
        }

        if page == 1 {
            expected_page_size = items_array.len().max(1);
        }

        for item in items_array {
            let order_no = item.get("orderNumber").and_then(|v| v.as_str()).unwrap_or("").trim();
            if order_no.is_empty() {
                continue;
            }
            if let Some(full_nick) = extract_merchant_counterparty(item) {
                nicknames.insert(order_no.to_string(), full_nick);
            }
        }

        fetched_total += items_array.len();

        if let Some(t) = total {
            if fetched_total >= t {
                break;
            }
        }

        if items_array.len() < expected_page_size || page >= 500 {
            break;
        }

        page += 1;
        std::thread::sleep(std::time::Duration::from_millis(120));
    }

    Ok(nicknames)
}

fn fetch_merchant_order_detail_nickname(
    client: &reqwest::blocking::Client,
    api_key: &str,
    api_secret: &str,
    order_number: &str,
) -> Option<String> {
    let body = serde_json::json!({
        "adOrderNo": order_number
    });
    let json_data = post_merchant_c2c(
        client,
        api_key,
        api_secret,
        "/sapi/v1/c2c/orderMatch/getUserOrderDetail",
        &body,
    )
    .ok()?;

    let data = json_data.get("data")?;
    extract_merchant_counterparty(data)
}

/// Refresca el estado real en Binance de órdenes no terminales que quedaron fuera de la
/// ventana incremental (por ejemplo, una orden en `IN_APPEAL` abierta hace varios días).
pub fn fetch_stale_order_status_updates(
    api_key: &str,
    api_secret: &str,
    order_numbers: &[String],
) -> Vec<(String, String)> {
    if order_numbers.is_empty() {
        return Vec::new();
    }

    let Ok(client) = shared_http_client() else {
        return Vec::new();
    };

    let mut updates = Vec::new();
    for ord_no in order_numbers.iter().take(25) {
        let body = serde_json::json!({
            "adOrderNo": ord_no
        });
        if let Ok(json_data) = post_merchant_c2c(
            client,
            api_key,
            api_secret,
            "/sapi/v1/c2c/orderMatch/getUserOrderDetail",
            &body,
        ) {
            if let Some(data) = json_data.get("data") {
                if let Some(raw_status) = data.get("orderStatus") {
                    let norm = crate::services::order_status::normalize_binance_status_value(Some(
                        raw_status,
                    ));
                    updates.push((ord_no.clone(), norm));
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    updates
}

/// Aplica actualizaciones puntuales de `order_status` en SQLite para órdenes activas rezagadas.
pub fn apply_order_status_updates(
    conn: &Connection,
    updates: &[(String, String)],
) -> usize {
    if updates.is_empty() {
        return 0;
    }

    let mut updated = 0usize;
    if let Ok(mut stmt) = conn.prepare(
        "UPDATE binance_orders SET order_status = ?1
         WHERE order_number = ?2 AND COALESCE(order_status, '') != ?1",
    ) {
        for (ord_no, new_status) in updates {
            if let Ok(changed) = stmt.execute(rusqlite::params![new_status, ord_no]) {
                if changed > 0 {
                    updated += 1;
                }
            }
        }
    }
    updated
}

pub fn fetch_c2c_orders_range<F>(
    api_key: &str,
    api_secret: &str,
    start_ms: i64,
    end_ms: i64,
    verify_access: bool,
    known_unmasked_orders: &std::collections::HashSet<String>,
    mut on_progress: F,
) -> Result<Vec<NormalizedC2cOrder>, String>
where
    F: FnMut(usize, usize, usize, &str),
{
    let client = shared_http_client()?;

    // Validar acceso de Comerciante P2P Verificado solo cuando corresponda (sync completo / primera vez)
    if verify_access {
        verify_merchant_api_access(client, api_key, api_secret)?;
    }

    let window_ms: i64 = 15 * 24 * 60 * 60 * 1000;
    let mut normalized_orders: HashMap<String, NormalizedC2cOrder> = HashMap::new();

    // Calcular el número total de ventanas de 15 días
    let span_ms = (end_ms - start_ms).max(1);
    let total_windows = ((span_ms as f64) / (window_ms as f64)).ceil() as usize;
    let total_windows = total_windows.max(1);
    let mut current_window = 0;

    let mut cur_end = end_ms;

    while cur_end > start_ms {
        let cur_start = std::cmp::max(start_ms, cur_end - window_ms);
        current_window += 1;

        let start_date_str = chrono::DateTime::from_timestamp_millis(cur_start)
            .map(|dt| chrono::DateTime::<chrono::Local>::from(dt).format("%d/%m").to_string())
            .unwrap_or_else(|| "-".to_string());
        let end_date_str = chrono::DateTime::from_timestamp_millis(cur_end)
            .map(|dt| chrono::DateTime::<chrono::Local>::from(dt).format("%d/%m").to_string())
            .unwrap_or_else(|| "-".to_string());

        let msg = format!(
            "Consultando compras y ventas ({} al {})...",
            start_date_str, end_date_str
        );
        on_progress(current_window, total_windows, normalized_orders.len(), &msg);

        let mut window_order_numbers: Vec<String> = Vec::new();

        let fetch_side = |trade_type: &str| -> Result<Vec<NormalizedC2cOrder>, String> {
            let mut side_orders = Vec::new();
            let mut page = 1;
            loop {
                let ts = current_timestamp_ms();
                let query_str = format!(
                    "tradeType={}&startTimestamp={}&endTimestamp={}&page={}&rows=100&timestamp={}&recvWindow=10000",
                    trade_type, cur_start, cur_end, page, ts
                );
                let signature = sign_query(&query_str, api_secret);
                let url = format!("{}/sapi/v1/c2c/orderMatch/listUserOrderHistory?{}&signature={}", BINANCE_BASE_URL, query_str, signature);

                let resp = client
                    .get(&url)
                    .header("X-MBX-APIKEY", api_key)
                    .header("User-Agent", "P2PLedgerDesktop/1.0")
                    .send()
                    .map_err(|e| format!("Error conectando a Binance C2C: {}", e))?;

                if !resp.status().is_success() {
                    let err_text = resp.text().unwrap_or_default();
                    return Err(format!("Binance API Error: {}", err_text));
                }

                let json_data: serde_json::Value = resp.json().map_err(|e| format!("Error parseando JSON: {}", e))?;
                let items = json_data.get("data").and_then(|v| v.as_array());

                if items.is_none() || items.unwrap().is_empty() {
                    break;
                }

                let items_array = items.unwrap();
                for item in items_array {
                    let order_no = item.get("orderNumber").and_then(|v| v.as_str()).unwrap_or("").trim();
                    if order_no.is_empty() {
                        continue;
                    }

                    let norm_status = crate::services::order_status::normalize_binance_status_value(
                        item.get("orderStatus"),
                    );

                    let create_ts = item.get("createTime").and_then(|v| v.as_i64()).unwrap_or(0);
                    let dt_str = if create_ts > 0 {
                        chrono::DateTime::from_timestamp_millis(create_ts)
                            .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
                            .unwrap_or_else(|| "-".to_string())
                    } else {
                        "-".to_string()
                    };

                    let raw_type = item.get("tradeType").and_then(|v| v.as_str()).unwrap_or(trade_type).to_uppercase();
                    let order_type = if raw_type == "BUY" { "COMPRA" } else { "VENTA" };

                    let fiat_amount = item.get("totalPrice").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let crypto_amount = item.get("amount").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let unit_price = item.get("unitPrice").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let commission = item.get("commission").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0);

                    side_orders.push(NormalizedC2cOrder {
                        order_number: order_no.to_string(),
                        adv_no: item.get("advNo").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        order_type: order_type.to_string(),
                        asset: item.get("asset").and_then(|v| v.as_str()).unwrap_or("USDT").to_string(),
                        fiat_currency: item.get("fiat").and_then(|v| v.as_str()).unwrap_or("VES").to_string(),
                        fiat_amount,
                        crypto_amount,
                        unit_price,
                        commission_usdt: commission,
                        pay_method: item.get("payMethodName").and_then(|v| v.as_str()).unwrap_or("Transferencia Bancaria").to_string(),
                        counterparty: item.get("counterPartNickName").and_then(|v| v.as_str()).unwrap_or("-").to_string(),
                        create_timestamp: create_ts,
                        order_date: dt_str,
                        order_status: norm_status.to_string(),
                        source: "API".to_string(),
                    });
                }

                if items_array.len() < 50 {
                    break;
                }

                page += 1;
                std::thread::sleep(Duration::from_millis(80));
            }
            Ok(side_orders)
        };

        // Consultar BUY y SELL en paralelo dentro de la misma ventana
        let (buy_res, sell_res) = std::thread::scope(|s| {
            let buy_h = s.spawn(|| fetch_side("BUY"));
            let sell_h = s.spawn(|| fetch_side("SELL"));
            let b = buy_h
                .join()
                .map_err(|_| "Error en hilo de descarga BUY".to_string())?;
            let sl = sell_h
                .join()
                .map_err(|_| "Error en hilo de descarga SELL".to_string())?;
            Ok::<_, String>((b, sl))
        })?;

        for ord in buy_res?.into_iter().chain(sell_res?.into_iter()) {
            window_order_numbers.push(ord.order_number.clone());
            normalized_orders.insert(ord.order_number.clone(), ord);
        }

        // Enriquecer solo órdenes sin nick completo conocido en SQLite (evita llamadas extra en carril rápido)
        let orders_needing_nick: Vec<&String> = window_order_numbers
            .iter()
            .filter(|ord_no| {
                !known_unmasked_orders.contains(*ord_no)
                    && normalized_orders
                        .get(*ord_no)
                        .map(|o| !is_unmasked_nickname(&o.counterparty))
                        .unwrap_or(false)
            })
            .collect();

        if !orders_needing_nick.is_empty() {
            let nick_msg = format!(
                "Resolviendo nicks completos de contrapartes ({} al {})...",
                start_date_str, end_date_str
            );
            on_progress(current_window, total_windows, normalized_orders.len(), &nick_msg);

            let merchant_nicks = fetch_merchant_nicknames_window(
                client,
                api_key,
                api_secret,
                cur_start,
                cur_end,
            )?;

            let mut detail_fallback_count = 0usize;
            for ord_no in &orders_needing_nick {
                if let Some(full_nick) = merchant_nicks.get(*ord_no) {
                    if let Some(ord) = normalized_orders.get_mut(*ord_no) {
                        ord.counterparty = full_nick.clone();
                    }
                } else if detail_fallback_count < 25 {
                    detail_fallback_count += 1;
                    if let Some(full_nick) = fetch_merchant_order_detail_nickname(client, api_key, api_secret, ord_no) {
                        if let Some(ord) = normalized_orders.get_mut(*ord_no) {
                            ord.counterparty = full_nick;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(80));
                }
            }
        }

        // Ceder tiempo solo si quedan más ventanas históricas por consultar
        if cur_start > start_ms {
            std::thread::sleep(Duration::from_millis(80));
        }
        cur_end = cur_start - 1;
    }

    let mut result: Vec<NormalizedC2cOrder> = normalized_orders.into_values().collect();
    result.sort_by(|a, b| b.create_timestamp.cmp(&a.create_timestamp));
    Ok(result)
}

// ---------------------------------------------------------------------------
// 3. Sync Orders into SQLite
// ---------------------------------------------------------------------------
#[allow(dead_code)]
pub fn sync_orders_to_db<P>(
    conn: &Connection,
    days: Option<i64>,
    force_full: bool,
    api_key_override: Option<String>,
    api_secret_override: Option<String>,
    mut progress_callback: P,
) -> Result<SyncResult, String>
where
    P: FnMut(SyncProgressEvent),
{
    progress_callback(SyncProgressEvent {
        stage: "VALIDATING".to_string(),
        current_window: 0,
        total_windows: 1,
        percent: 5,
        orders_found: 0,
        message: "Verificando credenciales con Binance...".to_string(),
    });

    let (api_key, api_secret) = if let (Some(k), Some(s)) = (api_key_override, api_secret_override) {
        if !k.trim().is_empty() && !s.trim().is_empty() {
            save_config(conn, k.trim(), s.trim()).map_err(|e| e.to_string())?;
            (k.trim().to_string(), s.trim().to_string())
        } else {
            return Err("Credenciales de API vacías".to_string());
        }
    } else {
        match get_raw_credentials(conn).map_err(|e| e.to_string())? {
            Some(creds) => creds,
            None => return Err("No se han configurado credenciales de API de Binance".to_string()),
        }
    };

    let now_ms = current_timestamp_ms() as i64;
    let days_back = days.unwrap_or(180).clamp(1, 180);
    let full_range_ms = now_ms - (days_back * 24 * 60 * 60 * 1000);

    let latest_ts: Option<i64> = conn
        .query_row(
            "SELECT MAX(create_timestamp) FROM binance_orders WHERE source = 'API'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(None);

    let (start_ms, sync_mode) = if force_full || latest_ts.is_none() || latest_ts.unwrap_or(0) <= 0 {
        (full_range_ms, format!("FULL_{}D", days_back))
    } else {
        let overlap_ms = 12 * 3600 * 1000;
        let inc_start = std::cmp::max(full_range_ms, latest_ts.unwrap() - overlap_ms);
        (inc_start, "INCREMENTAL".to_string())
    };

    let verify_access = sync_mode != "INCREMENTAL" && sync_mode != "FAST";
    let known_unmasked = std::collections::HashSet::new();
    let orders = fetch_c2c_orders_range(&api_key, &api_secret, start_ms, now_ms, verify_access, &known_unmasked, |cur_w, tot_w, found, msg| {
        let calculated_pct = 10 + (((cur_w as f64) / (tot_w as f64)) * 75.0) as u8;
        let percent = calculated_pct.clamp(10, 85);
        progress_callback(SyncProgressEvent {
            stage: "FETCHING".to_string(),
            current_window: cur_w,
            total_windows: tot_w,
            percent,
            orders_found: found,
            message: msg.to_string(),
        });
    })?;

    progress_callback(SyncProgressEvent {
        stage: "SAVING".to_string(),
        current_window: 1,
        total_windows: 1,
        percent: 90,
        orders_found: orders.len(),
        message: format!("Guardando {} órdenes en SQLite...", orders.len()),
    });

    let sync_result = save_orders_batch(conn, &orders, start_ms, now_ms, &sync_mode)?;

    progress_callback(SyncProgressEvent {
        stage: "DONE".to_string(),
        current_window: 1,
        total_windows: 1,
        percent: 100,
        orders_found: orders.len(),
        message: format!("Sincronización completada: {} órdenes ({} nuevas).", orders.len(), sync_result.new_orders),
    });

    Ok(sync_result)
}

pub fn save_orders_batch(
    conn: &Connection,
    orders: &[NormalizedC2cOrder],
    start_ms: i64,
    end_ms: i64,
    sync_mode: &str,
) -> Result<SyncResult, String> {
    // Guardar en una sola transacción atómica en SQLite para evitar saturar el I/O del disco
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;

    // Eliminar órdenes demo si ingresan datos reales de API
    if !orders.is_empty() {
        let _ = tx.execute("DELETE FROM binance_orders WHERE source = 'DEMO'", []);
        let _ = tx.execute(
            "DELETE FROM bank_accounts 
             WHERE name IN ('Banesco', 'Mercantil') 
               AND id NOT IN (SELECT DISTINCT bank_account_id FROM binance_orders WHERE bank_account_id IS NOT NULL)",
            [],
        );
    }

    let mut new_orders = 0;
    let mut updated_orders = 0;

    {
        let mut check_stmt = tx
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM binance_orders WHERE order_number = ?1)")
            .map_err(|e| e.to_string())?;

        let mut update_stmt = tx
            .prepare_cached(
                "UPDATE binance_orders SET
                    order_status = ?1,
                    fiat_amount = ?2,
                    crypto_amount = ?3,
                    unit_price = ?4,
                    commission_usdt = ?5,
                    counterparty = CASE
                        WHEN ?6 != '' AND ?6 != '-' AND instr(?6, '*') = 0 THEN ?6
                        WHEN counterparty IS NULL OR counterparty = '' OR counterparty = '-' THEN ?6
                        ELSE counterparty
                    END
                 WHERE order_number = ?7
                   AND (
                       COALESCE(order_status, '') != ?1
                       OR ABS(COALESCE(fiat_amount, 0.0) - ?2) > 1e-6
                       OR ABS(COALESCE(crypto_amount, 0.0) - ?3) > 1e-8
                       OR ABS(COALESCE(unit_price, 0.0) - ?4) > 1e-6
                       OR ABS(COALESCE(commission_usdt, 0.0) - ?5) > 1e-8
                       OR COALESCE(counterparty, '') != (
                           CASE
                               WHEN ?6 != '' AND ?6 != '-' AND instr(?6, '*') = 0 THEN ?6
                               WHEN counterparty IS NULL OR counterparty = '' OR counterparty = '-' THEN ?6
                               ELSE COALESCE(counterparty, '')
                           END
                       )
                   )",
            )
            .map_err(|e| e.to_string())?;

        let mut insert_stmt = tx
            .prepare_cached(
                "INSERT INTO binance_orders (
                    order_number, adv_no, order_type, asset, fiat_currency,
                    fiat_amount, crypto_amount, unit_price, commission_usdt,
                    pay_method, counterparty, create_timestamp, order_date,
                    order_status, source
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            )
            .map_err(|e| e.to_string())?;

        for ord in orders {
            let exists: bool = check_stmt
                .query_row([&ord.order_number], |row| row.get(0))
                .unwrap_or(false);

            if exists {
                if let Ok(changed) = update_stmt.execute(rusqlite::params![
                    ord.order_status,
                    ord.fiat_amount,
                    ord.crypto_amount,
                    ord.unit_price,
                    ord.commission_usdt,
                    ord.counterparty,
                    ord.order_number,
                ]) {
                    if changed > 0 {
                        updated_orders += 1;
                    }
                }
            } else {
                let res = insert_stmt.execute(rusqlite::params![
                    ord.order_number,
                    ord.adv_no,
                    ord.order_type,
                    ord.asset,
                    ord.fiat_currency,
                    ord.fiat_amount,
                    ord.crypto_amount,
                    ord.unit_price,
                    ord.commission_usdt,
                    ord.pay_method,
                    ord.counterparty,
                    ord.create_timestamp,
                    ord.order_date,
                    ord.order_status,
                    ord.source,
                ]);
                if res.is_ok() {
                    new_orders += 1;
                }
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;

    let in_progress_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM binance_orders WHERE COALESCE(order_status, 'COMPLETED') NOT IN ('COMPLETED', 'CANCELLED', 'CANCELLED_BY_SYSTEM')",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    let start_dt = chrono::DateTime::from_timestamp_millis(start_ms)
        .map(|dt| chrono::DateTime::<chrono::Local>::from(dt).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "-".to_string());
    let end_dt = chrono::DateTime::from_timestamp_millis(end_ms)
        .map(|dt| chrono::DateTime::<chrono::Local>::from(dt).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "-".to_string());

    Ok(SyncResult {
        status: "synced".to_string(),
        sync_mode: sync_mode.to_string(),
        fetched_count: orders.len(),
        new_orders,
        updated_orders,
        has_in_progress: in_progress_count > 0,
        in_progress_count: in_progress_count as usize,
        last_synced_at: chrono::Local::now().format("%H:%M:%S").to_string(),
        period: format!("{} → {}", start_dt, end_dt),
    })
}
