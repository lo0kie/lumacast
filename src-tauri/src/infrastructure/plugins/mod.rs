//! External plugin catalog: discovery, trust, event dispatch and persistence.
//!
//! The public entry point is [`PluginManager`]; the implementation is split by
//! responsibility across the submodules below. Each submodule adds an
//! `impl PluginManager` block or its own free helpers, and re-imports them here
//! so the rest of the module sees one flat set of names.

pub mod sink;

pub use sink::PluginEventSink;

mod dispatch;
mod files;
mod import;
mod manager;
mod scripts;
mod state;
mod trust;
mod validate;

#[cfg(test)]
pub(crate) mod test_support;

// The submodules import each other's free helpers through `use super::*`, so
// these globs look unused here even though every child module depends on them.
#[allow(unused_imports)]
use dispatch::*;
#[allow(unused_imports)]
use files::*;
#[allow(unused_imports)]
use import::*;
#[allow(unused_imports)]
use manager::*;
#[allow(unused_imports)]
use scripts::*;
#[allow(unused_imports)]
use state::*;
#[allow(unused_imports)]
use trust::*;
#[allow(unused_imports)]
use validate::*;

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use itertools::Itertools;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager as _};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use tokio::io::AsyncWriteExt;
use tokio::sync::{RwLock, Semaphore};
use tracing::{debug, info, warn};

use crate::application::dto::{PluginDraft, PluginPlayerDraft};
use crate::application::ports::{ExternalLauncher, PlayerSettings, PluginCatalog, PluginFiles};
use crate::config;
use crate::domain::{
    ManifestTransport, MediaSession, PlayerTransport, PluginEventKind, PluginInfo, PluginPlayer,
    PluginRunInfo,
};
use crate::error::PlayerError;
use crate::infrastructure::player::PluginPlayerProcess;

/// Plugin manifest read from `<plugins>/<folder>/plugin.json`.
///
/// `entry` is required for event subscriptions. A plugin that only declares
/// players may omit it; each player then carries its own executable or entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    id: String,
    name: String,
    version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(default = "default_api_version")]
    api_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    entry: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    args: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    events: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    players: Vec<ManifestPlayer>,
    #[serde(
        default = "default_timeout_ms",
        skip_serializing_if = "is_default_timeout"
    )]
    timeout_ms: u64,
}

fn is_default_timeout(value: &u64) -> bool {
    *value == config::PLUGIN_DEFAULT_TIMEOUT_MS
}

impl Manifest {
    /// Builds a manifest from the form. The id is trimmed; everything else is
    /// passed through so `validate_manifest` reports problems in one place.
    ///
    /// Fields the form does not expose fall back to the manifest on disk (when
    /// editing) and only then to the defaults. A hand-written plugin therefore
    /// keeps its `timeoutMs` and `apiVersion` after being edited in the UI.
    fn from_draft(draft: &PluginDraft, previous: Option<&Manifest>) -> Result<Self, String> {
        let players = draft
            .players
            .iter()
            .map(|player| {
                let previous_player = previous.and_then(|manifest| {
                    manifest
                        .players
                        .iter()
                        .find(|candidate| candidate.id.trim() == player.id.trim())
                });
                ManifestPlayer::from_draft(player, previous_player)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            id: draft.id.trim().to_string(),
            name: draft.name.trim().to_string(),
            version: draft.version.trim().to_string(),
            description: draft.description.trim().to_string(),
            api_version: draft
                .api_version
                .or_else(|| previous.map(|manifest| manifest.api_version))
                .unwrap_or(config::PLUGIN_API_VERSION),
            entry: draft.entry.trim().to_string(),
            args: trim_all(&draft.args),
            events: trim_all(&draft.events),
            players,
            timeout_ms: draft
                .timeout_ms
                .or_else(|| previous.map(|manifest| manifest.timeout_ms))
                .unwrap_or(config::PLUGIN_DEFAULT_TIMEOUT_MS),
        })
    }

    /// The inverse of `from_draft`, used to prefill the edit form.
    fn into_draft(self, existing_id: &str) -> PluginDraft {
        PluginDraft {
            existing_id: Some(existing_id.to_string()),
            id: self.id,
            name: self.name,
            version: self.version,
            description: self.description,
            entry: self.entry,
            args: self.args,
            events: self.events,
            players: self
                .players
                .into_iter()
                .map(ManifestPlayer::into_draft)
                .collect(),
            api_version: Some(self.api_version),
            timeout_ms: Some(self.timeout_ms),
        }
    }
}

impl ManifestPlayer {
    fn from_draft(
        player: &PluginPlayerDraft,
        previous: Option<&ManifestPlayer>,
    ) -> Result<Self, String> {
        let transport = player.transport;
        Ok(Self {
            id: player.id.trim().to_string(),
            name: player.name.trim().to_string(),
            transport,
            entry: player.entry.trim().to_string(),
            executable: player.executable.trim().to_string(),
            args: trim_all(&player.args),
            proxy: player.proxy,
            // The form never edits capabilities. Keep hand-written ones when
            // the player id still matches the previous manifest.
            capabilities: player
                .capabilities
                .clone()
                .or_else(|| previous.and_then(|player| player.capabilities.clone())),
        })
    }

    fn into_draft(self) -> PluginPlayerDraft {
        PluginPlayerDraft {
            id: self.id,
            name: self.name,
            transport: self.transport,
            entry: self.entry,
            executable: self.executable,
            args: self.args,
            proxy: self.proxy,
            capabilities: self.capabilities,
        }
    }
}

fn trim_all(values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

/// A player adapter contributed by a plugin.
///
/// `transport` selects how the app talks to it:
/// - `plugin` (default): `entry` is a long-lived process speaking the player
///   protocol over stdin/stdout (see `infrastructure::player::plugin`).
/// - `mpv_ipc` / `vlc_http` / `launch`: `executable` names a player the user
///   already has, driven by the app's built-in adapter for that protocol.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestPlayer {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "is_plugin_transport")]
    transport: ManifestTransport,
    /// Plugin-protocol script, relative to the plugin directory.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    entry: String,
    /// Executable for the built-in transports; a bare name is looked up on
    /// `PATH`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    executable: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    args: Vec<String>,
    /// Route the media through the app's relay (`GET /player/stream/{token}`)
    /// instead of handing the plugin the original URI.
    #[serde(default, skip_serializing_if = "is_false")]
    proxy: bool,
    /// Optional controls this player implements. Missing means all of
    /// `PLAYER_CAPABILITIES`; an explicit empty array declares load/play/stop
    /// only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    capabilities: Option<Vec<String>>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_plugin_transport(transport: &ManifestTransport) -> bool {
    *transport == ManifestTransport::Plugin
}

fn default_api_version() -> u32 {
    config::PLUGIN_API_VERSION
}

fn default_timeout_ms() -> u64 {
    config::PLUGIN_DEFAULT_TIMEOUT_MS
}

#[derive(Debug, Clone)]
struct PluginRuntime {
    directory: PathBuf,
    entry: PathBuf,
    args: Vec<String>,
    events: HashSet<PluginEventKind>,
    players: Vec<PluginPlayer>,
    timeout: Duration,
}

struct Plugin {
    info: PluginInfo,
    /// Folder the manifest lives in. Kept so the form can rewrite it and a
    /// renamed plugin can keep its files.
    directory: PathBuf,
    runtime: Option<PluginRuntime>,
}

/// One queued run: which plugin to start, what to write to its stdin and the
/// event name to record. Named rather than a bare tuple so a caller cannot
/// swap the payload and the event name.
struct PendingEvent {
    runtime: PluginRuntime,
    payload: String,
    event: String,
}

/// Per-plugin FIFO of events waiting for a process, plus whether a worker is
/// currently draining it. One worker per plugin keeps runs serialized; the
/// global semaphore still caps how many plugins run at once.
#[derive(Default)]
struct PendingEvents {
    queue: VecDeque<PendingEvent>,
    running: bool,
}

/// Appends one event unless the per-plugin queue is at its limit. Returns
/// whether the event was accepted.
fn push_pending(
    entry: &mut PendingEvents,
    runtime: PluginRuntime,
    payload: String,
    event: String,
) -> bool {
    if entry.queue.len() >= config::PLUGIN_MAX_PENDING {
        return false;
    }
    entry.queue.push_back(PendingEvent {
        runtime,
        payload,
        event,
    });
    true
}

/// The error every catalog lookup returns for an unknown id.
fn missing_plugin(id: &str) -> String {
    format!("插件不存在：{id}")
}

/// Turns a player handshake into the same run record event plugins use. Any
/// well-formed response counts as success; `ok:false` is shown in stdout so
/// the user can see the player is reachable but, for example, implements no
/// snapshot yet.
fn player_outcome(
    name: &str,
    result: Result<serde_json::Value, PlayerError>,
    duration: Duration,
) -> RunOutcome {
    match result {
        Ok(response) => RunOutcome {
            ok: true,
            duration,
            exit_code: None,
            timed_out: false,
            error: None,
            stdout: format!("{name}: {response}"),
            stderr: String::new(),
        },
        Err(error) => RunOutcome {
            ok: false,
            duration,
            exit_code: None,
            timed_out: matches!(error, PlayerError::IpcTimeout),
            error: Some(error.to_string()),
            stdout: String::new(),
            stderr: String::new(),
        },
    }
}

/// One plugin execution, before it is stored on `PluginInfo`.
struct RunOutcome {
    ok: bool,
    duration: Duration,
    exit_code: Option<i32>,
    timed_out: bool,
    error: Option<String>,
    stdout: String,
    stderr: String,
}

/// Discovers external plugins and runs the enabled ones as short-lived
/// processes, one process per subscribed event. Events are queued per plugin
/// and executed serially by one worker, so a slow plugin cannot overtake its
/// own events and cannot exhaust the global task slots by itself.
pub struct PluginManager {
    directory: PathBuf,
    state_path: PathBuf,
    /// Opens the plugin folder through the same platform launcher as the rest
    /// of the app (the opener plugin in the desktop build).
    launcher: Arc<dyn ExternalLauncher>,
    plugins: RwLock<BTreeMap<String, Plugin>>,
    /// Everything the state file records, behind one lock. Enabling, trusting
    /// and the built-in opt-outs are read and written together, so one guard
    /// replaces the five that used to be taken side by side.
    state: RwLock<PluginState>,
    permits: Arc<Semaphore>,
    queues: StdMutex<HashMap<String, PendingEvents>>,
    /// One async lock per plugin, held while a process runs. The queue worker
    /// and a manual test run share it, so a test cannot overlap an event.
    run_locks: StdMutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Serializes "mutate in-memory state + persist snapshot" so two
    /// concurrent toggles cannot each read a stale snapshot and overwrite
    /// the other's change.
    state_lock: tokio::sync::Mutex<()>,
}

#[async_trait]
impl PluginCatalog for PluginManager {
    async fn list(&self) -> Vec<PluginInfo> {
        PluginManager::list(self).await
    }

    async fn reload(&self) -> Vec<PluginInfo> {
        PluginManager::reload(self).await
    }

    async fn set_enabled(&self, id: &str, enabled: bool) -> Result<Vec<PluginInfo>, String> {
        PluginManager::set_enabled(self, id, enabled).await
    }

    async fn trust(&self, id: &str) -> Result<Vec<PluginInfo>, String> {
        PluginManager::trust(self, id).await
    }

    async fn untrust(&self, id: &str) -> Result<Vec<PluginInfo>, String> {
        PluginManager::untrust(self, id).await
    }

    async fn import(&self, source: &str) -> Result<Vec<PluginInfo>, String> {
        PluginManager::import(self, source).await
    }

    async fn test(&self, id: &str) -> Result<PluginInfo, String> {
        PluginManager::test(self, id).await
    }

    async fn save(&self, draft: PluginDraft) -> Result<Vec<PluginInfo>, String> {
        PluginManager::save(self, draft).await
    }

    async fn delete(&self, id: &str) -> Result<Vec<PluginInfo>, String> {
        PluginManager::delete(self, id).await
    }

    async fn read_draft(&self, id: &str) -> Result<Option<PluginDraft>, String> {
        PluginManager::read_draft(self, id).await
    }

    async fn players(&self) -> Vec<PluginPlayer> {
        PluginManager::players(self).await
    }
}

#[async_trait]
impl PluginFiles for PluginManager {
    async fn list_files(&self, id: &str) -> Result<Vec<String>, String> {
        PluginManager::list_files(self, id).await
    }

    async fn read_file(&self, id: &str, path: &str) -> Result<String, String> {
        PluginManager::read_file(self, id, path).await
    }

    async fn write_file(
        &self,
        id: &str,
        path: &str,
        content: &str,
    ) -> Result<Vec<PluginInfo>, String> {
        PluginManager::write_file(self, id, path, content).await
    }

    fn directory(&self) -> PathBuf {
        self.directory.clone()
    }

    fn open_directory(&self) -> Result<String, String> {
        PluginManager::open_directory(self)
    }
}

#[async_trait]
impl PlayerSettings for PluginManager {
    async fn disabled(&self) -> HashSet<String> {
        self.snapshot().await.builtin_players_disabled
    }

    async fn set_player_enabled(&self, adapter_id: &str, enabled: bool) -> Result<(), String> {
        if !crate::domain::is_builtin_adapter(adapter_id) {
            return Err(format!("不是内置播放器：{adapter_id}"));
        }
        let _state = self.state_lock.lock().await;
        self.with_rollback(|state| {
            if enabled {
                state.builtin_players_disabled.remove(adapter_id);
            } else {
                state
                    .builtin_players_disabled
                    .insert(adapter_id.to_string());
            }
        })
        .await?;
        debug!(
            "builtin player {adapter_id} {}",
            if enabled { "enabled" } else { "disabled" }
        );
        Ok(())
    }
}
