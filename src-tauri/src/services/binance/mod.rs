pub mod ads;
pub mod client;
pub mod market;
pub mod orders;

pub use ads::*;
pub use client::*;
pub use market::*;
pub use orders::*;

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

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
