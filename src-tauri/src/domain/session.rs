use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TransportState {
    Stopped,
    Playing,
    Paused,
    Transitioning,
    #[default]
    NoMedia,
}

impl TransportState {
    pub fn dlna_name(self) -> &'static str {
        match self {
            Self::Stopped => "STOPPED",
            Self::Playing => "PLAYING",
            Self::Paused => "PAUSED_PLAYBACK",
            Self::Transitioning => "TRANSITIONING",
            Self::NoMedia => "NO_MEDIA_PRESENT",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSession {
    pub uri: Option<String>,
    pub title: Option<String>,
    pub metadata: Option<String>,
    pub duration_secs: Option<f64>,
    pub position_secs: f64,
    pub state: TransportState,
    pub speed: f64,
    pub updated_at: String,
    /// Adapter id that owns playback; `None` while a cast waits for the user
    /// to pick one.
    pub target: Option<String>,
}

impl Default for MediaSession {
    fn default() -> Self {
        Self {
            uri: None,
            title: None,
            metadata: None,
            duration_secs: None,
            position_secs: 0.0,
            state: TransportState::NoMedia,
            speed: 1.0,
            updated_at: now_iso(),
            target: None,
        }
    }
}

impl MediaSession {
    pub fn touch(&mut self) {
        self.updated_at = now_iso();
    }

    /// A cast that has arrived but has not been assigned a playback target.
    pub fn is_pending(&self) -> bool {
        self.uri.is_some() && self.target.is_none()
    }
}

pub fn now_iso() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}
