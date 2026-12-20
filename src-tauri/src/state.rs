use std::sync::Arc;

use crate::credentials::CredentialStore;
use crate::database::Database;
use crate::services::KordexaService;
use crate::telnet::{EventSink, TelnetManager};

/// Managed Tauri state holding the SQLite database, credential store and
/// active Telnet connection manager.
pub struct AppState {
    pub service: KordexaService,
    pub telnet: TelnetManager,
    pub telnet_sink: EventSink,
}

impl AppState {
    pub fn new(
        db: Database,
        credentials: Arc<dyn CredentialStore>,
        telnet: TelnetManager,
        telnet_sink: EventSink,
    ) -> Self {
        Self {
            service: KordexaService::new(db, credentials),
            telnet,
            telnet_sink,
        }
    }
}
