//! Native Rust terminal core.
//!
//! The core owns connection lifecycle, protocol parsing/negotiation, input
//! encoding and ordering, bounded output retention, state/event delivery and
//! shutdown. React/xterm.js remains the rendering layer behind the existing
//! thin Tauri command facade so the renderer can be replaced later without
//! rewriting protocol implementations.

pub mod buffer;
pub mod error;
pub mod events;
pub mod input;
pub mod manager;
pub mod output;
pub mod protocol;
pub mod session;
pub mod state;

pub use events::{EventSink, TerminalEvent};
pub use manager::TerminalManager;
pub use output::{TerminalOutputSnapshot, TerminalSearchResult};
pub use session::{
    ConnectRequest, ConnectTarget, ResolvedTerminalConfig, TerminalConfig, TerminalCredentials,
    TerminalSessionSnapshot,
};
