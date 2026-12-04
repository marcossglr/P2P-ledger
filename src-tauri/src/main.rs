#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod db;
mod services;
mod commands;

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Mutex;

use tauri::{Manager, WebviewWindowBuilder};
use db::{init_database, DbState};
use commands::banks::{
    get_bank_inventory,
    create_bank_account,
    update_bank_account,
    delete_bank_account,
    assign_order_to_bank,
};
use commands::operations::{
    get_system_health,
    get_operations,
    get_in_progress_orders,
    update_payment_channel,
    seed_demo_operations,
    clear_operations,
    system_reset,
};
use commands::binance::{
    get_binance_config,
    save_binance_config,
    delete_binance_config,
    get_funding_wallet,
    set_funding_wallet_manual,
    sync_binance_orders,
    get_my_ads,
    get_stored_my_ads,
    get_my_ad_detail,
    get_public_market_config,
    save_public_market_config,
    get_public_market_stats,
    get_payment_methods,
    get_crypto_assets,
    set_poller_config,
    trigger_poller_wake,
};
use commands::backups::{
    get_backups_list,
    create_db_backup,
    restore_db_backup,
    delete_db_backup,
    upload_db_backup,
    export_db_backup,
    import_binance_csv,
};
use commands::workspaces::{
    get_workspaces,
    create_workspace,
    switch_workspace,
    update_workspace,
    delete_workspace,
};
use services::workspaces::{
    load_or_init_workspaces_config,
    get_workspace_db_path,
};

const LEGACY_IDENTIFIER: &str = "com.p2pledger.app";

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn migrate_legacy_webview_data(app: &tauri::App) {
    let Ok(new_dir) = app.path().app_local_data_dir() else {
        return;
    };
    let old_dir = new_dir.with_file_name(LEGACY_IDENTIFIER);
    if old_dir == new_dir || !old_dir.is_dir() || new_dir.exists() {
        return;
    }
    if let Err(err) = copy_dir_recursive(&old_dir, &new_dir) {
        eprintln!("[P2P Ledger] No se pudo migrar el almacenamiento local del WebView: {err}");
        let _ = fs::remove_dir_all(&new_dir);
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Webview),
                ])
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            // Bank inventory
            get_bank_inventory,
            create_bank_account,
            update_bank_account,
            delete_bank_account,
            assign_order_to_bank,
            // Operations & analytics
            get_system_health,
            get_operations,
            get_in_progress_orders,
            update_payment_channel,
            seed_demo_operations,
            clear_operations,
            system_reset,
            // Binance
            get_binance_config,
            save_binance_config,
            delete_binance_config,
            get_funding_wallet,
            set_funding_wallet_manual,
            sync_binance_orders,
            get_my_ads,
            get_stored_my_ads,
            get_my_ad_detail,
            get_public_market_config,
            save_public_market_config,
            get_public_market_stats,
            get_payment_methods,
            get_crypto_assets,
            set_poller_config,
            trigger_poller_wake,
            // Backups & CSV
            get_backups_list,
            create_db_backup,
            restore_db_backup,
            delete_db_backup,
            upload_db_backup,
            export_db_backup,
            import_binance_csv,
            // Workspaces / Perfiles
            get_workspaces,
            create_workspace,
            switch_workspace,
            update_workspace,
            delete_workspace
        ])
        .setup(|app| {
            // 1. Migrar datos de versiones anteriores
            migrate_legacy_webview_data(app);

            // 2. Inicializar base de datos SQLite embebida según el workspace activo
            let ws_config = load_or_init_workspaces_config(app.handle());
            let db_path = get_workspace_db_path(app.handle(), &ws_config.active_workspace_id);
            let conn = init_database(&db_path).expect("Error al inicializar la base de datos SQLite");
            app.manage(DbState {
                conn: Mutex::new(conn),
            });
            app.manage(services::poller::PollerState::default());

            // 3. Crear la ventana principal de la aplicación
            let window_config = app
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
                .cloned()
                .expect("falta la configuración de la ventana 'main' en tauri.conf.json");
            WebviewWindowBuilder::from_config(app.handle(), &window_config)?.build()?;

            // 4. Iniciar motor de polling en segundo plano (Rust + Push Events)
            services::poller::spawn_background_poller(app.handle().clone());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
