use std::collections::HashSet;
use std::sync::Arc;

use tokio::sync::RwLock;

use crate::config;
use crate::domain::{builtin_adapters, resolve_catalog, PlayerAdapter, PluginPlayer};

use super::ports::MediaPlayerFactory;

/// Merges the built-in adapters and the plugin contributions, then refreshes
/// availability. A switched-off built-in stays in the catalog (disabled) so the
/// settings page can switch it back on; a disabled plugin simply contributes
/// nothing.
fn resolve(
    factory: &Arc<dyn MediaPlayerFactory>,
    builtin: &[PlayerAdapter],
    disabled: &HashSet<String>,
    plugins: &[PluginPlayer],
) -> Vec<PlayerAdapter> {
    let mut adapters: Vec<PlayerAdapter> = builtin
        .iter()
        .map(|adapter| PlayerAdapter {
            enabled: !disabled.contains(&adapter.id),
            ..adapter.clone()
        })
        .collect();
    adapters.extend(resolve_catalog(plugins));
    adapters.truncate(config::MAX_PLAYERS);

    for adapter in &mut adapters {
        adapter.available = if !adapter.enabled {
            false
        } else if adapter.transport.needs_executable() {
            factory.probe(adapter)
        } else {
            true
        };
    }
    adapters
}

/// The resolved player catalog shared by the runtime and the interface layer.
///
/// The catalog is derived data: built-in adapters come from the app, the rest
/// from the manifests of enabled plugins. Nothing about players is persisted in
/// settings.
pub struct PlayerRegistry {
    factory: Arc<dyn MediaPlayerFactory>,
    builtin: Vec<PlayerAdapter>,
    disabled: RwLock<HashSet<String>>,
    plugins: RwLock<Vec<PluginPlayer>>,
    adapters: RwLock<Vec<PlayerAdapter>>,
}

impl PlayerRegistry {
    pub fn new(factory: Arc<dyn MediaPlayerFactory>) -> Self {
        let builtin = builtin_adapters();
        let disabled = HashSet::new();
        let plugins = Vec::new();
        let adapters = resolve(&factory, &builtin, &disabled, &plugins);
        Self {
            factory,
            builtin,
            disabled: RwLock::new(disabled),
            plugins: RwLock::new(plugins),
            adapters: RwLock::new(adapters),
        }
    }

    /// Re-resolves the catalog and refreshes availability. Called on startup
    /// and whenever the plugin contributions or built-in switches change.
    pub async fn refresh(&self) {
        let disabled = self.disabled.read().await.clone();
        let plugins = self.plugins.read().await.clone();
        *self.adapters.write().await = resolve(&self.factory, &self.builtin, &disabled, &plugins);
    }

    pub async fn adapters(&self) -> Vec<PlayerAdapter> {
        self.adapters.read().await.clone()
    }

    /// Replaces the plugin contributions with the full set. The caller
    /// assembles the complete list.
    pub async fn set_plugins(&self, plugins: Vec<PluginPlayer>) {
        *self.plugins.write().await = plugins;
        self.refresh().await;
    }

    /// Replaces the set of built-in adapter ids the user switched off.
    pub async fn set_builtin_disabled(&self, disabled: HashSet<String>) {
        *self.disabled.write().await = disabled;
        self.refresh().await;
    }
}
