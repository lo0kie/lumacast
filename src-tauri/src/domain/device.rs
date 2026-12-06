use serde::{Deserialize, Serialize};

use super::MediaSession;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatus {
    pub running: bool,
    pub friendly_name: String,
    pub udn: String,
    pub address: Option<String>,
    pub port: u16,
    pub interfaces: Vec<String>,
    pub session: MediaSession,
    pub volume: u8,
    pub muted: bool,
}
