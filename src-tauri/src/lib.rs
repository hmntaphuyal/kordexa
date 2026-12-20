mod commands;
mod credentials;
mod database;
mod error;
mod models;
mod securecrt;
mod services;
mod state;
mod sync;
mod tacacs;
mod telnet;
#[cfg(test)]
mod tests;
mod validation;

use std::sync::Arc;

use tauri::Manager;

use commands::{
    app_info::app_info,
    credentials::{delete_session_credential, set_session_credential},
    folders::{create_folder, delete_folder, list_folders, update_folder},
    import::{commit_securecrt_import, preview_securecrt_import},
    sessions::{create_session, delete_session, list_sessions, move_session, update_session},
    settings::{get_app_settings, update_app_settings},
    sync::{
        sync_add_peer, sync_apply_import, sync_create_group, sync_delete_group,
        sync_export_package, sync_join_group, sync_list_audit, sync_list_groups, sync_list_members,
        sync_list_peers, sync_list_versions, sync_preview_import, sync_publish_version,
        sync_restore_version, sync_rotate_key, sync_set_hosting, sync_set_paused,
        sync_transfer_ownership, sync_update_member,
    },
    tacacs::{
        autofill_tacacs_login, create_tacacs, delete_tacacs, execute_tacacs_button, list_tacacs,
        update_tacacs,
    },
    telnet::{telnet_connect, telnet_disconnect, telnet_resize, telnet_send_input},
};
use credentials::{CredentialStore, OsCredentialStore};
use database::Database;
use state::AppState;
use telnet::{EventSink, TelnetEvent, TelnetManager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let database = Database::open(&data_dir.join("kordexa.db"))?;
            let credentials: Arc<dyn CredentialStore> = Arc::new(OsCredentialStore::new());
            let app_handle = app.handle().clone();
            let telnet_sink: EventSink = Arc::new(move |event: TelnetEvent| {
                use tauri::Emitter;
                let _ = app_handle.emit("telnet:event", event);
            });
            app.manage(AppState::new(
                database,
                credentials,
                TelnetManager::new(),
                telnet_sink,
            ));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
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
            telnet_connect,
            telnet_send_input,
            telnet_resize,
            telnet_disconnect,
            preview_securecrt_import,
            commit_securecrt_import,
            list_tacacs,
            create_tacacs,
            update_tacacs,
            delete_tacacs,
            execute_tacacs_button,
            autofill_tacacs_login,
            sync_list_groups,
            sync_create_group,
            sync_join_group,
            sync_list_members,
            sync_update_member,
            sync_transfer_ownership,
            sync_set_paused,
            sync_set_hosting,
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
        ])
        .build(tauri::generate_context!());

    match result {
        Ok(app) => app.run(|app_handle, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                let state = app_handle.state::<AppState>();
                state.telnet.shutdown_all();
            }
        }),
        Err(error) => {
            eprintln!("Kordexa failed to start: {error}");
            std::process::exit(1);
        }
    }
}
