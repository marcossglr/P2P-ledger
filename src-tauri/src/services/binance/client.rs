use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use hmac::{Hmac, Mac, KeyInit};
use sha2::Sha256;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::sync::OnceLock;

type HmacSha256 = Hmac<Sha256>;

pub(super) const BINANCE_BASE_URL: &str = "https://api.binance.com";
pub(super) const P2P_PUBLIC_BASE_URL: &str = "https://p2p.binance.com";

/// Cliente HTTP global reutilizable (Keep-Alive / TLS session reuse / HTTP2)
/// para evitar DNS + TCP + TLS handshake en cada petición de sincronización.
pub(super) fn shared_http_client() -> Result<&'static reqwest::blocking::Client, String> {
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

pub(super) fn sign_query(query: &str, secret: &str) -> String {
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

