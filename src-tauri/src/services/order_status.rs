/// Dominio canónico de estados de órdenes Binance C2C.
///
/// Fuente de verdad alineada directamente con los estados oficiales devueltos por:
/// - `/sapi/v1/c2c/orderMatch/listUserOrderHistory` (strings oficiales)
/// - `/sapi/v1/c2c/orderMatch/listOrders` y `getUserOrderDetail` (códigos numéricos 1..7)
/// - Exportaciones CSV de Binance P2P (inglés / español)
pub const STATUS_PENDING: &str = "PENDING";
pub const STATUS_TRADING: &str = "TRADING";
pub const STATUS_BUYER_PAYED: &str = "BUYER_PAYED";
pub const STATUS_DISTRIBUTING: &str = "DISTRIBUTING";
pub const STATUS_COMPLETED: &str = "COMPLETED";
pub const STATUS_IN_APPEAL: &str = "IN_APPEAL";
pub const STATUS_CANCELLED: &str = "CANCELLED";
pub const STATUS_CANCELLED_BY_SYSTEM: &str = "CANCELLED_BY_SYSTEM";

/// Alias legacy preservado para bases de datos / backups anteriores a la migración.
#[allow(dead_code)]
pub const STATUS_LEGACY_IN_PROGRESS: &str = "IN_PROGRESS";

/// Cláusula SQL para estados activos (no terminales), incluyendo el alias legacy `IN_PROGRESS`.
#[allow(dead_code)]
pub const ACTIVE_STATUSES_SQL: &str =
    "'PENDING', 'TRADING', 'BUYER_PAYED', 'DISTRIBUTING', 'IN_APPEAL', 'IN_PROGRESS'";

/// Cláusula SQL para estados cancelados (manuales o por sistema/expiración).
#[allow(dead_code)]
pub const CANCELLED_STATUSES_SQL: &str = "'CANCELLED', 'CANCELLED_BY_SYSTEM'";

/// Cláusula SQL para estados terminales (cerrados en el libro histórico).
#[allow(dead_code)]
pub const TERMINAL_STATUSES_SQL: &str = "'COMPLETED', 'CANCELLED', 'CANCELLED_BY_SYSTEM'";

/// Normaliza un valor JSON de `orderStatus` proveniente de Binance API (string o entero 1..7).
pub fn normalize_binance_status_value(val: Option<&serde_json::Value>) -> String {
    match val {
        Some(serde_json::Value::String(s)) => normalize_binance_status(s),
        Some(serde_json::Value::Number(n)) => normalize_binance_status(&n.to_string()),
        _ => STATUS_TRADING.to_string(),
    }
}

/// Normaliza un estado crudo (Binance SAPI, Merchant API o CSV) al identificador oficial de Binance C2C.
/// Si llega un estado futuro desconocido de Binance, se preserva en mayúsculas sin colapsarlo.
pub fn normalize_binance_status(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return STATUS_TRADING.to_string();
    }

    let upper = trimmed.to_uppercase();
    let normalized_key = upper.replace(['-', ' '], "_");

    match normalized_key.as_str() {
        "COMPLETED" | "COMPLETE" | "4" | "COMPLETADA" | "COMPLETADO" => {
            return STATUS_COMPLETED.to_string();
        }
        "CANCELLED_BY_SYSTEM"
        | "CANCELED_BY_SYSTEM"
        | "7"
        | "EXPIRED"
        | "EXPIRADA"
        | "EXPIRADO"
        | "CANCELADA_POR_SISTEMA"
        | "CANCELADO_POR_SISTEMA"
        | "SYSTEM_CANCELLED"
        | "SYSTEM_CANCELED" => {
            return STATUS_CANCELLED_BY_SYSTEM.to_string();
        }
        "CANCELLED" | "CANCELED" | "6" | "CANCELADA" | "CANCELADO" => {
            return STATUS_CANCELLED.to_string();
        }
        "IN_APPEAL"
        | "APPEALING"
        | "APPEAL"
        | "APPEAL_IN_PROGRESS"
        | "5"
        | "EN_APELACION"
        | "EN_APELACIÓN"
        | "APELACION"
        | "APELACIÓN" => {
            return STATUS_IN_APPEAL.to_string();
        }
        "DISTRIBUTING" | "3" | "DISTRIBUYENDO" | "LIBERANDO" => {
            return STATUS_DISTRIBUTING.to_string();
        }
        "BUYER_PAYED"
        | "BUYER_PAID"
        | "PAID"
        | "PAYED"
        | "2"
        | "PAGADA"
        | "PAGADO"
        | "COMPRADOR_PAGO"
        | "COMPRADOR_PAGÓ" => {
            return STATUS_BUYER_PAYED.to_string();
        }
        "TRADING" | "1" | "UNPAID" | "POR_PAGAR" | "ESPERANDO_PAGO" | "IN_PROGRESS"
        | "EN_PROCESO" => {
            return STATUS_TRADING.to_string();
        }
        "PENDING" | "PENDIENTE" => {
            return STATUS_PENDING.to_string();
        }
        _ => {}
    }

    // Fallbacks por subcadena para textos localizados en exportaciones CSV
    if (upper.contains("CANCEL") && upper.contains("SYSTEM"))
        || (upper.contains("CANCEL") && upper.contains("SISTEMA"))
        || upper.contains("EXPIRED")
        || upper.contains("EXPIRAD")
    {
        return STATUS_CANCELLED_BY_SYSTEM.to_string();
    }
    if upper.contains("CANCEL") {
        return STATUS_CANCELLED.to_string();
    }
    if upper.contains("APPEAL") || upper.contains("APELAC") || upper.contains("DISPUT") {
        return STATUS_IN_APPEAL.to_string();
    }
    if upper.contains("PAYED") || upper.contains("PAID") || upper.contains("PAGAD") {
        return STATUS_BUYER_PAYED.to_string();
    }
    if upper.contains("DISTRIBUT") || upper.contains("LIBERAN") {
        return STATUS_DISTRIBUTING.to_string();
    }
    if upper.contains("COMPLET") {
        return STATUS_COMPLETED.to_string();
    }
    if upper.contains("PEND") {
        return STATUS_PENDING.to_string();
    }
    if upper.contains("TRAD") || upper.contains("PROGRES") {
        return STATUS_TRADING.to_string();
    }

    // Preservar estado futuro desconocido tal cual en formato canónico
    normalized_key
}

/// Normaliza el estado proveniente de un CSV: si la celda viene vacía (CSV sin columna de estado),
/// asume `COMPLETED` para mantener compatibilidad con extractos históricos cerrados.
pub fn normalize_csv_status(raw: &str) -> String {
    if raw.trim().is_empty() {
        STATUS_COMPLETED.to_string()
    } else {
        normalize_binance_status(raw)
    }
}

pub fn is_completed_status(status: &str) -> bool {
    status.eq_ignore_ascii_case(STATUS_COMPLETED)
}

pub fn is_cancelled_status(status: &str) -> bool {
    status.eq_ignore_ascii_case(STATUS_CANCELLED)
        || status.eq_ignore_ascii_case(STATUS_CANCELLED_BY_SYSTEM)
}

#[allow(dead_code)]
pub fn is_terminal_status(status: &str) -> bool {
    is_completed_status(status) || is_cancelled_status(status)
}

/// Todo estado no terminal (incluyendo `IN_PROGRESS` legacy y eventuales estados futuros)
/// se considera activo para que sea visible en el Dock y no afecte el P&L contable.
#[allow(dead_code)]
pub fn is_active_status(status: &str) -> bool {
    !is_terminal_status(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_official_binance_strings_and_codes() {
        assert_eq!(normalize_binance_status("COMPLETED"), STATUS_COMPLETED);
        assert_eq!(normalize_binance_status("4"), STATUS_COMPLETED);
        assert_eq!(normalize_binance_status("PENDING"), STATUS_PENDING);
        assert_eq!(normalize_binance_status("TRADING"), STATUS_TRADING);
        assert_eq!(normalize_binance_status("1"), STATUS_TRADING);
        assert_eq!(normalize_binance_status("BUYER_PAYED"), STATUS_BUYER_PAYED);
        assert_eq!(normalize_binance_status("2"), STATUS_BUYER_PAYED);
        assert_eq!(normalize_binance_status("DISTRIBUTING"), STATUS_DISTRIBUTING);
        assert_eq!(normalize_binance_status("3"), STATUS_DISTRIBUTING);
        assert_eq!(normalize_binance_status("IN_APPEAL"), STATUS_IN_APPEAL);
        assert_eq!(normalize_binance_status("APPEALING"), STATUS_IN_APPEAL);
        assert_eq!(normalize_binance_status("5"), STATUS_IN_APPEAL);
        assert_eq!(normalize_binance_status("CANCELLED"), STATUS_CANCELLED);
        assert_eq!(normalize_binance_status("6"), STATUS_CANCELLED);
        assert_eq!(
            normalize_binance_status("CANCELLED_BY_SYSTEM"),
            STATUS_CANCELLED_BY_SYSTEM
        );
        assert_eq!(normalize_binance_status("7"), STATUS_CANCELLED_BY_SYSTEM);
        assert_eq!(normalize_binance_status("EXPIRED"), STATUS_CANCELLED_BY_SYSTEM);
    }

    #[test]
    fn normalizes_json_numbers_and_strings() {
        let n2 = serde_json::json!(2);
        let n5 = serde_json::json!(5);
        let s7 = serde_json::json!("CANCELLED_BY_SYSTEM");
        assert_eq!(normalize_binance_status_value(Some(&n2)), STATUS_BUYER_PAYED);
        assert_eq!(normalize_binance_status_value(Some(&n5)), STATUS_IN_APPEAL);
        assert_eq!(
            normalize_binance_status_value(Some(&s7)),
            STATUS_CANCELLED_BY_SYSTEM
        );
    }

    #[test]
    fn preserves_unknown_future_statuses_as_active() {
        let future = normalize_binance_status("ESCROW_HOLD");
        assert_eq!(future, "ESCROW_HOLD");
        assert!(is_active_status(&future));
        assert!(!is_completed_status(&future));
        assert!(!is_cancelled_status(&future));
    }

    #[test]
    fn classifies_legacy_and_csv_statuses_correctly() {
        assert!(is_active_status(STATUS_LEGACY_IN_PROGRESS));
        assert!(is_cancelled_status(STATUS_CANCELLED));
        assert!(is_cancelled_status(STATUS_CANCELLED_BY_SYSTEM));
        assert_eq!(normalize_csv_status(""), STATUS_COMPLETED);
        assert_eq!(normalize_csv_status("En apelación"), STATUS_IN_APPEAL);
        assert_eq!(normalize_csv_status("Cancelled by system"), STATUS_CANCELLED_BY_SYSTEM);
        assert_eq!(normalize_csv_status("Buyer Paid"), STATUS_BUYER_PAYED);
    }
}
