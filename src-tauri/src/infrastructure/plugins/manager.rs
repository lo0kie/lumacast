//! Catalog CRUD: construction, listing, enable/disable, delete and drafts.

use super::*;

impl PluginManager {
    pub fn new(app: &AppHandle, launcher: Arc<dyn ExternalLauncher>) -> Result<Self, String> {
        let config_dir = app
            .path()
            .app_config_dir()
            .map_err(|error| format!("无法定位应用配置目录：{error}"))?;
        let directory = config_dir.join(config::PLUGIN_DIR_NAME);
        fs::create_dir_all(&directory).map_err(|error| format!("无法创建插件目录：{error}"))?;

        let state_path = config_dir.join(config::PLUGIN_STATE_FILE);
        let loaded = try_load_enabled(&state_path);
        let mut state = PluginState::from_stored(loaded.clone().unwrap_or_default());
        // Migration: anything already enabled was explicitly turned on before
        // trust existed, so do not ask the user to confirm it again.
        state.trusted.extend(state.enabled.iter().cloned());
        let plugins = scan_plugins(&directory, &state);
        // Trust is bound to the exact manifest and entry files. Any difference
        // revokes it and switches the plugin off; a legacy trusted entry with
        // no fingerprint gets its current contents recorded as the baseline.
        // Only write the state file when the original read succeeded: a failed
        // read must never turn a temporary IO error into an empty catalog.
        let reconciled = reconcile_trust(&plugins, &mut state);
        if reconciled.changed && loaded.is_some() {
            let persisted: PluginState = loaded
                .as_ref()
                .map(|stored| PluginState::from_stored(stored.clone()))
                .unwrap_or_default();
            if persisted.trusted != state.trusted
                || persisted.enabled != state.enabled
                || persisted.fingerprints != state.fingerprints
                || persisted.builtin_players_disabled != state.builtin_players_disabled
            {
                if let Err(error) = save_enabled(&state_path, &state) {
                    warn!("unable to persist plugin trust state: {error}");
                }
            }
        }
        for id in &reconciled.revoked {
            warn!("plugin {id} files changed since trust was granted; disabled");
        }
        info!("plugin catalog initialized: {} plugin(s)", plugins.len());
        debug!("plugin directory: {}", directory.display());

        Ok(Self {
            directory,
            state_path,
            launcher,
            plugins: RwLock::new(plugins),
            state: RwLock::new(state),
            permits: Arc::new(Semaphore::new(config::PLUGIN_MAX_EVENT_TASKS)),
            queues: StdMutex::new(HashMap::new()),
            run_locks: StdMutex::new(HashMap::new()),
            state_lock: tokio::sync::Mutex::new(()),
        })
    }
}

impl PluginManager {
    pub(super) async fn list(&self) -> Vec<PluginInfo> {
        let plugins = self.plugins.read().await;
        let state = self.state.read().await;
        let mut infos: Vec<PluginInfo> = plugins
            .values()
            .map(|plugin| {
                let mut info = plugin.info.clone();
                info.enabled = plugin.runtime.is_some() && state.is_enabled(&info.id);
                info.trusted = state.is_trusted(&info.id);
                info
            })
            .collect();
        infos.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.id.cmp(&right.id))
        });
        infos
    }
}

impl PluginManager {
    /// Player adapters contributed by enabled plugins. Disabled or broken
    /// plugins contribute nothing.
    pub(super) async fn players(&self) -> Vec<PluginPlayer> {
        let plugins = self.plugins.read().await;
        let state = self.state.read().await;
        plugins
            .iter()
            .filter(|(id, plugin)| state.is_enabled(id) && plugin.runtime.is_some())
            .filter_map(|(_, plugin)| plugin.runtime.as_ref())
            .flat_map(|runtime| runtime.players.iter().cloned())
            .collect()
    }
}

impl PluginManager {
    pub(super) async fn reload(&self) -> Vec<PluginInfo> {
        let _state = self.state_lock.lock().await;
        self.reload_inner().await
    }
}

impl PluginManager {
    /// Rescans the plugin directory. Callers that already hold `state_lock`
    /// use this directly; `reload` is the public wrapper that takes it.
    pub(super) async fn reload_inner(&self) -> Vec<PluginInfo> {
        let mut state = self.snapshot().await;
        let mut plugins = scan_plugins(&self.directory, &state);
        let reconciled = reconcile_trust(&plugins, &mut state);
        if reconciled.changed {
            self.install_state(state).await;
            for id in &reconciled.revoked {
                self.clear_pending(id);
                warn!("plugin {id} files changed since trust was granted; disabled");
            }
            if let Err(error) = self.save_state().await {
                warn!("unable to persist plugin trust state: {error}");
            }
        }
        let count = plugins.len();
        {
            let mut current = self.plugins.write().await;
            // A rescan rebuilds runtime state, but "last run" is session
            // information the user may still be looking at. Carry it over.
            for (id, plugin) in plugins.iter_mut() {
                if let Some(previous) = current.get(id) {
                    plugin.info.last_run_error = previous.info.last_run_error.clone();
                    plugin.info.last_run = previous.info.last_run.clone();
                }
            }
            *current = plugins;
        }
        info!("plugin catalog reloaded: {count} plugin(s)");
        self.list().await
    }
}

impl PluginManager {
    pub(super) async fn set_enabled(
        &self,
        id: &str,
        enabled: bool,
    ) -> Result<Vec<PluginInfo>, String> {
        let _state = self.state_lock.lock().await;

        {
            let plugins = self.plugins.read().await;
            let plugin = plugins.get(id).ok_or_else(|| missing_plugin(id))?;
            if plugin.runtime.is_none() {
                return Err(plugin
                    .info
                    .validation_error
                    .clone()
                    .unwrap_or_else(|| "插件清单无效，无法启用".to_string()));
            }
        }

        if enabled && !self.snapshot().await.is_trusted(id) {
            return Err("首次启用前需要确认信任此插件".to_string());
        }

        let already_enabled = self.snapshot().await.is_enabled(id);
        if already_enabled == enabled {
            return Ok(self.list().await);
        }

        self.with_rollback(|state| {
            if enabled {
                state.enabled.insert(id.to_string());
            } else {
                state.enabled.remove(id);
            }
        })
        .await?;

        if !enabled {
            // Queued events belong to the enabled state the user just left.
            // Drop them; a running process finishes on its own.
            self.clear_pending(id);
        }
        debug!(
            "plugin {id} {}",
            if enabled { "enabled" } else { "disabled" }
        );
        Ok(self.list().await)
    }
}

impl PluginManager {
    /// Deletes an external plugin's folder and forgets its enabled state.
    pub(super) async fn delete(&self, id: &str) -> Result<Vec<PluginInfo>, String> {
        let _state = self.state_lock.lock().await;
        let directory = {
            let plugins = self.plugins.read().await;
            let plugin = plugins.get(id).ok_or_else(|| missing_plugin(id))?;
            plugin.directory.clone()
        };

        // Only remove a folder that really sits inside the plugin directory;
        // never follow a manifest out of it.
        let root = fs::canonicalize(&self.directory)
            .map_err(|error| format!("无法解析插件目录：{error}"))?;
        let target =
            fs::canonicalize(&directory).map_err(|error| format!("无法解析插件目录：{error}"))?;
        if !target.starts_with(&root) || target == root {
            return Err("插件目录不在插件根目录内".to_string());
        }
        fs::remove_dir_all(&target).map_err(|error| format!("无法删除插件目录：{error}"))?;

        self.clear_pending(id);
        // Deleting the folder is already irreversible, so this one path
        // persists without rolling back: the folder is gone either way.
        let changed = {
            let mut state = self.state.write().await;
            let was_enabled = state.enabled.remove(id);
            let was_trusted = state.trusted.remove(id);
            let had_fingerprint = state.fingerprints.remove(id).is_some();
            was_enabled || was_trusted || had_fingerprint
        };
        if changed {
            self.save_state().await?;
        }

        info!("plugin {id} deleted");
        Ok(self.reload_inner().await)
    }
}

impl PluginManager {
    /// Reads an editable plugin's manifest back into the form shape.
    pub(super) async fn read_draft(&self, id: &str) -> Result<Option<PluginDraft>, String> {
        let directory = {
            let plugins = self.plugins.read().await;
            let Some(plugin) = plugins.get(id) else {
                return Ok(None);
            };
            plugin.directory.clone()
        };
        let path = directory.join(config::PLUGIN_MANIFEST_FILE);
        let text =
            fs::read_to_string(&path).map_err(|error| format!("无法读取插件清单：{error}"))?;
        let manifest: Manifest = serde_json::from_str(&text)
            .map_err(|error| format!("plugin.json 解析失败：{error}"))?;
        Ok(Some(manifest.into_draft(id)))
    }
}

impl PluginManager {
    /// Builds an id from the plugin name that no existing plugin uses.
    pub(super) async fn generate_plugin_id(&self, name: &str) -> String {
        let base = slug(name, "plugin");
        let plugins = self.plugins.read().await;
        if !plugins.contains_key(&base) && !self.directory.join(&base).exists() {
            return base;
        }
        for _ in 0..16 {
            let candidate = format!("{base}-{}", short_suffix());
            if !plugins.contains_key(&candidate) && !self.directory.join(&candidate).exists() {
                return candidate;
            }
        }
        format!("{base}-{}", short_suffix())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::plugins::test_support::*;

    #[tokio::test]
    async fn saves_reads_and_deletes_an_external_plugin() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);

        let infos = manager.save(sample_draft("lookie.vlc")).await.unwrap();
        let saved = infos.iter().find(|info| info.id == "lookie.vlc").unwrap();
        assert_eq!(saved.players, vec!["VLC"]);
        assert!(root.join("lookie.vlc").join("plugin.json").is_file());

        let draft = manager.read_draft("lookie.vlc").await.unwrap().unwrap();
        assert_eq!(draft.id, "lookie.vlc");
        assert_eq!(draft.existing_id.as_deref(), Some("lookie.vlc"));
        assert_eq!(draft.players[0].transport, ManifestTransport::VlcHttp);
        assert_eq!(draft.players[0].executable, "vlc.exe");

        // Editing keeps the folder and applies the change.
        let mut edited = sample_draft("lookie.vlc");
        edited.existing_id = Some("lookie.vlc".to_string());
        edited.name = "VLC (LAN)".to_string();
        manager.save(edited).await.unwrap();
        let draft = manager.read_draft("lookie.vlc").await.unwrap().unwrap();
        assert_eq!(draft.name, "VLC (LAN)");

        manager.delete("lookie.vlc").await.unwrap();
        assert!(!root.join("lookie.vlc").exists());
        assert!(manager
            .list()
            .await
            .iter()
            .all(|info| info.id != "lookie.vlc"));
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn installed_capabilities_are_normalized_and_default_to_all() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        let folder = root.join("lookie.caps");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
                folder.join("plugin.json"),
                r#"{
                    "id": "lookie.caps",
                    "name": "Caps",
                    "version": "1.0.0",
                    "players": [
                        {
                            "id": "one",
                            "name": "One",
                            "transport": "vlc_http",
                            "executable": "vlc.exe",
                            "capabilities": ["seek", "unknown", " Volume "]
                        },
                        { "id": "two", "name": "Two", "transport": "vlc_http", "executable": "vlc.exe" }
                    ]
                }"#,
            )
            .unwrap();

        let manager = test_manager(&root);
        manager.reload().await;
        manager.trust("lookie.caps").await.unwrap();
        manager.set_enabled("lookie.caps", true).await.unwrap();
        let players = manager.players().await;
        let one = players
            .iter()
            .find(|player| player.player_id == "one")
            .unwrap();
        assert_eq!(one.capabilities, vec!["seek", "volume"]);
        let two = players
            .iter()
            .find(|player| player.player_id == "two")
            .unwrap();
        assert_eq!(
            two.capabilities.len(),
            crate::domain::PLAYER_CAPABILITIES.len()
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_new_draft_gets_ids_from_its_name() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);

        let draft = PluginDraft {
            existing_id: None,
            id: String::new(),
            name: "Living Room TV".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            entry: String::new(),
            args: Vec::new(),
            events: vec!["playback.started".to_string()],
            players: Vec::new(),
            api_version: None,
            timeout_ms: None,
        };
        let infos = manager.save(draft.clone()).await.unwrap();
        let first = infos
            .iter()
            .find(|plugin| plugin.name == "Living Room TV")
            .unwrap();
        assert_eq!(first.id, "living-room-tv");
        // A blank entry gets a starter script under the generated name.
        let entry = format!("main.{}", script_extension());
        assert!(root.join("living-room-tv").join(&entry).exists());

        // The same name again gets a distinct id instead of overwriting.
        let again = manager.save(draft).await.unwrap();
        let ids: Vec<_> = again
            .iter()
            .filter(|plugin| plugin.name == "Living Room TV")
            .map(|plugin| plugin.id.clone())
            .collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn saving_rejects_duplicate_ids() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);

        manager.save(sample_draft("lookie.vlc")).await.unwrap();
        assert!(manager.save(sample_draft("lookie.vlc")).await.is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
