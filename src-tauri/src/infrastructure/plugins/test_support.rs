//! Helpers shared by the `#[cfg(test)]` modules of the plugin submodules.

use super::*;

pub(crate) struct NullLauncher;

impl ExternalLauncher for NullLauncher {
    fn open(&self, _target: &str) -> Result<(), String> {
        Ok(())
    }
}

pub(crate) fn test_manager(directory: &Path) -> PluginManager {
    PluginManager {
        directory: directory.to_path_buf(),
        state_path: directory.join("plugins.json"),
        launcher: Arc::new(NullLauncher),
        plugins: RwLock::new(BTreeMap::new()),
        state: RwLock::new(PluginState::default()),
        permits: Arc::new(Semaphore::new(1)),
        queues: StdMutex::new(HashMap::new()),
        run_locks: StdMutex::new(HashMap::new()),
        state_lock: tokio::sync::Mutex::new(()),
    }
}

pub(crate) fn sample_draft(id: &str) -> PluginDraft {
    PluginDraft {
        existing_id: None,
        id: id.to_string(),
        name: "VLC".to_string(),
        version: "1.0.0".to_string(),
        description: String::new(),
        entry: String::new(),
        args: Vec::new(),
        events: Vec::new(),
        players: vec![PluginPlayerDraft {
            id: "vlc".to_string(),
            name: "VLC".to_string(),
            transport: ManifestTransport::VlcHttp,
            entry: String::new(),
            executable: "vlc.exe".to_string(),
            args: Vec::new(),
            proxy: false,
            capabilities: None,
        }],
        api_version: None,
        timeout_ms: None,
    }
}
