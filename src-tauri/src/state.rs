use std::sync::{Arc, Mutex};

use crate::credentials::CredentialStore;
use crate::database::Database;
use crate::services::KordexaService;
use crate::sync::SyncReceiverInfo;
use crate::terminal::{EventSink, TerminalManager};
use crate::updater::UpdaterManager;

/// Managed Tauri state holding the SQLite database, credential store and
/// native terminal manager.
pub struct AppState {
    pub service: KordexaService,
    pub terminal: TerminalManager,
    pub terminal_sink: EventSink,
    pub updater: UpdaterManager,
    pub sync_receiver: Mutex<SyncReceiverInfo>,
}

impl AppState {
    pub fn new(
        db: Database,
        credentials: Arc<dyn CredentialStore>,
        terminal: TerminalManager,
        terminal_sink: EventSink,
    ) -> Self {
        Self {
            service: KordexaService::new(db, credentials),
            terminal,
            terminal_sink,
            updater: UpdaterManager::new(),
            sync_receiver: Mutex::new(SyncReceiverInfo {
                listening: false,
                port: None,
                addresses: Vec::new(),
                endpoints: Vec::new(),
                message: "Join request receiver has not started.".to_string(),
            }),
        }
    }
}
