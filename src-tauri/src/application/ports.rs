use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;

use crate::domain::{
    DomainEvent, PlayerAdapter, PluginInfo, PluginPlayer, Settings, TransportState,
};
use crate::error::PlayerError;

use super::dto::{AppStatus, PluginDraft};

#[derive(Debug, Clone)]
pub struct PlayerSnapshot {
    pub state: TransportState,
    pub uri: Option<String>,
    pub title: Option<String>,
    pub duration_secs: Option<f64>,
    pub position_secs: f64,
    pub speed: f64,
    pub volume: u8,
    pub muted: bool,
}

impl Default for PlayerSnapshot {
    fn default() -> Self {
        Self {
            state: TransportState::NoMedia,
            uri: None,
            title: None,
            duration_secs: None,
            position_secs: 0.0,
            speed: 1.0,
            volume: crate::config::DEFAULT_VOLUME,
            muted: false,
        }
    }
}

#[async_trait]
pub trait MediaPlayer: Send + Sync {
    async fn load(
        &self,
        uri: &str,
        title: Option<&str>,
        start_secs: f64,
    ) -> Result<(), PlayerError>;
    async fn play(&self) -> Result<(), PlayerError>;
    async fn pause(&self) -> Result<(), PlayerError>;
    async fn stop(&self) -> Result<(), PlayerError>;
    async fn seek(&self, position_secs: f64) -> Result<(), PlayerError>;
    async fn set_volume(&self, volume: u8) -> Result<(), PlayerError>;
    async fn set_mute(&self, muted: bool) -> Result<(), PlayerError>;
    async fn set_speed(&self, speed: f64) -> Result<(), PlayerError>;
    /// `None` means the player could not be queried this cycle; callers keep
    /// the last known session state instead of treating it as stopped.
    async fn snapshot(&self) -> Option<PlayerSnapshot>;
    async fn available(&self) -> bool;
}

#[async_trait]
pub trait MediaPlayerFactory: Send + Sync {
    fn create(&self, player: &PlayerAdapter) -> Arc<dyn MediaPlayer>;
    /// Whether the adapter can start right now (executable present).
    fn probe(&self, player: &PlayerAdapter) -> bool;
}

/// Builds a local HTTP URL that streams the incoming media through the app.
///
/// Playback asks for a relay URL only when the selected player has proxying
/// enabled. Returning `None` means the original URI should be used (for
/// example for HLS manifests, whose segment URLs would bypass the relay).
pub trait MediaRelay: Send + Sync {
    fn url_for(&self, uri: &str) -> Option<String>;
    /// Whether `uri` is a URL produced by this relay. Playback uses it to keep
    /// the original session source instead of adopting the player's view of
    /// the proxied URL.
    fn is_relay_url(&self, _uri: &str) -> bool {
        false
    }
}

/// External plugin lifecycle: discovery, enable state, manifest CRUD, and the
/// player contributions of the enabled plugins.
#[async_trait]
pub trait PluginCatalog: Send + Sync {
    async fn list(&self) -> Vec<PluginInfo>;
    async fn reload(&self) -> Vec<PluginInfo>;
    async fn set_enabled(&self, id: &str, enabled: bool) -> Result<Vec<PluginInfo>, String>;
    /// Records that the user confirmed this plugin's code may run. Enabling an
    /// untrusted plugin is rejected, so the UI asks first and calls this.
    async fn trust(&self, id: &str) -> Result<Vec<PluginInfo>, String>;
    /// Forgets the trust decision and disables the plugin. Used when the user
    /// wants to revoke the permission without deleting the plugin.
    async fn untrust(&self, id: &str) -> Result<Vec<PluginInfo>, String>;
    /// Copies a plugin folder or `.zip` into the plugin directory. The plugin
    /// is imported untrusted and stays disabled.
    async fn import(&self, source: &str) -> Result<Vec<PluginInfo>, String>;
    /// Runs an enabled plugin once with a synthetic payload and returns the
    /// captured result. `event` names the subscribed event used for the test.
    async fn test(&self, id: &str) -> Result<PluginInfo, String>;
    /// Writes the manifest described by `draft` into the plugin directory and
    /// rescans. An empty `existing_id` adds a plugin; otherwise the plugin is
    /// updated in place (its folder is kept even when the id changes).
    async fn save(&self, draft: PluginDraft) -> Result<Vec<PluginInfo>, String>;
    /// Removes a plugin's folder and its enabled state.
    async fn delete(&self, id: &str) -> Result<Vec<PluginInfo>, String>;
    /// The manifest behind a plugin, used to prefill the form.
    async fn read_draft(&self, id: &str) -> Result<Option<PluginDraft>, String>;
    /// Player adapters contributed by the currently enabled plugins.
    async fn players(&self) -> Vec<PluginPlayer>;
}

/// Text files inside a plugin folder, used by the in-app editor.
#[async_trait]
pub trait PluginFiles: Send + Sync {
    /// Text files inside a plugin's folder, relative paths sorted.
    async fn list_files(&self, id: &str) -> Result<Vec<String>, String>;
    /// Reads one text file inside a plugin's folder.
    async fn read_file(&self, id: &str, path: &str) -> Result<String, String>;
    /// Writes one text file inside a plugin's folder, then rescans so a new
    /// entry script is picked up immediately.
    async fn write_file(
        &self,
        id: &str,
        path: &str,
        content: &str,
    ) -> Result<Vec<PluginInfo>, String>;
    fn directory(&self) -> PathBuf;
    fn open_directory(&self) -> Result<String, String>;
}

/// Switches for the player adapters that ship with the app.
#[async_trait]
pub trait PlayerSettings: Send + Sync {
    /// Adapter ids the user has switched off.
    async fn disabled(&self) -> HashSet<String>;
    async fn set_player_enabled(&self, adapter_id: &str, enabled: bool) -> Result<(), String>;
}

/// Platform launcher for URLs and files.
pub trait ExternalLauncher: Send + Sync {
    fn open(&self, target: &str) -> Result<(), String>;
}

pub trait EventSink: Send + Sync {
    fn emit(&self, event: &DomainEvent);
    fn emit_status(&self, status: &AppStatus);
}

#[derive(Debug, Error)]
pub enum SettingsStoreError {
    #[error("settings file io error: {0}")]
    Io(String),
    #[error("settings file is not valid: {0}")]
    Parse(String),
}

/// Persistence boundary for device settings (name, port, players, autostart).
/// UI preferences such as theme and language do not live here.
pub trait SettingsStore: Send + Sync {
    fn load(&self) -> Result<Option<Settings>, SettingsStoreError>;
    fn save(&self, settings: &Settings) -> Result<(), SettingsStoreError>;
}

/// Platform autostart registration. Implemented by the desktop adapter.
pub trait Autostart: Send + Sync {
    fn set_enabled(&self, enabled: bool) -> Result<(), String>;
}

/// OS-level global shortcut used to toggle the main window.
///
/// The application layer only decides *which* combination should be active;
/// parsing, registration and platform quirks stay in the adapter.
pub trait GlobalShortcut: Send + Sync {
    /// Replaces the current binding. On failure the previous binding is kept.
    fn bind(&self, shortcut: &str) -> Result<(), String>;
    /// Releases the binding temporarily, e.g. while the user records a new one.
    fn suspend(&self) -> Result<(), String>;
    /// Restores the last successfully bound combination.
    fn resume(&self) -> Result<(), String>;
}

/// The DLNA renderer host. Keeps the application use case independent from the
/// concrete HTTP/SSDP service.
#[async_trait]
pub trait DeviceHost: Send + Sync {
    async fn is_running(&self) -> bool;
    async fn start(&self) -> Result<(), String>;
    async fn restart(&self) -> Result<(), String>;
}
