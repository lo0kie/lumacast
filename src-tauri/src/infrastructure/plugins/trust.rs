//! Trust and content fingerprinting: a plugin may only run after the user

//! approves the exact files that were reviewed.

use super::*;

/// SHA-256 over the manifest and every declared entry file, including their
/// relative paths. Only files the manifest points at are covered, so data a
/// plugin writes at runtime (logs, caches) does not revoke its trust.
pub(super) fn plugin_fingerprint(runtime: &PluginRuntime) -> Result<String, String> {
    let mut files = vec![runtime.directory.join(config::PLUGIN_MANIFEST_FILE)];
    if runtime.entry != runtime.directory {
        files.push(runtime.entry.clone());
    }
    files.extend(
        runtime
            .players
            .iter()
            .filter_map(|player| player.entry.clone()),
    );
    let files: Vec<PathBuf> = files.into_iter().unique().sorted().collect();

    let mut hasher = Sha256::new();
    for path in files {
        let relative = path
            .strip_prefix(&runtime.directory)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let bytes =
            fs::read(&path).map_err(|error| format!("无法读取插件文件 {relative}：{error}"))?;
        // Length prefixes keep `("ab", "c")` and `("a", "bc")` distinct.
        hasher.update((relative.len() as u64).to_le_bytes());
        hasher.update(relative.as_bytes());
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub(super) struct Reconciliation {
    pub(super) changed: bool,
    /// Plugins whose files no longer match the trusted fingerprint. They are
    /// removed from both `trusted` and `enabled`.
    pub(super) revoked: Vec<String>,
}

/// Drops trust for plugins whose manifest or entry files changed since the
/// user approved them. A trusted plugin without a stored fingerprint comes
/// from an older state file; its current files become the baseline.
pub(super) fn reconcile_trust(
    plugins: &BTreeMap<String, Plugin>,
    state: &mut PluginState,
) -> Reconciliation {
    let PluginState {
        enabled,
        trusted,
        fingerprints,
        ..
    } = state;
    let mut result = Reconciliation {
        changed: false,
        revoked: Vec::new(),
    };
    for (id, plugin) in plugins {
        if !trusted.contains(id) {
            if fingerprints.remove(id).is_some() {
                result.changed = true;
            }
            continue;
        }
        let Some(runtime) = plugin.runtime.as_ref() else {
            continue;
        };
        let current = match plugin_fingerprint(runtime) {
            Ok(current) => current,
            Err(error) => {
                warn!("unable to fingerprint plugin {id}: {error}");
                continue;
            }
        };
        match fingerprints.get(id) {
            Some(stored) if stored == &current => {}
            Some(_) => {
                trusted.remove(id);
                enabled.remove(id);
                fingerprints.remove(id);
                result.revoked.push(id.clone());
                result.changed = true;
            }
            None => {
                fingerprints.insert(id.clone(), current);
                result.changed = true;
            }
        }
    }
    result
}

impl PluginManager {
    /// Confirms that this plugin's code may run. Separate from `set_enabled`
    /// so the UI can show what is about to execute before the switch moves.
    pub(super) async fn trust(&self, id: &str) -> Result<Vec<PluginInfo>, String> {
        let _state = self.state_lock.lock().await;
        let runtime = {
            let plugins = self.plugins.read().await;
            let plugin = plugins.get(id).ok_or_else(|| missing_plugin(id))?;
            plugin.runtime.clone().ok_or_else(|| {
                plugin
                    .info
                    .validation_error
                    .clone()
                    .unwrap_or_else(|| "插件清单无效，无法信任".to_string())
            })?
        };
        // Trust covers the exact bytes the user reviewed: the manifest and
        // every declared entry script.
        let fingerprint = plugin_fingerprint(&runtime)?;
        self.with_rollback(|state| {
            state.trusted.insert(id.to_string());
            state.fingerprints.insert(id.to_string(), fingerprint);
        })
        .await?;
        info!("plugin {id} trusted");
        Ok(self.list().await)
    }
}

impl PluginManager {
    /// Revokes trust and disables the plugin in one step, so no new event can
    /// start from code the user no longer approves.
    pub(super) async fn untrust(&self, id: &str) -> Result<Vec<PluginInfo>, String> {
        let _state = self.state_lock.lock().await;
        {
            let plugins = self.plugins.read().await;
            if !plugins.contains_key(id) {
                return Err(missing_plugin(id));
            }
        }
        self.with_rollback(|state| {
            state.enabled.remove(id);
            state.trusted.remove(id);
            state.fingerprints.remove(id);
        })
        .await?;
        self.clear_pending(id);
        info!("plugin {id} trust revoked");
        Ok(self.list().await)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::plugins::test_support::*;

    #[tokio::test]
    async fn enabling_requires_trust_and_trust_is_persisted() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);
        manager.save(sample_draft("lookie.trust")).await.unwrap();

        let denied = manager.set_enabled("lookie.trust", true).await;
        assert!(denied.unwrap_err().contains("信任"));

        let infos = manager.trust("lookie.trust").await.unwrap();
        let plugin = infos.iter().find(|info| info.id == "lookie.trust").unwrap();
        assert!(plugin.trusted);
        manager.set_enabled("lookie.trust", true).await.unwrap();

        let state = load_enabled(&root.join("plugins.json"));
        assert!(state.trusted.contains(&"lookie.trust".to_string()));
        assert!(state.fingerprints.contains_key("lookie.trust"));
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn editing_a_trusted_entry_revokes_trust_and_disables_the_plugin() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);
        let draft = PluginDraft {
            existing_id: None,
            id: "lookie.watched".to_string(),
            name: "Watched".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            entry: String::new(),
            args: Vec::new(),
            events: vec!["playback.started".to_string()],
            players: Vec::new(),
            api_version: None,
            timeout_ms: None,
        };
        manager.save(draft).await.unwrap();
        manager.trust("lookie.watched").await.unwrap();
        manager.set_enabled("lookie.watched", true).await.unwrap();

        // The save created a starter entry script; rewriting it is the same
        // path an attacker with file access (or a pasted snippet) would take.
        let entry = manager
            .list_files("lookie.watched")
            .await
            .unwrap()
            .into_iter()
            .find(|file| file != config::PLUGIN_MANIFEST_FILE)
            .expect("starter script");
        manager
            .write_file("lookie.watched", &entry, "# changed\n")
            .await
            .unwrap();

        let info = manager
            .list()
            .await
            .into_iter()
            .find(|info| info.id == "lookie.watched")
            .unwrap();
        assert!(!info.trusted);
        assert!(!info.enabled);

        let state = load_enabled(&root.join("plugins.json"));
        assert!(!state.trusted.contains(&"lookie.watched".to_string()));
        assert!(!state.enabled.contains(&"lookie.watched".to_string()));
        assert!(!state.fingerprints.contains_key("lookie.watched"));
        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn untrusting_disables_and_forgets_the_plugin() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);
        manager.save(sample_draft("lookie.revoke")).await.unwrap();
        manager.trust("lookie.revoke").await.unwrap();
        manager.set_enabled("lookie.revoke", true).await.unwrap();

        let infos = manager.untrust("lookie.revoke").await.unwrap();
        let info = infos
            .iter()
            .find(|info| info.id == "lookie.revoke")
            .unwrap();
        assert!(!info.trusted);
        assert!(!info.enabled);

        let state = load_enabled(&root.join("plugins.json"));
        assert!(!state.trusted.contains(&"lookie.revoke".to_string()));
        assert!(!state.enabled.contains(&"lookie.revoke".to_string()));
        assert!(!state.fingerprints.contains_key("lookie.revoke"));

        // Trust must be granted again before it can run.
        assert!(manager
            .set_enabled("lookie.revoke", true)
            .await
            .unwrap_err()
            .contains("信任"));
        let _ = fs::remove_dir_all(&root);
    }
}
