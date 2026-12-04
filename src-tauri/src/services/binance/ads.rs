use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::client::shared_http_client;
use super::market::{parse_safe_f64, parse_safe_i64};
use super::orders::post_merchant_c2c;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AdTradeMethod {
    pub pay_id: Option<String>,
    pub identifier: String,
    pub name: String,
    pub pay_type: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct AdOrderStats {
    pub total_orders: i64,
    pub completed_orders: i64,
    pub cancelled_orders: i64,
    pub in_progress_orders: i64,
    pub today_orders: i64,
    pub total_crypto_volume: f64,
    pub total_fiat_volume: f64,
    pub total_commission_usdt: f64,
    pub avg_unit_price: f64,
    pub completion_rate: f64,
    pub last_order_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AdLinkedOrder {
    pub order_number: String,
    pub order_type: String,
    pub asset: String,
    pub fiat_currency: String,
    pub fiat_amount: f64,
    pub crypto_amount: f64,
    pub unit_price: f64,
    pub commission_usdt: f64,
    pub pay_method: String,
    pub counterparty: String,
    pub order_date: String,
    pub order_status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct P2PUserAd {
    pub adv_no: String,
    pub adv_type: String,       // "COMPRA" o "VENTA"
    pub adv_type_raw: String,   // "BUY" o "SELL"
    pub asset: String,
    pub fiat_unit: String,
    pub price: f64,
    pub price_type: i64,        // 1 = Fijo, 2 = Flotante
    pub price_floating_ratio: f64,
    pub surplus_amount: f64,
    pub init_amount: f64,
    pub tradable_quantity: f64,
    pub fill_pct: f64,
    pub min_fiat: f64,
    pub max_fiat: f64,
    pub dynamic_max_fiat: f64,
    pub status_code: String,    // "1" = Online, "2"/"3" = Pausado/Offline, "4" = Cerrado
    pub status_label: String,   // "ACTIVO", "PAUSADO", "CERRADO"
    pub is_active: bool,
    pub pay_time_limit: i64,
    pub classify: String,
    pub trade_methods: Vec<String>,
    pub trade_method_details: Vec<AdTradeMethod>,
    pub remarks: String,
    pub auto_reply_msg: String,
    pub buyer_kyc_limit: i64,
    pub buyer_reg_days_limit: i64,
    pub buyer_btc_position_limit: f64,
    pub create_time: i64,
    pub adv_update_time: i64,
    pub updated_at: String,
    pub stats: AdOrderStats,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct P2PAdDetailResponse {
    pub ad: P2PUserAd,
    pub recent_orders: Vec<AdLinkedOrder>,
    pub detail_source: String, // "API" | "CACHE"
}

// ---------------------------------------------------------------------------
// 1.1 Fetch User Active/Published P2P Ads (Merchant API + SQLite + Analytics)
// ---------------------------------------------------------------------------

pub fn normalize_ad_status(raw_code: &str) -> (String, String, bool) {
    let code = raw_code.trim();
    match code {
        "1" => ("1".to_string(), "ACTIVO".to_string(), true),
        "2" | "3" => (code.to_string(), "PAUSADO".to_string(), false),
        _ => (
            if code.is_empty() { "4".to_string() } else { code.to_string() },
            "CERRADO".to_string(),
            false,
        ),
    }
}

pub fn compute_fill_pct(init_amount: f64, surplus_amount: f64) -> f64 {
    if init_amount <= 0.0 || !init_amount.is_finite() {
        return 0.0;
    }
    let used = (init_amount - surplus_amount.max(0.0)).max(0.0);
    let pct = (used / init_amount) * 100.0;
    ((pct.clamp(0.0, 100.0)) * 10.0).round() / 10.0
}

pub fn parse_user_ad(ad: &serde_json::Value, synced_at: &str) -> Option<P2PUserAd> {
    let adv_no = ad.get("advNo").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if adv_no.is_empty() {
        return None;
    }

    let adv_type_raw = ad
        .get("tradeType")
        .or_else(|| ad.get("advType"))
        .and_then(|v| v.as_str())
        .unwrap_or("SELL")
        .trim()
        .to_uppercase();

    let adv_type = if adv_type_raw == "BUY" {
        "COMPRA".to_string()
    } else {
        "VENTA".to_string()
    };

    let raw_status = ad
        .get("advStatus")
        .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_i64().map(|n| n.to_string())))
        .unwrap_or_else(|| "1".to_string());
    let (status_code, status_label, is_active) = normalize_ad_status(&raw_status);

    let mut methods = Vec::new();
    let mut method_details = Vec::new();
    if let Some(tms) = ad.get("tradeMethods").and_then(|v| v.as_array()) {
        for tm in tms {
            let ident = tm
                .get("identifier")
                .or_else(|| tm.get("payType"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let name = tm
                .get("tradeMethodName")
                .or_else(|| tm.get("tradeMethodShortName"))
                .or_else(|| tm.get("identifier"))
                .or_else(|| tm.get("payType"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let pay_id = tm
                .get("payId")
                .and_then(|v| v.as_str().map(|s| s.trim().to_string()).or_else(|| v.as_i64().map(|n| n.to_string())))
                .filter(|s| !s.is_empty());
            let pay_type = tm
                .get("payType")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            let display_name = if !name.is_empty() { name } else { ident.clone() };
            let display_ident = if !ident.is_empty() { ident } else { display_name.clone() };

            if !display_name.is_empty() {
                if !methods.contains(&display_name) {
                    methods.push(display_name.clone());
                }
                method_details.push(AdTradeMethod {
                    pay_id,
                    identifier: display_ident,
                    name: display_name,
                    pay_type,
                });
            }
        }
    }

    let price = parse_safe_f64(ad.get("price"));
    let price_type = {
        let pt = parse_safe_i64(ad.get("priceType"));
        if pt == 2 { 2 } else { 1 }
    };
    let price_floating_ratio = {
        let ratio = parse_safe_f64(ad.get("priceFloatingRatio"));
        if ratio > 0.0 { ratio } else { 100.0 }
    };

    let surplus = parse_safe_f64(ad.get("surplusAmount").or_else(|| ad.get("tradableQuantity")));
    let tradable_qty = {
        let tq = parse_safe_f64(ad.get("tradableQuantity"));
        if tq > 0.0 { tq } else { surplus }
    };
    let init_amount = parse_safe_f64(ad.get("initAmount"));
    let fill_pct = compute_fill_pct(init_amount, surplus);

    let min_fiat = parse_safe_f64(ad.get("minSingleTransAmount"));
    let max_single = parse_safe_f64(ad.get("maxSingleTransAmount"));
    let dyn_max = parse_safe_f64(ad.get("dynamicMaxSingleTransAmount"));
    let max_fiat = if dyn_max > 0.0 { dyn_max } else { max_single };

    let asset = ad.get("asset").and_then(|v| v.as_str()).unwrap_or("USDT").trim().to_uppercase();
    let fiat_unit = ad.get("fiatUnit").and_then(|v| v.as_str()).unwrap_or("VES").trim().to_uppercase();

    let pay_time_limit = {
        let ptl = parse_safe_i64(ad.get("payTimeLimit"));
        if ptl > 0 { ptl } else { 15 }
    };
    let classify = ad
        .get("classify")
        .and_then(|v| v.as_str())
        .unwrap_or("mass")
        .trim()
        .to_string();

    let remarks = ad
        .get("remarks")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let auto_reply_msg = ad
        .get("autoReplyMsg")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let buyer_kyc_limit = parse_safe_i64(ad.get("buyerKycLimit"));
    let buyer_reg_days_limit = parse_safe_i64(ad.get("buyerRegDaysLimit"));
    let buyer_btc_position_limit = parse_safe_f64(ad.get("buyerBtcPositionLimit"));
    let create_time = parse_safe_i64(ad.get("createTime"));
    let adv_update_time = parse_safe_i64(ad.get("advUpdateTime"));

    Some(P2PUserAd {
        adv_no,
        adv_type,
        adv_type_raw,
        asset,
        fiat_unit,
        price,
        price_type,
        price_floating_ratio,
        surplus_amount: surplus,
        init_amount,
        tradable_quantity: tradable_qty,
        fill_pct,
        min_fiat,
        max_fiat,
        dynamic_max_fiat: if dyn_max > 0.0 { dyn_max } else { max_single },
        status_code,
        status_label,
        is_active,
        pay_time_limit,
        classify,
        trade_methods: methods,
        trade_method_details: method_details,
        remarks,
        auto_reply_msg,
        buyer_kyc_limit,
        buyer_reg_days_limit,
        buyer_btc_position_limit,
        create_time,
        adv_update_time,
        updated_at: synced_at.to_string(),
        stats: AdOrderStats::default(),
    })
}

pub fn fetch_user_p2p_ads_with_creds(creds: Option<(String, String)>) -> Result<Vec<P2PUserAd>, String> {
    let (api_key, api_secret) = match creds {
        Some(c) => c,
        None => return Ok(Vec::new()),
    };

    if api_key.trim().is_empty() || api_secret.trim().is_empty() {
        return Ok(Vec::new());
    }

    let client = shared_http_client()?;

    let now = chrono::Utc::now().to_rfc3339();
    let mut ads_by_no: HashMap<String, P2PUserAd> = HashMap::new();
    let rows_per_page: usize = 50;
    let max_pages: usize = 5;

    for page in 1..=max_pages {
        let body = serde_json::json!({
            "page": page,
            "rows": rows_per_page
        });

        let root = post_merchant_c2c(
            client,
            &api_key,
            &api_secret,
            "/sapi/v1/c2c/ads/listWithPagination",
            &body,
        )?;

        let total = root.get("total").and_then(|v| v.as_u64()).map(|n| n as usize);
        let raw_ads = root.get("data").and_then(|v| v.as_array());

        let Some(items) = raw_ads else {
            break;
        };
        if items.is_empty() {
            break;
        }

        for ad in items {
            if let Some(parsed) = parse_user_ad(ad, &now) {
                if parsed.status_label != "CERRADO" {
                    ads_by_no.insert(parsed.adv_no.clone(), parsed);
                }
            }
        }

        if let Some(t) = total {
            if ads_by_no.len() >= t {
                break;
            }
        }

        if items.len() < rows_per_page {
            break;
        }

        std::thread::sleep(std::time::Duration::from_millis(120));
    }

    let mut result: Vec<P2PUserAd> = ads_by_no.into_values().collect();
    result.sort_by(|a, b| {
        b.is_active
            .cmp(&a.is_active)
            .then_with(|| a.status_code.cmp(&b.status_code))
            .then_with(|| b.adv_update_time.cmp(&a.adv_update_time))
            .then_with(|| b.adv_no.cmp(&a.adv_no))
    });

    Ok(result)
}

pub fn fetch_user_p2p_ad_detail_with_creds(
    creds: Option<(String, String)>,
    adv_no: &str,
) -> Result<Option<P2PUserAd>, String> {
    let (api_key, api_secret) = match creds {
        Some(c) => c,
        None => return Ok(None),
    };

    if api_key.trim().is_empty() || api_secret.trim().is_empty() || adv_no.trim().is_empty() {
        return Ok(None);
    }

    let client = shared_http_client()?;

    let body = serde_json::json!({
        "advNo": adv_no.trim()
    });

    let root = post_merchant_c2c(
        client,
        &api_key,
        &api_secret,
        "/sapi/v1/c2c/ads/getDetailByNo",
        &body,
    )?;

    let now = chrono::Utc::now().to_rfc3339();
    if let Some(data) = root.get("data") {
        return Ok(parse_user_ad(data, &now));
    }

    Ok(None)
}

pub fn save_ads_batch(conn: &Connection, ads: &[P2PUserAd]) -> Result<usize, String> {
    if ads.is_empty() {
        return Ok(0);
    }

    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut saved = 0usize;

    {
        let mut stmt = tx
            .prepare_cached(
                "INSERT INTO binance_ads (
                    adv_no, adv_type, adv_type_raw, asset, fiat_unit,
                    price, price_type, price_floating_ratio,
                    surplus_amount, init_amount, tradable_quantity,
                    min_fiat, max_fiat, dynamic_max_fiat,
                    status_code, status_label, is_active,
                    pay_time_limit, classify, trade_methods_json,
                    remarks, auto_reply_msg,
                    buyer_kyc_limit, buyer_reg_days_limit, buyer_btc_position_limit,
                    create_time, adv_update_time, synced_at
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8,
                    ?9, ?10, ?11,
                    ?12, ?13, ?14,
                    ?15, ?16, ?17,
                    ?18, ?19, ?20,
                    ?21, ?22,
                    ?23, ?24, ?25,
                    ?26, ?27, ?28
                 )
                 ON CONFLICT(adv_no) DO UPDATE SET
                    adv_type = excluded.adv_type,
                    adv_type_raw = excluded.adv_type_raw,
                    asset = excluded.asset,
                    fiat_unit = excluded.fiat_unit,
                    price = excluded.price,
                    price_type = excluded.price_type,
                    price_floating_ratio = excluded.price_floating_ratio,
                    surplus_amount = excluded.surplus_amount,
                    init_amount = excluded.init_amount,
                    tradable_quantity = excluded.tradable_quantity,
                    min_fiat = excluded.min_fiat,
                    max_fiat = excluded.max_fiat,
                    dynamic_max_fiat = excluded.dynamic_max_fiat,
                    status_code = excluded.status_code,
                    status_label = excluded.status_label,
                    is_active = excluded.is_active,
                    pay_time_limit = excluded.pay_time_limit,
                    classify = excluded.classify,
                    trade_methods_json = CASE
                        WHEN excluded.trade_methods_json != '[]' THEN excluded.trade_methods_json
                        ELSE binance_ads.trade_methods_json
                    END,
                    remarks = CASE
                        WHEN excluded.remarks != '' THEN excluded.remarks
                        ELSE binance_ads.remarks
                    END,
                    auto_reply_msg = CASE
                        WHEN excluded.auto_reply_msg != '' THEN excluded.auto_reply_msg
                        ELSE binance_ads.auto_reply_msg
                    END,
                    buyer_kyc_limit = CASE
                        WHEN excluded.buyer_kyc_limit > 0 THEN excluded.buyer_kyc_limit
                        ELSE binance_ads.buyer_kyc_limit
                    END,
                    buyer_reg_days_limit = CASE
                        WHEN excluded.buyer_reg_days_limit > 0 THEN excluded.buyer_reg_days_limit
                        ELSE binance_ads.buyer_reg_days_limit
                    END,
                    buyer_btc_position_limit = CASE
                        WHEN excluded.buyer_btc_position_limit > 0.0 THEN excluded.buyer_btc_position_limit
                        ELSE binance_ads.buyer_btc_position_limit
                    END,
                    create_time = CASE
                        WHEN excluded.create_time > 0 THEN excluded.create_time
                        ELSE binance_ads.create_time
                    END,
                    adv_update_time = CASE
                        WHEN excluded.adv_update_time > 0 THEN excluded.adv_update_time
                        ELSE binance_ads.adv_update_time
                    END,
                    synced_at = excluded.synced_at",
            )
            .map_err(|e| e.to_string())?;

        for ad in ads {
            let tm_json = serde_json::to_string(&ad.trade_method_details)
                .unwrap_or_else(|_| "[]".to_string());
            if stmt
                .execute(rusqlite::params![
                    ad.adv_no,
                    ad.adv_type,
                    ad.adv_type_raw,
                    ad.asset,
                    ad.fiat_unit,
                    ad.price,
                    ad.price_type,
                    ad.price_floating_ratio,
                    ad.surplus_amount,
                    ad.init_amount,
                    ad.tradable_quantity,
                    ad.min_fiat,
                    ad.max_fiat,
                    ad.dynamic_max_fiat,
                    ad.status_code,
                    ad.status_label,
                    if ad.is_active { 1 } else { 0 },
                    ad.pay_time_limit,
                    ad.classify,
                    tm_json,
                    ad.remarks,
                    ad.auto_reply_msg,
                    ad.buyer_kyc_limit,
                    ad.buyer_reg_days_limit,
                    ad.buyer_btc_position_limit,
                    ad.create_time,
                    ad.adv_update_time,
                    ad.updated_at,
                ])
                .is_ok()
            {
                saved += 1;
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(saved)
}

/// Marca como CERRADO cualquier anuncio previamente guardado como ACTIVO/PAUSADO
/// que ya no aparezca en la lista vigente devuelta por Binance Merchant API.
pub fn reconcile_closed_ads(conn: &Connection, live_ads: &[P2PUserAd]) -> Result<usize, String> {
    let live_ids: std::collections::HashSet<&str> =
        live_ads.iter().map(|a| a.adv_no.as_str()).collect();

    let stored_open: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT adv_no FROM binance_ads WHERE status_label != 'CERRADO'")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.filter_map(|r| r.ok()).collect()
    };

    let to_close: Vec<String> = stored_open
        .into_iter()
        .filter(|id| !live_ids.contains(id.as_str()))
        .collect();

    if to_close.is_empty() {
        return Ok(0);
    }

    let now = chrono::Utc::now().to_rfc3339();
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut closed = 0usize;
    {
        let mut stmt = tx
            .prepare_cached(
                "UPDATE binance_ads
                 SET status_code = '4', status_label = 'CERRADO', is_active = 0, synced_at = ?1
                 WHERE adv_no = ?2",
            )
            .map_err(|e| e.to_string())?;

        for adv_no in &to_close {
            if let Ok(changed) = stmt.execute(rusqlite::params![now, adv_no]) {
                if changed > 0 {
                    closed += 1;
                }
            }
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(closed)
}

pub fn compute_ads_order_stats(conn: &Connection) -> Result<HashMap<String, AdOrderStats>, String> {
    let local_now = chrono::Local::now();
    let today_start_ms = local_now
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|naive| naive.and_local_timezone(chrono::Local).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or(0);

    let mut stmt = conn
        .prepare(
            "SELECT
                adv_no,
                COUNT(*) AS total_orders,
                SUM(CASE WHEN COALESCE(order_status, 'COMPLETED') = 'COMPLETED' THEN 1 ELSE 0 END) AS completed_orders,
                SUM(CASE WHEN COALESCE(order_status, 'COMPLETED') IN ('CANCELLED', 'CANCELLED_BY_SYSTEM') THEN 1 ELSE 0 END) AS cancelled_orders,
                SUM(CASE WHEN COALESCE(order_status, 'COMPLETED') NOT IN ('COMPLETED', 'CANCELLED', 'CANCELLED_BY_SYSTEM') THEN 1 ELSE 0 END) AS in_progress_orders,
                SUM(CASE WHEN create_timestamp >= ?1 THEN 1 ELSE 0 END) AS today_orders,
                SUM(CASE WHEN COALESCE(order_status, 'COMPLETED') = 'COMPLETED' THEN COALESCE(crypto_amount, 0.0) ELSE 0.0 END) AS total_crypto_volume,
                SUM(CASE WHEN COALESCE(order_status, 'COMPLETED') = 'COMPLETED' THEN COALESCE(fiat_amount, 0.0) ELSE 0.0 END) AS total_fiat_volume,
                SUM(CASE WHEN COALESCE(order_status, 'COMPLETED') = 'COMPLETED' THEN COALESCE(commission_usdt, 0.0) ELSE 0.0 END) AS total_commission_usdt,
                MAX(order_date) AS last_order_at
             FROM binance_orders
             WHERE adv_no IS NOT NULL AND TRIM(adv_no) != '' AND source != 'DEMO'
             GROUP BY adv_no",
        )
        .map_err(|e| e.to_string())?;

    let mut map = HashMap::new();
    let rows = stmt
        .query_map([today_start_ms], |row| {
            let adv_no: String = row.get(0)?;
            let total_orders: i64 = row.get(1).unwrap_or(0);
            let completed_orders: i64 = row.get(2).unwrap_or(0);
            let cancelled_orders: i64 = row.get(3).unwrap_or(0);
            let in_progress_orders: i64 = row.get(4).unwrap_or(0);
            let today_orders: i64 = row.get(5).unwrap_or(0);
            let total_crypto_volume: f64 = row.get(6).unwrap_or(0.0);
            let total_fiat_volume: f64 = row.get(7).unwrap_or(0.0);
            let total_commission_usdt: f64 = row.get(8).unwrap_or(0.0);
            let last_order_at: Option<String> = row.get(9).unwrap_or(None);

            let terminal_count = completed_orders + cancelled_orders;
            let completion_rate = if terminal_count > 0 {
                ((completed_orders as f64 / terminal_count as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            let avg_unit_price = if total_crypto_volume > 0.0 {
                total_fiat_volume / total_crypto_volume
            } else {
                0.0
            };

            Ok((
                adv_no.trim().to_string(),
                AdOrderStats {
                    total_orders,
                    completed_orders,
                    cancelled_orders,
                    in_progress_orders,
                    today_orders,
                    total_crypto_volume: (total_crypto_volume * 100.0).round() / 100.0,
                    total_fiat_volume: (total_fiat_volume * 100.0).round() / 100.0,
                    total_commission_usdt: (total_commission_usdt * 10000.0).round() / 10000.0,
                    avg_unit_price: (avg_unit_price * 10000.0).round() / 10000.0,
                    completion_rate,
                    last_order_at,
                },
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows.flatten() {
        map.insert(row.0, row.1);
    }

    Ok(map)
}

pub fn load_stored_ads_with_stats(conn: &Connection) -> Result<Vec<P2PUserAd>, String> {
    let stats_map = compute_ads_order_stats(conn)?;

    let mut stmt = conn
        .prepare(
            "SELECT
                adv_no, adv_type, adv_type_raw, asset, fiat_unit,
                price, price_type, price_floating_ratio,
                surplus_amount, init_amount, tradable_quantity,
                min_fiat, max_fiat, dynamic_max_fiat,
                status_code, status_label, is_active,
                pay_time_limit, classify, trade_methods_json,
                remarks, auto_reply_msg,
                buyer_kyc_limit, buyer_reg_days_limit, buyer_btc_position_limit,
                create_time, adv_update_time, synced_at
             FROM binance_ads
             WHERE status_label != 'CERRADO'
             ORDER BY is_active DESC, status_code ASC, adv_update_time DESC, adv_no DESC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            let adv_no: String = row.get(0)?;
            let surplus_amount: f64 = row.get(8).unwrap_or(0.0);
            let init_amount: f64 = row.get(9).unwrap_or(0.0);
            let tm_json: String = row.get(19).unwrap_or_else(|_| "[]".to_string());
            let trade_method_details: Vec<AdTradeMethod> =
                serde_json::from_str(&tm_json).unwrap_or_default();
            let trade_methods: Vec<String> = trade_method_details
                .iter()
                .map(|m| m.name.clone())
                .collect();

            Ok(P2PUserAd {
                adv_no: adv_no.clone(),
                adv_type: row.get(1).unwrap_or_else(|_| "VENTA".to_string()),
                adv_type_raw: row.get(2).unwrap_or_else(|_| "SELL".to_string()),
                asset: row.get(3).unwrap_or_else(|_| "USDT".to_string()),
                fiat_unit: row.get(4).unwrap_or_else(|_| "VES".to_string()),
                price: row.get(5).unwrap_or(0.0),
                price_type: row.get(6).unwrap_or(1),
                price_floating_ratio: row.get(7).unwrap_or(100.0),
                surplus_amount,
                init_amount,
                tradable_quantity: row.get(10).unwrap_or(surplus_amount),
                fill_pct: compute_fill_pct(init_amount, surplus_amount),
                min_fiat: row.get(11).unwrap_or(0.0),
                max_fiat: row.get(12).unwrap_or(0.0),
                dynamic_max_fiat: row.get(13).unwrap_or(0.0),
                status_code: row.get(14).unwrap_or_else(|_| "1".to_string()),
                status_label: row.get(15).unwrap_or_else(|_| "ACTIVO".to_string()),
                is_active: row.get::<_, i64>(16).unwrap_or(0) != 0,
                pay_time_limit: row.get(17).unwrap_or(15),
                classify: row.get(18).unwrap_or_else(|_| "mass".to_string()),
                trade_methods,
                trade_method_details,
                remarks: row.get(20).unwrap_or_default(),
                auto_reply_msg: row.get(21).unwrap_or_default(),
                buyer_kyc_limit: row.get(22).unwrap_or(0),
                buyer_reg_days_limit: row.get(23).unwrap_or(0),
                buyer_btc_position_limit: row.get(24).unwrap_or(0.0),
                create_time: row.get(25).unwrap_or(0),
                adv_update_time: row.get(26).unwrap_or(0),
                updated_at: row.get(27).unwrap_or_default(),
                stats: stats_map.get(&adv_no).cloned().unwrap_or_default(),
            })
        })
        .map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for r in rows.flatten() {
        result.push(r);
    }

    Ok(result)
}

pub fn load_orders_for_ad(
    conn: &Connection,
    adv_no: &str,
    limit: i64,
) -> Result<Vec<AdLinkedOrder>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT
                order_number, order_type, asset, fiat_currency,
                fiat_amount, crypto_amount, unit_price, commission_usdt,
                COALESCE(pay_method, '-'), COALESCE(counterparty, '-'),
                COALESCE(order_date, '-'), COALESCE(order_status, 'COMPLETED')
             FROM binance_orders
             WHERE adv_no = ?1 AND source != 'DEMO'
             ORDER BY create_timestamp DESC
             LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(rusqlite::params![adv_no.trim(), limit.clamp(1, 200)], |row| {
            Ok(AdLinkedOrder {
                order_number: row.get(0)?,
                order_type: row.get(1)?,
                asset: row.get(2)?,
                fiat_currency: row.get(3)?,
                fiat_amount: row.get(4).unwrap_or(0.0),
                crypto_amount: row.get(5).unwrap_or(0.0),
                unit_price: row.get(6).unwrap_or(0.0),
                commission_usdt: row.get(7).unwrap_or(0.0),
                pay_method: row.get(8)?,
                counterparty: row.get(9)?,
                order_date: row.get(10)?,
                order_status: row.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for r in rows.flatten() {
        result.push(r);
    }

    Ok(result)
}
