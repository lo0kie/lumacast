//! Persistence of the plugin catalog state file.

use super::*;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct EnabledState {
    #[serde(default)]
    pub(super) enabled: Vec<String>,
    /// Built-in player adapters are enabled unless listed here. Only the
    /// opt-outs are stored, so a new built-in adapter ships enabled without a
    /// migration.
    #[serde(default)]
    pub(super) builtin_players_disabled: Vec<String>,
    /// Plugins whose code the user explicitly allowed to run. Missing in
    /// older state files; plugins that were already enabled are migrated to
    /// trusted on load.
    #[serde(default)]
    pub(super) trusted: Vec<String>,
    /// SHA-256 of the manifest and declared entry files at the moment trust
    /// was granted. A plugin whose files no longer match is untrusted and
    /// disabled the next time it is scanned.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) fingerprints: BTreeMap<String, String>,
}

/// Everything the state file records, as one value. Callers pass a single
/// named snapshot around instead of five parallel collections, so a caller
/// cannot pair `enabled` with the wrong `trusted` set, and a failed write can
/// be rolled back as a unit.
#[derive(Debug, Clone, Default)]
pub(super) struct PluginState {
    pub(super) enabled: HashSet<String>,
    pub(super) trusted: HashSet<String>,
    pub(super) fingerprints: BTreeMap<String, String>,
    pub(super) builtin_players_disabled: HashSet<String>,
}

impl PluginState {
    /// Rebuilds the in-memory shape from the on-disk one.
    pub(super) fn from_stored(stored: EnabledState) -> Self {
        Self {
            enabled: stored.enabled.into_iter().collect(),
            trusted: stored.trusted.into_iter().collect(),
            fingerprints: stored.fingerprints,
            builtin_players_disabled: stored.builtin_players_disabled.into_iter().collect(),
        }
    }

    pub(super) fn is_enabled(&self, id: &str) -> bool {
        self.enabled.contains(id)
    }

    pub(super) fn is_trusted(&self, id: &str) -> bool {
        self.trusted.contains(id)
    }
}

/// Returns `None` when the file exists but could not be read or parsed; the
/// caller must not persist defaults in that case.
pub(super) fn try_load_enabled(path: &Path) -> Option<EnabledState> {
    let warn_state = |reason: &dyn std::fmt::Display| {
        tracing::warn!("unable to load plugin state ({reason}); keeping the existing file");
    };
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<EnabledState>(&text) {
            Ok(state) => Some(state),
            Err(error) => {
                warn_state(&error);
                None
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(EnabledState::default()),
        Err(error) => {
            warn_state(&error);
            None
        }
    }
}

#[cfg(test)]
pub(super) fn load_enabled(path: &Path) -> EnabledState {
    try_load_enabled(path).unwrap_or_default()
}

pub(super) fn save_enabled(path: &Path, state: &PluginState) -> Result<(), String> {
    let sorted = |values: &HashSet<String>| values.iter().cloned().sorted().collect::<Vec<_>>();
    let json = serde_json::to_string_pretty(&EnabledState {
        enabled: sorted(&state.enabled),
        builtin_players_disabled: sorted(&state.builtin_players_disabled),
        trusted: sorted(&state.trusted),
        fingerprints: state.fingerprints.clone(),
    })
    .map_err(|error| format!("无法序列化插件状态：{error}"))?;
    crate::infrastructure::storage::write_atomic(path, json.as_bytes())
        .map_err(|error| format!("无法保存插件状态：{error}"))
}

impl PluginManager {
    /// A copy of the persisted state, taken under one read lock.
    pub(super) async fn snapshot(&self) -> PluginState {
        self.state.read().await.clone()
    }

    pub(super) async fn install_state(&self, state: PluginState) {
        *self.state.write().await = state;
    }

    pub(super) async fn save_state(&self) -> Result<(), String> {
        let state = self.snapshot().await;
        save_enabled(&self.state_path, &state)
    }

    /// Installs `next` and persists it, putting `previous` back when the write
    /// fails. Every "mutate then persist" path funnels through here so the
    /// rollback rule lives in one place.
    pub(super) async fn commit_state(
        &self,
        previous: PluginState,
        next: PluginState,
    ) -> Result<(), String> {
        self.install_state(next).await;
        if let Err(error) = self.save_state().await {
            self.install_state(previous).await;
            return Err(error);
        }
        Ok(())
    }

    /// Applies `mutate` to a copy of the state and persists the result,
    /// rolling back to the previous state if the write fails.
    pub(super) async fn with_rollback<T>(
        &self,
        mutate: impl FnOnce(&mut PluginState) -> T,
    ) -> Result<T, String> {
        let previous = self.snapshot().await;
        let mut next = previous.clone();
        let value = mutate(&mut next);
        self.commit_state(previous, next).await?;
        Ok(value)
    }
}

impl PluginManager {
    /// Writes `plugin.json` for the plugin described by `draft` and rescans.
    ///
    /// The folder is derived from the id on first save. When editing, the
    /// existing folder is reused, so renaming a plugin keeps its files and an
    /// id change does not leave an orphan folder behind.
    pub(super) async fn save(&self, draft: PluginDraft) -> Result<Vec<PluginInfo>, String> {
        let _state = self.state_lock.lock().await;
        let mut draft = draft;

        let existing = match draft.existing_id.as_deref().map(str::trim) {
            Some(id) if !id.is_empty() => {
                let plugins = self.plugins.read().await;
                let plugin = plugins.get(id).ok_or_else(|| missing_plugin(id))?;
                Some((plugin.directory.clone(), id.to_string()))
            }
            _ => None,
        };

        // The form never asks for an id: new plugins get a readable slug from
        // the name plus a short random suffix, and editing keeps the id the
        // catalog already knows.
        let id = match &existing {
            Some((_, id)) => id.clone(),
            None => {
                if draft.id.trim().is_empty() {
                    self.generate_plugin_id(&draft.name).await
                } else {
                    // An explicit id is honoured (hand-written drafts, the
                    // mock), but a new draft must not overwrite another
                    // plugin's folder.
                    let requested = draft.id.trim().to_string();
                    let plugins = self.plugins.read().await;
                    if plugins.contains_key(&requested) || self.directory.join(&requested).exists()
                    {
                        return Err(format!("插件 id 已存在：{requested}"));
                    }
                    requested
                }
            }
        };
        if !valid_id(&id) {
            return Err("插件 id 只能包含字母、数字、点、下划线和短横线".to_string());
        }
        draft.id = id;

        // Player ids are derived from the player name; an existing row keeps
        // the id it was loaded with.
        let mut seen = HashSet::new();
        for player in &mut draft.players {
            let base = if player.id.trim().is_empty() {
                slug(&player.name, "player")
            } else {
                player.id.trim().to_string()
            };
            if !valid_id(&base) {
                return Err(format!("播放器 id 不合法：{base}"));
            }
            let mut candidate = base.clone();
            let mut suffix = 2;
            while !seen.insert(candidate.clone()) {
                candidate = format!("{base}-{suffix}");
                suffix += 1;
            }
            player.id = candidate;
        }

        let directory = match &existing {
            Some((directory, _)) => directory.clone(),
            None => self.directory.join(&draft.id),
        };
        fs::create_dir_all(&directory).map_err(|error| format!("无法创建插件目录：{error}"))?;

        // The entry script is not typed into the form either: it defaults to
        // a platform-appropriate file that the in-app editor then opens.
        let mut starters: Vec<(String, String)> = Vec::new();
        if !draft.events.is_empty() && draft.entry.trim().is_empty() {
            let name = format!("main.{}", script_extension());
            draft.entry = name.clone();
            starters.push((name, event_script_template().to_string()));
        }
        for player in &mut draft.players {
            if player.transport == ManifestTransport::Plugin && player.entry.trim().is_empty() {
                let name = format!("{}.{}", player.id, script_extension());
                player.entry = name.clone();
                starters.push((name, player_script_template(&player.name)));
            }
        }
        for (name, content) in starters {
            let path = directory.join(&name);
            if !path.exists() {
                crate::infrastructure::storage::write_atomic(&path, content.as_bytes())
                    .map_err(|error| format!("无法创建入口脚本：{error}"))?;
            }
        }

        // The form does not edit every manifest field. Read the old file so a
        // save keeps values such as `timeoutMs` that were written by hand.
        let previous_manifest = existing.as_ref().and_then(|(directory, _)| {
            fs::read_to_string(directory.join(config::PLUGIN_MANIFEST_FILE))
                .ok()
                .and_then(|text| serde_json::from_str::<Manifest>(&text).ok())
        });
        let manifest = Manifest::from_draft(&draft, previous_manifest.as_ref())?;

        let json = serde_json::to_string_pretty(&manifest)
            .map_err(|error| format!("无法序列化插件清单：{error}"))?;
        crate::infrastructure::storage::write_atomic(
            &directory.join(config::PLUGIN_MANIFEST_FILE),
            json.as_bytes(),
        )
        .map_err(|error| format!("无法保存插件清单：{error}"))?;

        // A rename must not keep the old id enabled, or the plugin would come
        // back enabled under a name the user never turned on.
        let mut changed = false;
        let previous = self.snapshot().await;
        let mut next = previous.clone();
        if let Some((_, previous_id)) = &existing {
            if previous_id != manifest.id.trim() {
                if next.enabled.remove(previous_id) {
                    changed = true;
                }
                // Trust is bound to an id and its contents; a plugin saved
                // under a new id starts untrusted, like a new plugin.
                if next.trusted.remove(previous_id) {
                    changed = true;
                }
                if next.fingerprints.remove(previous_id).is_some() {
                    changed = true;
                }
            }
        }
        if changed {
            self.commit_state(previous, next).await?;
        }

        info!("plugin {} saved", manifest.id);
        Ok(self.reload_inner().await)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::plugins::test_support::*;

    #[test]
    fn a_draft_round_trips_through_the_manifest() {
        let draft = PluginDraft {
            existing_id: Some("dev.example".to_string()),
            id: "dev.example".to_string(),
            name: "Example".to_string(),
            version: "1.2.0".to_string(),
            description: "desc".to_string(),
            entry: String::new(),
            args: Vec::new(),
            events: Vec::new(),
            players: vec![PluginPlayerDraft {
                id: "vlc".to_string(),
                name: "VLC".to_string(),
                transport: ManifestTransport::VlcHttp,
                entry: String::new(),
                executable: "C:\\Program Files\\VideoLAN\\vlc.exe".to_string(),
                args: Vec::new(),
                proxy: true,
                capabilities: None,
            }],
            api_version: Some(1),
            timeout_ms: Some(2500),
        };
        let manifest = Manifest::from_draft(&draft, None).unwrap();
        let back = manifest.into_draft("dev.example");
        assert_eq!(back.id, draft.id);
        assert!(back.events.is_empty());
        assert_eq!(back.players.len(), 1);
        assert_eq!(back.players[0].transport, ManifestTransport::VlcHttp);
        assert!(back.players[0].proxy);
        assert_eq!(back.api_version, Some(1));
        assert_eq!(back.timeout_ms, Some(2500));
    }

    #[test]
    fn a_draft_keeps_manifest_fields_the_form_never_edited() {
        let previous: Manifest = serde_json::from_str(
            r#"{
                    "id": "lookie.handwritten",
                    "name": "Hand written",
                    "version": "1.0.0",
                    "apiVersion": 1,
                    "entry": "main.ps1",
                    "events": ["playback.started"],
                    "timeoutMs": 12000
                }"#,
        )
        .unwrap();
        let draft = PluginDraft {
            existing_id: Some("lookie.handwritten".to_string()),
            id: "lookie.handwritten".to_string(),
            name: "Renamed".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            entry: "main.ps1".to_string(),
            args: Vec::new(),
            events: vec!["playback.started".to_string()],
            players: Vec::new(),
            api_version: None,
            timeout_ms: None,
        };

        let manifest = Manifest::from_draft(&draft, Some(&previous)).unwrap();
        assert_eq!(manifest.timeout_ms, 12000);
        assert_eq!(manifest.api_version, 1);
        assert_eq!(manifest.name, "Renamed");

        // An explicit value in the draft still wins (future form fields).
        let explicit = PluginDraft {
            timeout_ms: Some(2500),
            ..draft
        };
        let manifest = Manifest::from_draft(&explicit, Some(&previous)).unwrap();
        assert_eq!(manifest.timeout_ms, 2500);
    }

    #[test]
    fn a_draft_rejects_an_unknown_transport() {
        // The transport is typed, so an invalid value is rejected at the
        // deserialization boundary instead of reaching the domain layer.
        let error = serde_json::from_str::<PluginPlayerDraft>(
            r#"{"id":"p","name":"P","transport":"carrier-pigeon"}"#,
        )
        .unwrap_err();
        assert!(error.to_string().contains("未知的传输方式：carrier-pigeon"));
    }

    #[tokio::test]
    async fn editing_keeps_manifest_fields_the_form_does_not_edit() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        let folder = root.join("lookie.handwritten");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("plugin.json"),
            r#"{
                    "id": "lookie.handwritten",
                    "name": "Hand written",
                    "version": "1.0.0",
                    "apiVersion": 1,
                    "players": [
                        {
                            "id": "vlc",
                            "name": "VLC",
                            "transport": "vlc_http",
                            "executable": "vlc.exe",
                            "capabilities": ["pause", "volume"]
                        }
                    ],
                    "timeoutMs": 12000
                }"#,
        )
        .unwrap();

        let manager = test_manager(&root);
        manager.reload().await;
        let mut draft = manager
            .read_draft("lookie.handwritten")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(draft.timeout_ms, Some(12000));

        draft.name = "Renamed".to_string();
        manager.save(draft).await.unwrap();

        let text = fs::read_to_string(folder.join("plugin.json")).unwrap();
        let saved: Manifest = serde_json::from_str(&text).unwrap();
        assert_eq!(saved.name, "Renamed");
        assert_eq!(saved.timeout_ms, 12000);
        assert_eq!(saved.api_version, config::PLUGIN_API_VERSION);
        assert_eq!(
            saved.players[0].capabilities.as_deref(),
            Some(["pause".to_string(), "volume".to_string()].as_slice())
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn enabled_state_round_trips() {
        let state = EnabledState {
            enabled: vec!["a".to_string(), "b".to_string()],
            builtin_players_disabled: vec![
                crate::domain::player::BUILTIN_BROWSER_ADAPTER_ID.to_string()
            ],
            trusted: vec!["a".to_string()],
            fingerprints: [("a".to_string(), "00".to_string())].into(),
        };
        let text = serde_json::to_string(&state).unwrap();
        let decoded: EnabledState = serde_json::from_str(&text).unwrap();
        assert_eq!(decoded.enabled.len(), 2);
        assert_eq!(
            decoded.builtin_players_disabled,
            vec![crate::domain::player::BUILTIN_BROWSER_ADAPTER_ID.to_string()]
        );
        assert_eq!(decoded.trusted, vec!["a"]);
        assert_eq!(
            decoded.fingerprints.get("a").map(String::as_str),
            Some("00")
        );
    }

    #[test]
    fn a_missing_builtin_players_key_keeps_them_enabled() {
        // A missing key keeps the built-in receiver enabled.
        let decoded: EnabledState = serde_json::from_str(r#"{ "enabled": ["a"] }"#).unwrap();
        assert!(decoded.builtin_players_disabled.is_empty());
    }
}
