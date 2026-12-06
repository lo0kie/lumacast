//! Player adapters: the cast targets the app can hand media to.
//!
//! An adapter is either built into the app (the browser receiver) or
//! contributed by a plugin's manifest. Plugins are lifecycle units — they have
//! a folder, a manifest and an enabled switch — while adapters are what the
//! picker lists. The two are deliberately separate: a plugin may contribute
//! zero or more adapters, and a built-in adapter has no plugin behind it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config;

/// How the app talks to a player once it has been handed the media.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlayerTransport {
    /// Launch the executable with the media URI; playback control stays in
    /// the player window.
    #[default]
    Launch,
    /// mpv JSON IPC over a named pipe (`--input-ipc-server`).
    MpvIpc,
    /// VLC's HTTP interface.
    VlcHttp,
    /// The app's own receiver page, opened in the default browser.
    Browser,
    /// A plugin process speaking the player protocol on stdin/stdout.
    Plugin,
}

impl PlayerTransport {
    /// Whether transport commands (pause, seek, volume, speed) reach the
    /// player instead of only updating the published session state.
    pub fn controllable(self) -> bool {
        matches!(self, Self::MpvIpc | Self::VlcHttp | Self::Plugin)
    }

    /// Whether the adapter has an executable to probe.
    pub fn needs_executable(self) -> bool {
        !matches!(self, Self::Browser)
    }
}

/// Optional controls a player may implement. `load`, `play` and `stop` are
/// always required; everything else is advertised in the manifest so the UI
/// and the player protocol can skip controls a player does not support.
pub const PLAYER_CAPABILITIES: [&str; 6] = ["pause", "seek", "volume", "mute", "speed", "snapshot"];

/// All optional capabilities, used when a manifest does not declare any.
pub fn default_capabilities() -> Vec<String> {
    PLAYER_CAPABILITIES
        .iter()
        .map(|capability| (*capability).to_string())
        .collect()
}

/// Keeps only known capability names, preserving their canonical order.
pub fn normalize_capabilities(values: &[String]) -> Vec<String> {
    PLAYER_CAPABILITIES
        .iter()
        .filter(|capability| {
            values
                .iter()
                .any(|value| value.trim().eq_ignore_ascii_case(capability))
        })
        .map(|capability| (*capability).to_string())
        .collect()
}

/// Whether `capabilities` advertises an optional control.
pub fn supports_capability(capabilities: &[String], capability: &str) -> bool {
    capabilities
        .iter()
        .any(|value| value.eq_ignore_ascii_case(capability))
}

/// Where an adapter comes from: the app itself or a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlayerSource {
    #[default]
    Builtin,
    Plugin,
}

/// A player the app can cast to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAdapter {
    pub id: String,
    pub name: String,
    pub transport: PlayerTransport,
    /// Absolute path or a bare executable name looked up on `PATH`.
    pub executable: String,
    /// Launch arguments; `{uri}` and `{title}` are substituted.
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub proxy: bool,
    pub source: PlayerSource,
    pub enabled: bool,
    pub available: bool,
    /// Optional controls the adapter supports. Missing in older payloads
    /// means "all", which keeps the UI usable during an upgrade.
    #[serde(default = "default_capabilities")]
    pub capabilities: Vec<String>,
}

impl PlayerAdapter {
    pub fn controllable(&self) -> bool {
        self.transport.controllable()
    }
}

/// A player contributed by a plugin (built-in or external).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginPlayer {
    pub plugin_id: String,
    pub player_id: String,
    pub name: String,
    pub transport: PlayerTransport,
    /// Executable for launch/ipc/http transports.
    pub executable: String,
    /// Plugin process entry for `PlayerTransport::Plugin`.
    pub entry: Option<PathBuf>,
    pub args: Vec<String>,
    /// Route the media through the app's local relay instead of handing the
    /// player the original URI.
    pub proxy: bool,
    /// Optional controls declared by the manifest.
    pub capabilities: Vec<String>,
}

impl PluginPlayer {
    pub fn adapter_id(&self) -> String {
        format!(
            "{}{}:{}",
            config::PLUGIN_ADAPTER_PREFIX,
            self.plugin_id,
            self.player_id
        )
    }

    /// The executable the factory should run, preferring the plugin entry.
    pub fn resolved_executable(&self) -> String {
        self.entry
            .as_ref()
            .map(|entry| entry.display().to_string())
            .unwrap_or_else(|| self.executable.clone())
    }

    pub fn adapter(&self) -> PlayerAdapter {
        PlayerAdapter {
            id: self.adapter_id(),
            name: self.name.clone(),
            transport: self.transport,
            executable: self.resolved_executable(),
            args: self.args.clone(),
            proxy: self.proxy,
            source: PlayerSource::Plugin,
            enabled: true,
            available: false,
            capabilities: self.capabilities.clone(),
        }
    }
}

pub use crate::config::BUILTIN_BROWSER_ADAPTER_ID;
#[cfg(not(lumacast_lite))]
pub use crate::config::BUILTIN_MPV_ADAPTER_ID;

/// The adapters that ship with the app.
///
/// They are not plugins: there is no manifest, folder or event hook behind
/// them. Each one can still be switched off from the plugins page, and the
/// catalog keeps it (disabled) so the switch can be turned back on.
// The first push is behind `cfg`, so the `vec![]` rewrite clippy suggests is
// not available here.
#[allow(clippy::vec_init_then_push)]
pub fn builtin_adapters() -> Vec<PlayerAdapter> {
    let mut adapters = Vec::with_capacity(2);
    #[cfg(not(lumacast_lite))]
    adapters.push(PlayerAdapter {
        id: BUILTIN_MPV_ADAPTER_ID.to_string(),
        name: config::BUILTIN_MPV_DISPLAY_NAME.to_string(),
        transport: PlayerTransport::MpvIpc,
        executable: config::DEFAULT_MPV_PATH.to_string(),
        args: Vec::new(),
        proxy: false,
        source: PlayerSource::Builtin,
        enabled: true,
        available: false,
        capabilities: default_capabilities(),
    });
    adapters.push(PlayerAdapter {
        id: BUILTIN_BROWSER_ADAPTER_ID.to_string(),
        name: config::BUILTIN_BROWSER_DISPLAY_NAME.to_string(),
        transport: PlayerTransport::Browser,
        executable: String::new(),
        args: Vec::new(),
        proxy: false,
        source: PlayerSource::Builtin,
        enabled: true,
        available: true,
        capabilities: default_capabilities(),
    });
    adapters
}

/// The adapter playback starts from before the user picks a target.
pub fn default_adapter() -> PlayerAdapter {
    builtin_adapters()
        .into_iter()
        .next()
        .expect("the built-in receiver adapter is always present")
}

/// Whether `id` names one of the adapters shipped with the app.
pub fn is_builtin_adapter(id: &str) -> bool {
    builtin_adapters().iter().any(|adapter| adapter.id == id)
}

/// Caps the plugin contribution list. The caller decides which contributions
/// are enabled and merges them after the built-in adapters.
pub fn catalog_plugins(players: Vec<PluginPlayer>) -> Vec<PluginPlayer> {
    players.into_iter().take(config::MAX_PLAYERS).collect()
}

/// Resolves plugin contributions into adapters.
pub fn resolve_catalog(plugins: &[PluginPlayer]) -> Vec<PlayerAdapter> {
    plugins
        .iter()
        .take(config::MAX_PLAYERS)
        .map(PluginPlayer::adapter)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTRACT: &str = include_str!("../../../src/contracts/player.ts");

    fn adapter<'a>(adapters: &'a [PlayerAdapter], id: &str) -> &'a PlayerAdapter {
        adapters
            .iter()
            .find(|adapter| adapter.id == id)
            .expect("adapter present")
    }

    #[test]
    fn player_transports_match_frontend_contract() {
        for transport in ["launch", "mpv_ipc", "vlc_http", "browser", "plugin"] {
            assert!(
                CONTRACT.contains(transport),
                "player.ts is missing transport: {transport}"
            );
        }
    }

    #[test]
    fn player_capabilities_match_frontend_contract() {
        for capability in PLAYER_CAPABILITIES {
            assert!(
                CONTRACT.contains(capability),
                "player.ts is missing capability: {capability}"
            );
        }
    }

    #[test]
    fn builtin_adapters_resolve_with_defaults() {
        let adapters = builtin_adapters();
        assert_eq!(adapters.len(), if cfg!(lumacast_lite) { 1 } else { 2 });
        #[cfg(not(lumacast_lite))]
        {
            let mpv = adapter(&adapters, BUILTIN_MPV_ADAPTER_ID);
            assert_eq!(mpv.transport, PlayerTransport::MpvIpc);
            assert_eq!(mpv.source, PlayerSource::Builtin);
        }
        let browser = adapter(&adapters, BUILTIN_BROWSER_ADAPTER_ID);
        assert_eq!(browser.transport, PlayerTransport::Browser);
        assert_eq!(browser.source, PlayerSource::Builtin);
        assert!(!browser.transport.needs_executable());
    }

    #[test]
    fn the_default_adapter_is_the_first_shipped_adapter() {
        #[cfg(not(lumacast_lite))]
        assert_eq!(default_adapter().id, BUILTIN_MPV_ADAPTER_ID);
        #[cfg(lumacast_lite)]
        assert_eq!(default_adapter().id, BUILTIN_BROWSER_ADAPTER_ID);
    }

    #[test]
    fn plugin_players_resolve_with_a_namespaced_id() {
        let contribution = PluginPlayer {
            plugin_id: "com.example".to_string(),
            player_id: "engine".to_string(),
            name: "Engine".to_string(),
            transport: PlayerTransport::Plugin,
            executable: String::new(),
            entry: Some(PathBuf::from("C:\\plugins\\engine.exe")),
            args: Vec::new(),
            proxy: false,
            capabilities: default_capabilities(),
        };
        let adapters = resolve_catalog(&[contribution]);
        let plugin = adapter(&adapters, "plugin:com.example:engine");
        assert_eq!(plugin.transport, PlayerTransport::Plugin);
        assert!(plugin.controllable());
        assert_eq!(plugin.source, PlayerSource::Plugin);
        assert_eq!(plugin.executable, "C:\\plugins\\engine.exe");
    }

    #[test]
    fn only_shipped_adapters_are_builtin() {
        assert!(is_builtin_adapter(BUILTIN_BROWSER_ADAPTER_ID));
        #[cfg(not(lumacast_lite))]
        assert!(is_builtin_adapter(BUILTIN_MPV_ADAPTER_ID));
        #[cfg(lumacast_lite)]
        assert!(!is_builtin_adapter("builtin:mpv"));
        assert!(!is_builtin_adapter("lumacast.mpv"));
        assert!(!is_builtin_adapter("plugin:dev.example:mpv"));
    }

    fn contribution(index: usize) -> PluginPlayer {
        PluginPlayer {
            plugin_id: "p".to_string(),
            player_id: format!("player-{index}"),
            name: "P".to_string(),
            transport: PlayerTransport::Launch,
            executable: "player".to_string(),
            entry: None,
            args: Vec::new(),
            proxy: false,
            capabilities: default_capabilities(),
        }
    }

    #[test]
    fn capabilities_are_normalized_and_default_to_all() {
        assert_eq!(default_capabilities().len(), PLAYER_CAPABILITIES.len());
        let normalized = normalize_capabilities(&[
            "seek".to_string(),
            "unknown".to_string(),
            " Volume ".to_string(),
        ]);
        assert_eq!(normalized, vec!["seek", "volume"]);
        assert!(supports_capability(&normalized, "seek"));
        assert!(!supports_capability(&normalized, "speed"));
    }

    #[test]
    fn catalog_cap_applies_to_contributions() {
        let external: Vec<PluginPlayer> = (0..config::MAX_PLAYERS + 4).map(contribution).collect();
        let capped = catalog_plugins(external);
        assert_eq!(capped.len(), config::MAX_PLAYERS);
        assert_eq!(capped[0].player_id, "player-0");
    }

    #[test]
    fn catalog_is_capped() {
        let plugins: Vec<PluginPlayer> = (0..config::MAX_PLAYERS + 4).map(contribution).collect();
        assert_eq!(resolve_catalog(&plugins).len(), config::MAX_PLAYERS);
    }
}
