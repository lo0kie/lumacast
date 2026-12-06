use serde::Serialize;

use super::MediaSession;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DomainEvent {
    Session {
        session: MediaSession,
    },
    Volume {
        volume: u8,
        muted: bool,
    },
    Device {
        running: bool,
        address: Option<String>,
    },
}
