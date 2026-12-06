use serde::{Deserialize, Serialize};

use crate::domain::{DeviceStatus, ManifestTransport, PlayerAdapter, Settings};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub device: DeviceStatus,
    pub settings: Settings,
    /// Resolved catalog (presets, user adapters, plugin contributions).
    pub players: Vec<PlayerAdapter>,
    pub player_available: bool,
    pub player_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRuntimeInfo {
    pub api_version: u32,
    pub events: Vec<PluginEventInfo>,
}

/// One event a plugin may subscribe to, with a short description for the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginEventInfo {
    pub name: String,
    /// When the app fires the event.
    pub description: String,
    /// A one-line hint for a plugin author about the payload.
    pub hint: String,
}

/// Editable plugin manifest written by the in-app form.
///
/// This mirrors `plugin.json`, but keeps the event list as strings so the UI
/// can offer a picker. A plugin may declare only players, in which case
/// `entry` and `events` are empty.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDraft {
    /// The plugin being edited; `None` adds a new plugin. This is the id the
    /// catalog currently knows, which may differ from `id` when the user
    /// renames the plugin.
    #[serde(default)]
    pub existing_id: Option<String>,
    /// Manifest id written to `plugin.json`.
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub players: Vec<PluginPlayerDraft>,
    /// Manifest `apiVersion` as it was read. The form does not edit it; keeping
    /// it in the draft lets a save write back what the author declared instead
    /// of silently stamping the current protocol version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_version: Option<u32>,
    /// Per-run timeout in milliseconds. Preserved on edit so a hand-written
    /// manifest that the form never showed keeps its custom timeout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPlayerDraft {
    pub id: String,
    pub name: String,
    /// One of `plugin`, `mpv_ipc`, `vlc_http`, `launch`.
    #[serde(default)]
    pub transport: ManifestTransport,
    #[serde(default)]
    pub entry: String,
    #[serde(default)]
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub proxy: bool,
    /// Optional controls. The form does not edit them; keeping the manifest
    /// value in the draft lets a save write back what the author declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Vec<String>>,
}
