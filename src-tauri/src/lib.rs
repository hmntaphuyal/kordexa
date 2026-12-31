mod commands;
mod credentials;
mod data_management;
mod database;
mod error;
mod inspector;
mod models;
mod services;
mod state;
mod sync;
mod tacacs;
mod terminal;
#[cfg(test)]
mod tests;
mod updater;
mod validation;

use std::sync::Arc;

use tauri::Manager;

use commands::{
    app_info::app_info,
    clipboard::{clipboard_read_text, clipboard_write_text, ClipboardManager},
    credentials::{delete_session_credential, set_session_credential},
    data_management::{
        data_management_clear_sessions_and_folders, data_management_delete_all_folders,
        data_management_delete_all_sessions, data_management_delete_empty_folders,
        data_management_export_backup, data_management_open_data_folder, data_management_overview,
        data_management_pick_backup_file, data_management_reset_application_data,
        data_management_restore_backup,
    },
    folders::{create_folder, delete_folder, list_folders, update_folder},
    import_xml::import_sessions_xml,
    sessions::{create_session, delete_session, list_sessions, move_session, update_session},
    settings::{get_app_settings, update_app_settings},
    sync::{
        sync_add_peer, sync_apply_import, sync_create_group, sync_delete_group,
        sync_export_package, sync_group_invitation, sync_import_join_request_code,
        sync_invitation_code, sync_join_group, sync_join_group_by_code, sync_list_audit,
        sync_list_groups, sync_list_members, sync_list_peers, sync_list_versions,
        sync_preview_import, sync_publish_version, sync_pull_latest, sync_receiver_info,
        sync_restore_version, sync_rotate_key, sync_set_hosting, sync_set_paused,
        sync_set_shared_scope, sync_transfer_ownership, sync_update_member,
    },
    tacacs::{
        autofill_tacacs_login, create_tacacs, delete_tacacs, execute_tacacs_button,
        get_tacacs_send_string, import_tacacs, list_tacacs, preview_tacacs_import, update_tacacs,
    },
    telnet::{
        telnet_connect, telnet_disconnect, telnet_resize, telnet_send_input, terminal_list,
        terminal_read_output, terminal_search,
    },
    updater::{updater_check, updater_download_and_install, updater_status},
};
use credentials::{CredentialStore, OsCredentialStore};
use database::Database;
use state::AppState;
use terminal::events::TERMINAL_EVENT_NAME;
use terminal::{EventSink, TerminalEvent, TerminalManager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let database = Database::open(&data_dir.join("kordexa.db"))?;
            let credentials: Arc<dyn CredentialStore> = Arc::new(OsCredentialStore::new());
            let app_handle = app.handle().clone();
            let terminal_sink: EventSink = Arc::new(move |event: TerminalEvent| {
                use tauri::Emitter;
                let _ = app_handle.emit(TERMINAL_EVENT_NAME, event);
            });
            let state = AppState::new(database, credentials, TerminalManager::new(), terminal_sink);
            let sync_receiver =
                sync::start_sync_receiver(state.service.database(), state.service.credentials());
            if let Ok(mut receiver) = state.sync_receiver.lock() {
                *receiver = sync_receiver;
            }
            app.manage(state);
            app.manage(ClipboardManager::new());

            // Webview cache and local storage are version-scoped on Linux and Windows so a
            // newly installed package never serves a stale cached frontend bundle. Application
            // data (SQLite, backups and keyring credentials) remains in the stable app data dir.
            let main_window = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == "main")
                .cloned()
                .ok_or("main window configuration is missing")?;
            let mut window_builder =
                tauri::WebviewWindowBuilder::from_config(app.handle(), &main_window)?;
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            {
                let webview_data_dir = app
                    .path()
                    .app_local_data_dir()?
                    .join("webview")
                    .join(env!("CARGO_PKG_VERSION"));
                window_builder = window_builder.data_directory(webview_data_dir);
            }
            window_builder.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            inspector::detect_input_type_cmd,
            clipboard_read_text,
            clipboard_write_text,
            import_sessions_xml,
            list_sessions,
            create_session,
            update_session,
            delete_session,
            move_session,
            list_folders,
            create_folder,
            update_folder,
            delete_folder,
            get_app_settings,
            update_app_settings,
            set_session_credential,
            delete_session_credential,
            data_management_overview,
            data_management_open_data_folder,
            data_management_export_backup,
            data_management_pick_backup_file,
            data_management_restore_backup,
            data_management_delete_all_sessions,
            data_management_delete_empty_folders,
            data_management_delete_all_folders,
            data_management_clear_sessions_and_folders,
            data_management_reset_application_data,
            telnet_connect,
            telnet_send_input,
            telnet_resize,
            telnet_disconnect,
            terminal_list,
            terminal_read_output,
            terminal_search,
            updater_status,
            updater_check,
            updater_download_and_install,
            list_tacacs,
            create_tacacs,
            update_tacacs,
            delete_tacacs,
            get_tacacs_send_string,
            preview_tacacs_import,
            import_tacacs,
            execute_tacacs_button,
            autofill_tacacs_login,
            sync_list_groups,
            sync_create_group,
            sync_join_group,
            sync_join_group_by_code,
            sync_import_join_request_code,
            sync_invitation_code,
            sync_receiver_info,
            sync_list_members,
            sync_update_member,
            sync_transfer_ownership,
            sync_set_paused,
            sync_set_hosting,
            sync_group_invitation,
            sync_rotate_key,
            sync_delete_group,
            sync_publish_version,
            sync_list_versions,
            sync_restore_version,
            sync_export_package,
            sync_preview_import,
            sync_apply_import,
            sync_list_audit,
            sync_list_peers,
            sync_add_peer,
            sync_pull_latest,
            sync_set_shared_scope,
        ])
        .build(tauri::generate_context!());

    match result {
        Ok(app) => app.run(|app_handle, event| match event {
            tauri::RunEvent::ExitRequested { .. } => {
                let state = app_handle.state::<AppState>();
                state.terminal.shutdown_all();
            }
            tauri::RunEvent::Exit => {
                app_handle.state::<ClipboardManager>().shutdown();
            }
            _ => {}
        }),
        Err(error) => {
            eprintln!("Kordexa failed to start: {error}");
            std::process::exit(1);
        }
    }
}
