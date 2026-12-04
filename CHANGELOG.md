# Changelog

Todos los cambios relevantes de **P2P Ledger** (arquitectura nativa en Tauri v2 + Rust + React) se documentan en este archivo siguiendo [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y [Versionado Semántico](https://semver.org/lang/es/).

---

## [Unreleased]

### Added
- Aplicación nativa de escritorio multiplataforma con **Tauri v2**, backend y base de datos SQLite embebida en **Rust**.
- Auditoría financiera P2P: costo promedio ponderado (WAC), precio ponderado de venta (WAP), spreads netos y control de comisiones bancarias.
- Control de inventario y arqueos bancarios mediante Puntos de Anclaje y soporte multi-workspace (perfiles).
- Sincronización con Binance P2P (poller en segundo plano en Rust, órdenes activas, anuncios y libro de mercado en vivo) e importación de CSV.
- Sistema de respaldos locales SQLite y auto-actualizaciones firmadas desde GitHub Releases.
- Pipeline automatizado de releases multiplataforma (Windows `.exe`/`.msi` y Linux `.rpm`/`.deb`/`.AppImage`) en modo borrador con validación de versiones.
