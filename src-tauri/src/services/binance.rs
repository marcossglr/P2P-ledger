use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use hmac::{Hmac, Mac, KeyInit};
use sha2::Sha256;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::collections::HashMap;
use std::sync::OnceLock;

type HmacSha256 = Hmac<Sha256>;

const BINANCE_BASE_URL: &str = "https://api.binance.com";
const P2P_PUBLIC_BASE_URL: &str = "https://p2p.binance.com";

/// Cliente HTTP global reutilizable (Keep-Alive / TLS session reuse / HTTP2)
/// para evitar DNS + TCP + TLS handshake en cada petición de sincronización.
fn shared_http_client() -> Result<&'static reqwest::blocking::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::blocking::Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(15))
                .connect_timeout(Duration::from_secs(8))
                .pool_idle_timeout(Duration::from_secs(90))
                .pool_max_idle_per_host(8)
                .tcp_keepalive(Duration::from_secs(30))
                .build()
                .map_err(|e| format!("Error inicializando cliente HTTP: {}", e))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BinanceConfigResponse {
    pub configured: bool,
    pub masked_api_key: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FundingWalletResponse {
    pub asset: String,
    pub free: f64,
    pub locked: f64,
    pub total: f64,
    pub source: String,
    pub updated_at: String,
}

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

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct P2PNormalizedAd {
    pub adv_no: String,
    pub trade_type: String,
    pub asset: String,
    pub fiat: String,
    pub price: f64,
    pub available_qty: f64,
    pub min_fiat: f64,
    pub max_fiat: f64,
    pub pay_methods: Vec<String>,
    pub pay_identifiers: Vec<String>,
    pub advertiser: String,
    pub user_type: String,
    pub month_orders: i64,
    pub month_finish_rate: f64,
    pub positive_rate: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct P2PSideStats {
    pub count: usize,
    pub best: Option<f64>,
    pub worst: Option<f64>,
    pub avg: Option<f64>,
    pub median: Option<f64>,
    pub top_avg: Option<f64>,
    pub weighted_avg: Option<f64>,
    pub total_available: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct P2PSideResult {
    pub stats: P2PSideStats,
    pub total_reported: usize,
    pub ads: Vec<P2PNormalizedAd>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct P2PSpreadInfo {
    pub absolute: Option<f64>,
    pub percent: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PublicMarketSnapshot {
    pub asset: String,
    pub fiat: String,
    pub buy: P2PSideResult,
    pub sell: P2PSideResult,
    pub spread: P2PSpreadInfo,
    pub latency_ms: u128,
    pub fetched_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BinancePaymentMethod {
    pub identifier: String,
    pub name: String,
    pub short_name: Option<String>,
    pub bg_color: Option<String>,
    pub icon_url: Option<String>,
    pub is_hot: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BinanceCryptoAsset {
    pub id: String,
    pub label: String,
    pub name: String,
    pub icon_url: Option<String>,
}

pub fn get_saved_config(conn: &Connection) -> Result<BinanceConfigResponse, rusqlite::Error> {
    let mut stmt = conn.prepare("SELECT api_key, api_secret FROM binance_configs ORDER BY id DESC LIMIT 1")?;
    let mut rows = stmt.query([])?;

    if let Some(row) = rows.next()? {
        let api_key: String = row.get(0)?;
        let masked = if api_key.len() > 10 {
            format!("{}••••{}", &api_key[..6], &api_key[api_key.len() - 4..])
        } else {
            "Configurada".to_string()
        };
        Ok(BinanceConfigResponse {
            configured: true,
            masked_api_key: masked,
        })
    } else {
        Ok(BinanceConfigResponse {
            configured: false,
            masked_api_key: String::new(),
        })
    }
}

pub fn get_raw_credentials(conn: &Connection) -> Result<Option<(String, String)>, rusqlite::Error> {
    let mut stmt = conn.prepare("SELECT api_key, api_secret FROM binance_configs ORDER BY id DESC LIMIT 1")?;
    let mut rows = stmt.query([])?;

    if let Some(row) = rows.next()? {
        let api_key: String = row.get(0)?;
        let api_secret: String = row.get(1)?;
        Ok(Some((api_key.trim().to_string(), api_secret.trim().to_string())))
    } else {
        Ok(None)
    }
}

pub fn save_config(conn: &Connection, api_key: &str, api_secret: &str) -> Result<(), rusqlite::Error> {
    conn.execute("DELETE FROM binance_configs", [])?;
    conn.execute(
        "INSERT INTO binance_configs (api_key, api_secret) VALUES (?1, ?2)",
        [api_key, api_secret],
    )?;
    Ok(())
}

pub fn clear_config(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute("DELETE FROM binance_configs", [])?;
    Ok(())
}

pub fn current_timestamp_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn sign_query(query: &str, secret: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC can take key of any size");
    mac.update(query.as_bytes());
    let result = mac.finalize();
    hex::encode(result.into_bytes())
}

// ---------------------------------------------------------------------------
// 1. Funding Wallet Balance
// ---------------------------------------------------------------------------
pub fn fetch_funding_asset_balance_with_creds(
    creds: Option<(String, String)>,
    asset: &str,
) -> Result<FundingWalletResponse, String> {
    let (api_key, api_secret) = match creds {
        Some(c) => c,
        None => {
            return Ok(FundingWalletResponse {
                asset: asset.to_string(),
                free: 0.0,
                locked: 0.0,
                total: 0.0,
                source: "LOCAL".to_string(),
                updated_at: chrono::Local::now().to_rfc3339(),
            });
        }
    };

    let ts = current_timestamp_ms();
    let query_str = format!("timestamp={}&recvWindow=10000", ts);
    let signature = sign_query(&query_str, &api_secret);
    let url = format!("{}/sapi/v1/asset/get-funding-asset?{}&signature={}", BINANCE_BASE_URL, query_str, signature);

    let client = shared_http_client()?;

    let body = serde_json::json!({
        "asset": asset,
        "needBtcVal": "false"
    });

    let resp = client
        .post(&url)
        .header("X-MBX-APIKEY", api_key)
        .header("Content-Type", "application/json")
        .header("User-Agent", "P2PLedgerDesktop/1.0")
        .json(&body)
        .send()
        .map_err(|e| format!("Error de red al consultar Binance Funding Wallet: {}", e))?;

    if !resp.status().is_success() {
        let err_text = resp.text().unwrap_or_default();
        return Err(format!("Binance API Error: {}", err_text));
    }

    let items: Vec<serde_json::Value> = resp.json().map_err(|e| format!("Error parseando JSON de Binance: {}", e))?;

    for item in items {
        let item_asset = item.get("asset").and_then(|v| v.as_str()).unwrap_or("");
        if item_asset.eq_ignore_ascii_case(asset) {
            let free: f64 = item.get("free").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let locked: f64 = item.get("locked").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let freeze: f64 = item.get("freeze").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let withdrawing: f64 = item.get("withdrawing").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let total_locked = locked + freeze + withdrawing;
            let total = free + total_locked;

            return Ok(FundingWalletResponse {
                asset: asset.to_string(),
                free: (free * 100.0).round() / 100.0,
                locked: (total_locked * 100.0).round() / 100.0,
                total: (total * 100.0).round() / 100.0,
                source: "API".to_string(),
                updated_at: chrono::Local::now().to_rfc3339(),
            });
        }
    }

    Ok(FundingWalletResponse {
        asset: asset.to_string(),
        free: 0.0,
        locked: 0.0,
        total: 0.0,
        source: "API".to_string(),
        updated_at: chrono::Local::now().to_rfc3339(),
    })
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

fn check_merchant_api_response(status: reqwest::StatusCode, raw_body: &str) -> Result<serde_json::Value, String> {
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

fn post_merchant_c2c(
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

// ---------------------------------------------------------------------------
// 4. Public Market Stats & Depth
// ---------------------------------------------------------------------------

fn parse_safe_f64(val: Option<&serde_json::Value>) -> f64 {
    match val {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn parse_safe_i64(val: Option<&serde_json::Value>) -> i64 {
    match val {
        Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(serde_json::Value::String(s)) => s.parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

fn normalize_p2p_ad(item: &serde_json::Value) -> Option<P2PNormalizedAd> {
    let adv = item.get("adv")?;
    let advertiser = item.get("advertiser");

    let price = parse_safe_f64(adv.get("price"));
    if price <= 0.0 {
        return None;
    }

    let surplus_amt = parse_safe_f64(adv.get("surplusAmount"));
    let tradable_qty = parse_safe_f64(adv.get("tradableQuantity"));
    let available_qty = if surplus_amt > 0.0 { surplus_amt } else { tradable_qty };

    let min_fiat = parse_safe_f64(adv.get("minSingleTransAmount"));
    let dyn_max = parse_safe_f64(adv.get("dynamicMaxSingleTransAmount"));
    let max_trans = parse_safe_f64(adv.get("maxSingleTransAmount"));
    let max_fiat = if dyn_max > 0.0 { dyn_max } else { max_trans };

    let mut pay_methods = Vec::new();
    let mut pay_identifiers = Vec::new();
    if let Some(tms) = adv.get("tradeMethods").and_then(|v| v.as_array()) {
        for tm in tms {
            let ident = tm.get("identifier").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let name = tm.get("tradeMethodName").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if !name.is_empty() {
                pay_methods.push(name.clone());
            } else if !ident.is_empty() {
                pay_methods.push(ident.clone());
            }

            if !ident.is_empty() {
                pay_identifiers.push(ident);
            } else if !name.is_empty() {
                pay_identifiers.push(name);
            }
        }
    }

    let nick_name = advertiser
        .and_then(|a| a.get("nickName"))
        .and_then(|v| v.as_str())
        .unwrap_or("-")
        .to_string();

    let user_type = advertiser
        .and_then(|a| a.get("userType"))
        .and_then(|v| v.as_str())
        .unwrap_or("user")
        .to_string();

    let month_orders = advertiser
        .and_then(|a| a.get("monthOrderCount"))
        .map(|v| parse_safe_i64(Some(v)))
        .unwrap_or(0);

    let month_finish_rate = advertiser
        .and_then(|a| a.get("monthFinishRate"))
        .map(|v| parse_safe_f64(Some(v)))
        .unwrap_or(0.0);

    let positive_rate = advertiser
        .and_then(|a| a.get("positiveRate"))
        .map(|v| parse_safe_f64(Some(v)))
        .unwrap_or(0.0);

    Some(P2PNormalizedAd {
        adv_no: adv.get("advNo").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        trade_type: adv.get("tradeType").and_then(|v| v.as_str()).unwrap_or("").to_uppercase(),
        asset: adv.get("asset").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        fiat: adv.get("fiatUnit").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        price,
        available_qty,
        min_fiat,
        max_fiat,
        pay_methods,
        pay_identifiers,
        advertiser: nick_name,
        user_type,
        month_orders,
        month_finish_rate,
        positive_rate,
    })
}

fn compute_side_stats_from_ads(ads: &[P2PNormalizedAd], trade_type: &str, top_n: usize) -> P2PSideStats {
    let mut prices: Vec<f64> = ads.iter().map(|a| a.price).filter(|&p| p > 0.0).collect();
    if prices.is_empty() {
        return P2PSideStats {
            count: 0,
            best: None,
            worst: None,
            avg: None,
            median: None,
            top_avg: None,
            weighted_avg: None,
            total_available: 0.0,
        };
    }

    if trade_type.eq_ignore_ascii_case("BUY") {
        prices.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    } else {
        prices.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    }

    let count = prices.len();
    let best = prices.first().copied();
    let worst = prices.last().copied();
    let avg = Some(prices.iter().sum::<f64>() / count as f64);

    let median = if count % 2 == 1 {
        Some(prices[count / 2])
    } else {
        Some((prices[count / 2 - 1] + prices[count / 2]) / 2.0)
    };

    let take_n = top_n.max(1).min(count);
    let top_avg = Some(prices.iter().take(take_n).sum::<f64>() / take_n as f64);

    let total_available: f64 = ads.iter().map(|a| a.available_qty).sum();
    let weighted_avg = if total_available > 0.0 {
        let weighted_sum: f64 = ads.iter().map(|a| a.price * a.available_qty).sum();
        Some(weighted_sum / total_available)
    } else {
        top_avg
    };

    P2PSideStats {
        count,
        best: best.map(|v| (v * 10000.0).round() / 10000.0),
        worst: worst.map(|v| (v * 10000.0).round() / 10000.0),
        avg: avg.map(|v| (v * 10000.0).round() / 10000.0),
        median: median.map(|v| (v * 10000.0).round() / 10000.0),
        top_avg: top_avg.map(|v| (v * 10000.0).round() / 10000.0),
        weighted_avg: weighted_avg.map(|v| (v * 10000.0).round() / 10000.0),
        total_available: (total_available * 100.0).round() / 100.0,
    }
}

pub fn fetch_public_market_snapshot(
    fiat: &str,
    asset: &str,
    pay_types: &[String],
    amount: Option<f64>,
    only_merchants: bool,
) -> Result<PublicMarketSnapshot, String> {
    let start_time = std::time::Instant::now();
    let client = shared_http_client()?;

    let publisher_type = if only_merchants { Some("merchant") } else { None };

    let fetch_side = |trade_type: &str| -> Result<(usize, Vec<P2PNormalizedAd>), String> {
        let body = serde_json::json!({
            "asset": asset,
            "fiat": fiat,
            "merchantCheck": only_merchants,
            "page": 1,
            "payTypes": pay_types,
            "publisherType": publisher_type,
            "rows": 20,
            "tradeType": trade_type,
            "transAmount": amount,
            "countries": [],
            "proMerchantAds": false,
            "shieldMerchantAds": false
        });

        let url = format!("{}/bapi/c2c/v2/friendly/c2c/adv/search", P2P_PUBLIC_BASE_URL);
        let resp = client
            .post(&url)
            .header("Content-Type", "application/json")
            .header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36")
            .header("Origin", P2P_PUBLIC_BASE_URL)
            .header("Referer", format!("{}/es/trade/all-payments/{}?fiat={}", P2P_PUBLIC_BASE_URL, asset, fiat))
            .json(&body)
            .send()
            .map_err(|e| format!("Error consultando mercado público P2P: {}", e))?;

        if !resp.status().is_success() {
            return Ok((0, Vec::new()));
        }

        let data: serde_json::Value = resp.json().unwrap_or_default();
        let total = parse_safe_i64(data.get("total")) as usize;
        let mut ads = Vec::new();

        if let Some(items) = data.get("data").and_then(|v| v.as_array()) {
            for item in items {
                if let Some(norm) = normalize_p2p_ad(item) {
                    ads.push(norm);
                }
            }
        }

        Ok((total, ads))
    };

    // Consultar ambos lados del libro (BUY y SELL) en paralelo
    let (buy_res, sell_res) = std::thread::scope(|s| {
        let buy_h = s.spawn(|| fetch_side("BUY"));
        let sell_h = s.spawn(|| fetch_side("SELL"));
        let b = buy_h
            .join()
            .map_err(|_| "Error en hilo de mercado público BUY".to_string())?;
        let sl = sell_h
            .join()
            .map_err(|_| "Error en hilo de mercado público SELL".to_string())?;
        Ok::<_, String>((b, sl))
    })?;
    let (buy_total, buy_ads) = buy_res?;
    let (sell_total, sell_ads) = sell_res?;

    let buy_stats = compute_side_stats_from_ads(&buy_ads, "BUY", 5);
    let sell_stats = compute_side_stats_from_ads(&sell_ads, "SELL", 5);

    let mut spread_abs = None;
    let mut spread_pct = None;
    if let (Some(b_best), Some(s_best)) = (buy_stats.best, sell_stats.best) {
        let abs = b_best - s_best;
        spread_abs = Some((abs * 10000.0).round() / 10000.0);
        if s_best > 0.0 {
            spread_pct = Some(((abs / s_best) * 10000.0).round() / 100.0);
        }
    }

    let latency_ms = start_time.elapsed().as_millis();
    let fetched_at = chrono::Utc::now().to_rfc3339();

    Ok(PublicMarketSnapshot {
        asset: asset.to_uppercase(),
        fiat: fiat.to_uppercase(),
        buy: P2PSideResult {
            stats: buy_stats,
            total_reported: buy_total,
            ads: buy_ads,
        },
        sell: P2PSideResult {
            stats: sell_stats,
            total_reported: sell_total,
            ads: sell_ads,
        },
        spread: P2PSpreadInfo {
            absolute: spread_abs,
            percent: spread_pct,
        },
        latency_ms,
        fetched_at,
    })
}

// ---------------------------------------------------------------------------
// 5. Binance Fiat Payment Methods & Supported Crypto Assets
// ---------------------------------------------------------------------------

pub fn fetch_binance_payment_methods(fiat: &str) -> Result<Vec<BinancePaymentMethod>, String> {
    let client = shared_http_client()?;

    let fiat_clean = fiat.trim().to_uppercase();
    let url = format!("{}/bapi/c2c/v2/public/c2c/adv/filter-conditions", P2P_PUBLIC_BASE_URL);

    let resp = client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36")
        .header("Origin", P2P_PUBLIC_BASE_URL)
        .json(&serde_json::json!({ "fiat": fiat_clean }))
        .send()
        .map_err(|e| format!("Error consultando métodos de pago P2P: {}", e))?;

    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let data: serde_json::Value = resp.json().unwrap_or_default();
    let raw_methods = data.get("data").and_then(|d| d.get("tradeMethods")).and_then(|v| v.as_array());

    let mut result = Vec::new();
    if let Some(methods) = raw_methods {
        for (idx, m) in methods.iter().enumerate() {
            let ident = m.get("identifier").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let name = m.get("tradeMethodName").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let short_name = m.get("tradeMethodShortName").and_then(|v| v.as_str()).map(|s| s.trim().to_string());
            let bg_color = m.get("tradeMethodBgColor").and_then(|v| v.as_str()).map(|s| s.trim().to_string());
            let icon_url = m.get("iconUrlColor").and_then(|v| v.as_str()).map(|s| s.trim().to_string());

            let display_ident = if !ident.is_empty() { ident } else { name.clone() };
            let display_name = if !name.is_empty() { name } else { display_ident.clone() };

            if !display_ident.is_empty() || !display_name.is_empty() {
                result.push(BinancePaymentMethod {
                    identifier: display_ident,
                    name: display_name,
                    short_name,
                    bg_color,
                    icon_url,
                    is_hot: idx < 6,
                });
            }
        }
    }

    Ok(result)
}

pub fn fetch_binance_crypto_assets(fiat: &str) -> Result<Vec<BinanceCryptoAsset>, String> {
    let client = shared_http_client()?;

    let fiat_clean = fiat.trim().to_uppercase();
    let url = format!("{}/bapi/c2c/v2/friendly/c2c/portal/config", P2P_PUBLIC_BASE_URL);

    let resp = client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36")
        .header("Origin", P2P_PUBLIC_BASE_URL)
        .json(&serde_json::json!({ "fiat": fiat_clean }))
        .send()
        .map_err(|e| format!("Error consultando criptoactivos P2P: {}", e))?;

    let fallback = vec![
        BinanceCryptoAsset { id: "USDT".to_string(), label: "USDT".to_string(), name: "Tether".to_string(), icon_url: None },
        BinanceCryptoAsset { id: "BTC".to_string(), label: "BTC".to_string(), name: "Bitcoin".to_string(), icon_url: None },
        BinanceCryptoAsset { id: "ETH".to_string(), label: "ETH".to_string(), name: "Ethereum".to_string(), icon_url: None },
        BinanceCryptoAsset { id: "USDC".to_string(), label: "USDC".to_string(), name: "USD Coin".to_string(), icon_url: None },
        BinanceCryptoAsset { id: "BNB".to_string(), label: "BNB".to_string(), name: "BNB".to_string(), icon_url: None },
    ];

    if !resp.status().is_success() {
        return Ok(fallback);
    }

    let data: serde_json::Value = resp.json().unwrap_or_default();
    let areas = data.get("data").and_then(|d| d.get("areas")).and_then(|v| v.as_array());

    if let Some(area_list) = areas {
        let p2p_area = area_list.iter().find(|a| {
            a.get("area").and_then(|v| v.as_str()) == Some("P2P")
        }).or_else(|| {
            area_list.iter().find(|a| a.get("area").and_then(|v| v.as_str()) == Some("EXPRESS"))
        });

        if let Some(area) = p2p_area {
            let trade_sides = area.get("tradeSides").and_then(|v| v.as_array());
            let side = trade_sides.and_then(|sides| {
                sides.iter().find(|s| s.get("side").and_then(|v| v.as_str()) == Some("BUY"))
                    .or_else(|| sides.first())
            });

            if let Some(side_obj) = side {
                if let Some(assets) = side_obj.get("assets").and_then(|v| v.as_array()) {
                    let mut seen = std::collections::HashSet::new();
                    let mut result = Vec::new();

                    for item in assets {
                        let sym = item.get("asset").and_then(|v| v.as_str()).unwrap_or("").trim().to_uppercase();
                        if sym.is_empty() || seen.contains(&sym) {
                            continue;
                        }
                        seen.insert(sym.clone());
                        let desc = item.get("description").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                        let icon = item.get("iconUrl").and_then(|v| v.as_str()).map(|s| s.trim().to_string());

                        result.push(BinanceCryptoAsset {
                            id: sym.clone(),
                            label: sym.clone(),
                            name: if !desc.is_empty() { desc } else { sym },
                            icon_url: icon,
                        });
                    }

                    if !result.is_empty() {
                        return Ok(result);
                    }
                }
            }
        }
    }

    Ok(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_merchant_counterparty_buy_and_sell() {
        let buy_item = serde_json::json!({
            "tradeType": "BUY",
            "buyerNickname": "merchant_me",
            "sellerNickname": "User-870e3"
        });
        assert_eq!(
            extract_merchant_counterparty(&buy_item),
            Some("User-870e3".to_string())
        );

        let sell_item = serde_json::json!({
            "tradeType": "SELL",
            "buyerNickname": "AriannaSL",
            "sellerNickname": "merchant_me"
        });
        assert_eq!(
            extract_merchant_counterparty(&sell_item),
            Some("AriannaSL".to_string())
        );

        let empty_item = serde_json::json!({
            "tradeType": "SELL",
            "buyerNickname": "  ",
            "sellerNickname": "merchant_me"
        });
        assert_eq!(extract_merchant_counterparty(&empty_item), None);
    }

    #[test]
    fn test_is_unmasked_nickname() {
        assert!(is_unmasked_nickname("User-870e3"));
        assert!(is_unmasked_nickname("AriannaSL"));
        assert!(!is_unmasked_nickname("Use***"));
        assert!(!is_unmasked_nickname("Ari***"));
        assert!(!is_unmasked_nickname("-"));
        assert!(!is_unmasked_nickname("   "));
    }

    #[test]
    fn test_save_orders_batch_heals_masked_counterparty_without_downgrading() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        conn.execute_batch(
            "CREATE TABLE bank_accounts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL
            );
            CREATE TABLE binance_orders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                order_number TEXT UNIQUE NOT NULL,
                adv_no TEXT,
                order_type TEXT NOT NULL,
                asset TEXT DEFAULT 'USDT',
                fiat_currency TEXT DEFAULT 'VES',
                fiat_amount REAL DEFAULT 0.0,
                crypto_amount REAL DEFAULT 0.0,
                unit_price REAL DEFAULT 0.0,
                commission_usdt REAL DEFAULT 0.0,
                pay_method TEXT,
                counterparty TEXT,
                create_timestamp INTEGER DEFAULT 0,
                order_date TEXT,
                order_status TEXT DEFAULT 'COMPLETED',
                source TEXT DEFAULT 'API',
                bank_account_id INTEGER
            );",
        )
        .expect("schema");

        let masked_order = NormalizedC2cOrder {
            order_number: "ORD-1".to_string(),
            adv_no: "ADV-1".to_string(),
            order_type: "COMPRA".to_string(),
            asset: "USDT".to_string(),
            fiat_currency: "VES".to_string(),
            fiat_amount: 1000.0,
            crypto_amount: 10.0,
            unit_price: 100.0,
            commission_usdt: 0.0,
            pay_method: "Banesco".to_string(),
            counterparty: "Use***".to_string(),
            create_timestamp: 1700000000000,
            order_date: "2026-01-01T00:00:00Z".to_string(),
            order_status: "COMPLETED".to_string(),
            source: "API".to_string(),
        };

        save_orders_batch(&conn, &[masked_order.clone()], 1700000000000, 1700000001000, "FULL_180D")
            .expect("initial save");

        // 1. Incoming unmasked nick heals the masked nick -> counts as 1 real update
        let mut healed_order = masked_order.clone();
        healed_order.counterparty = "User-870e3".to_string();
        let heal_res = save_orders_batch(&conn, &[healed_order.clone()], 1700000000000, 1700000001000, "INCREMENTAL")
            .expect("heal save");
        assert_eq!(heal_res.updated_orders, 1);

        let cp_after_heal: String = conn
            .query_row(
                "SELECT counterparty FROM binance_orders WHERE order_number = 'ORD-1'",
                [],
                |row| row.get(0),
            )
            .expect("query healed");
        assert_eq!(cp_after_heal, "User-870e3");

        // 2. Re-saving identical order does NOT count as updated (dirty flag = 0)
        let noop_res = save_orders_batch(&conn, &[healed_order.clone()], 1700000000000, 1700000001000, "INCREMENTAL")
            .expect("noop save");
        assert_eq!(noop_res.updated_orders, 0);
        assert_eq!(noop_res.new_orders, 0);

        // 3. Incoming masked nick does NOT overwrite the already-unmasked nick and reports 0 updates
        let masked_res = save_orders_batch(&conn, &[masked_order], 1700000000000, 1700000001000, "INCREMENTAL")
            .expect("preserve save");
        assert_eq!(masked_res.updated_orders, 0);

        let cp_after_masked: String = conn
            .query_row(
                "SELECT counterparty FROM binance_orders WHERE order_number = 'ORD-1'",
                [],
                |row| row.get(0),
            )
            .expect("query preserved");
        assert_eq!(cp_after_masked, "User-870e3");

        // 4. Status transition counts as 1 real update
        let mut status_changed = healed_order;
        status_changed.order_status = "CANCELLED".to_string();
        let status_res = save_orders_batch(&conn, &[status_changed], 1700000000000, 1700000001000, "INCREMENTAL")
            .expect("status save");
        assert_eq!(status_res.updated_orders, 1);
    }

    #[test]
    fn test_parse_user_ad_and_status_normalization() {
        let raw = serde_json::json!({
            "advNo": "1234567890",
            "tradeType": "SELL",
            "asset": "USDT",
            "fiatUnit": "VES",
            "price": "56.45",
            "priceType": 2,
            "priceFloatingRatio": "101.2",
            "surplusAmount": "250.0",
            "initAmount": "1000.0",
            "minSingleTransAmount": "5000",
            "maxSingleTransAmount": "50000",
            "dynamicMaxSingleTransAmount": "14112.5",
            "advStatus": 3,
            "payTimeLimit": 15,
            "classify": "profession",
            "remarks": "Solo titulares",
            "autoReplyMsg": "Hola, envía comprobante",
            "buyerKycLimit": 1,
            "buyerRegDaysLimit": 30,
            "tradeMethods": [
                {
                    "payId": "999",
                    "identifier": "Banesco",
                    "tradeMethodName": "Banesco",
                    "payType": "BANK"
                }
            ]
        });

        let ad = parse_user_ad(&raw, "2026-12-03T12:00:00Z").expect("parsed ad");
        assert_eq!(ad.adv_no, "1234567890");
        assert_eq!(ad.adv_type, "VENTA");
        assert_eq!(ad.status_code, "3");
        assert_eq!(ad.status_label, "PAUSADO");
        assert!(!ad.is_active);
        assert_eq!(ad.price_type, 2);
        assert!((ad.price_floating_ratio - 101.2).abs() < 1e-6);
        assert!((ad.fill_pct - 75.0).abs() < 1e-6);
        assert_eq!(ad.trade_methods, vec!["Banesco"]);
        assert_eq!(ad.trade_method_details[0].pay_id.as_deref(), Some("999"));
        assert_eq!(ad.remarks, "Solo titulares");
    }

    #[test]
    fn test_save_ads_and_compute_order_stats() {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        conn.execute_batch(
            "CREATE TABLE binance_ads (
                adv_no TEXT PRIMARY KEY,
                adv_type TEXT NOT NULL,
                adv_type_raw TEXT NOT NULL,
                asset TEXT NOT NULL DEFAULT 'USDT',
                fiat_unit TEXT NOT NULL DEFAULT 'VES',
                price REAL DEFAULT 0.0,
                price_type INTEGER DEFAULT 1,
                price_floating_ratio REAL DEFAULT 100.0,
                surplus_amount REAL DEFAULT 0.0,
                init_amount REAL DEFAULT 0.0,
                tradable_quantity REAL DEFAULT 0.0,
                min_fiat REAL DEFAULT 0.0,
                max_fiat REAL DEFAULT 0.0,
                dynamic_max_fiat REAL DEFAULT 0.0,
                status_code TEXT DEFAULT '1',
                status_label TEXT DEFAULT 'ACTIVO',
                is_active INTEGER DEFAULT 1,
                pay_time_limit INTEGER DEFAULT 15,
                classify TEXT DEFAULT 'mass',
                trade_methods_json TEXT DEFAULT '[]',
                remarks TEXT DEFAULT '',
                auto_reply_msg TEXT DEFAULT '',
                buyer_kyc_limit INTEGER DEFAULT 0,
                buyer_reg_days_limit INTEGER DEFAULT 0,
                buyer_btc_position_limit REAL DEFAULT 0.0,
                create_time INTEGER DEFAULT 0,
                adv_update_time INTEGER DEFAULT 0,
                synced_at TEXT NOT NULL
            );
            CREATE TABLE binance_orders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                order_number TEXT UNIQUE NOT NULL,
                adv_no TEXT,
                order_type TEXT NOT NULL,
                asset TEXT DEFAULT 'USDT',
                fiat_currency TEXT DEFAULT 'VES',
                fiat_amount REAL DEFAULT 0.0,
                crypto_amount REAL DEFAULT 0.0,
                unit_price REAL DEFAULT 0.0,
                commission_usdt REAL DEFAULT 0.0,
                pay_method TEXT,
                counterparty TEXT,
                create_timestamp INTEGER DEFAULT 0,
                order_date TEXT,
                order_status TEXT DEFAULT 'COMPLETED',
                source TEXT DEFAULT 'API'
            );",
        )
        .expect("schema");

        let raw_detail = serde_json::json!({
            "advNo": "ADV-100",
            "tradeType": "BUY",
            "asset": "USDT",
            "fiatUnit": "VES",
            "price": "55.00",
            "surplusAmount": "400.0",
            "initAmount": "500.0",
            "advStatus": "1",
            "remarks": "Pago rápido",
            "tradeMethods": [{ "identifier": "PagoMovil", "tradeMethodName": "Pago Movil" }]
        });
        let ad_detail = parse_user_ad(&raw_detail, "2026-12-03T12:00:00Z").unwrap();
        save_ads_batch(&conn, &[ad_detail]).expect("save detail");

        // Subsequent list sync omits remarks -> must preserve existing remarks
        let raw_list = serde_json::json!({
            "advNo": "ADV-100",
            "tradeType": "BUY",
            "asset": "USDT",
            "fiatUnit": "VES",
            "price": "55.20",
            "surplusAmount": "300.0",
            "initAmount": "500.0",
            "advStatus": "1",
            "tradeMethods": [{ "identifier": "PagoMovil", "tradeMethodName": "Pago Movil" }]
        });
        let ad_list = parse_user_ad(&raw_list, "2026-12-03T12:05:00Z").unwrap();
        save_ads_batch(&conn, &[ad_list]).expect("save list");

        conn.execute(
            "INSERT INTO binance_orders (order_number, adv_no, order_type, asset, fiat_currency, fiat_amount, crypto_amount, unit_price, commission_usdt, pay_method, counterparty, create_timestamp, order_date, order_status, source)
             VALUES ('O1', 'ADV-100', 'COMPRA', 'USDT', 'VES', 5500.0, 100.0, 55.0, 0.1, 'Pago Movil', 'Alice', 1700000000000, '2026-12-03T10:00:00Z', 'COMPLETED', 'API'),
                    ('O2', 'ADV-100', 'COMPRA', 'USDT', 'VES', 2760.0, 50.0, 55.2, 0.05, 'Pago Movil', 'Bob', 1700000005000, '2026-12-03T11:00:00Z', 'CANCELLED', 'API')",
            [],
        )
        .expect("insert orders");

        let loaded = load_stored_ads_with_stats(&conn).expect("load ads");
        assert_eq!(loaded.len(), 1);
        let ad = &loaded[0];
        assert_eq!(ad.remarks, "Pago rápido");
        assert!((ad.price - 55.20).abs() < 1e-6);
        assert_eq!(ad.stats.total_orders, 2);
        assert_eq!(ad.stats.completed_orders, 1);
        assert_eq!(ad.stats.cancelled_orders, 1);
        assert!((ad.stats.total_crypto_volume - 100.0).abs() < 1e-6);
        assert!((ad.stats.completion_rate - 50.0).abs() < 1e-6);

        let linked = load_orders_for_ad(&conn, "ADV-100", 10).expect("load orders");
        assert_eq!(linked.len(), 2);

        // Reconciliar anuncios cerrados: si Binance ya no devuelve ADV-100, se marca CERRADO
        let closed_count = reconcile_closed_ads(&conn, &[]).expect("reconcile closed");
        assert_eq!(closed_count, 1);
        let loaded_after_close = load_stored_ads_with_stats(&conn).expect("load after close");
        assert!(loaded_after_close.is_empty());
    }
}
