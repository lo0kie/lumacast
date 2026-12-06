//! Manifest and player validation: turns a plugin folder into a runtime

//! description, or into a broken plugin entry with the reason.

use super::*;

pub(super) fn scan_plugins(directory: &Path, state: &PluginState) -> BTreeMap<String, Plugin> {
    let mut plugins = BTreeMap::new();
    let Ok(entries) = fs::read_dir(directory) else {
        return plugins;
    };

    let directories: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .sorted()
        .collect();

    for path in directories {
        if plugins.len() >= config::PLUGIN_MAX_COUNT {
            warn!(
                "plugin limit ({}) reached, ignoring remaining directories",
                config::PLUGIN_MAX_COUNT
            );
            break;
        }

        let Some(plugin) = load_plugin(&path, state) else {
            continue;
        };

        if plugins.contains_key(&plugin.info.id) {
            warn!("duplicate plugin id: {}", plugin.info.id);
            continue;
        }
        plugins.insert(plugin.info.id.clone(), plugin);
    }

    plugins
}

pub(super) fn load_plugin(directory: &Path, state: &PluginState) -> Option<Plugin> {
    let folder = directory.file_name()?.to_string_lossy().to_string();
    let manifest_path = directory.join(config::PLUGIN_MANIFEST_FILE);
    if !manifest_path.is_file() {
        return None;
    }

    let text = match fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(error) => {
            return Some(broken_plugin(
                directory,
                &folder,
                None,
                format!("无法读取清单：{error}"),
            ))
        }
    };
    let manifest: Manifest = match serde_json::from_str(&text) {
        Ok(manifest) => manifest,
        Err(error) => {
            return Some(broken_plugin(
                directory,
                &folder,
                None,
                format!("plugin.json 解析失败：{error}"),
            ))
        }
    };

    match validate_manifest(directory, &manifest) {
        Ok(runtime) => {
            let is_enabled = state.is_enabled(&manifest.id);
            let is_trusted = state.is_trusted(&manifest.id);
            Some(Plugin {
                info: PluginInfo {
                    id: manifest.id,
                    name: manifest.name,
                    version: manifest.version,
                    description: manifest.description,
                    api_version: manifest.api_version,
                    players: runtime
                        .players
                        .iter()
                        .map(|player| player.name.clone())
                        .collect(),
                    events: manifest.events,
                    enabled: is_enabled,
                    validation_error: None,
                    last_run_error: None,
                    trusted: is_trusted,
                    last_run: None,
                },
                directory: directory.to_path_buf(),
                runtime: Some(runtime),
            })
        }
        Err(error) => Some(broken_plugin(directory, &folder, Some(&manifest), error)),
    }
}

pub(super) fn validate_manifest(
    directory: &Path,
    manifest: &Manifest,
) -> Result<PluginRuntime, String> {
    if !valid_id(&manifest.id) {
        return Err("id 只能包含字母、数字、点、下划线和短横线".to_string());
    }
    if manifest.name.trim().is_empty() {
        return Err("name 不能为空".to_string());
    }
    if manifest.version.trim().is_empty() {
        return Err("version 不能为空".to_string());
    }
    if manifest.api_version != config::PLUGIN_API_VERSION {
        return Err(format!(
            "不支持的 apiVersion {}（当前为 {}）",
            manifest.api_version,
            config::PLUGIN_API_VERSION
        ));
    }
    if manifest.args.len() > config::PLUGIN_MAX_ARGS {
        return Err(format!("args 最多 {} 项", config::PLUGIN_MAX_ARGS));
    }

    let mut events = HashSet::new();
    for event in &manifest.events {
        match PluginEventKind::from_name(event) {
            Some(kind) => {
                events.insert(kind);
            }
            None => return Err(format!("未知事件：{event}")),
        }
    }

    if events.is_empty() && manifest.players.is_empty() {
        return Err("必须订阅事件或声明播放器".to_string());
    }
    // A plugin does one job: it either reacts to events or provides players.
    // Keeping the two apart means one failure mode cannot take out the other,
    // and the type a plugin was created as stays its type.
    if !events.is_empty() && !manifest.players.is_empty() {
        return Err("一个插件只能订阅事件或声明播放器，不能同时".to_string());
    }
    if !events.is_empty() && manifest.entry.trim().is_empty() {
        return Err("订阅事件时 entry 不能为空".to_string());
    }

    let canonical_dir =
        fs::canonicalize(directory).map_err(|error| format!("无法解析插件目录：{error}"))?;

    // The event entry is only resolved when the plugin subscribes to events;
    // a players-only plugin has no event process to start.
    let canonical_entry = if manifest.entry.trim().is_empty() {
        canonical_dir.clone()
    } else {
        let entry = Path::new(manifest.entry.trim());
        if entry.is_absolute() {
            return Err("entry 必须是插件目录内的相对路径".to_string());
        }
        let entry = fs::canonicalize(canonical_dir.join(entry))
            .map_err(|error| format!("找不到 entry：{error}"))?;
        if !entry.starts_with(&canonical_dir) || !entry.is_file() {
            return Err("entry 必须指向插件目录内的文件".to_string());
        }
        entry
    };

    let players = validate_players(&canonical_dir, manifest)?;

    let timeout = manifest
        .timeout_ms
        .clamp(config::PLUGIN_MIN_TIMEOUT_MS, config::PLUGIN_MAX_TIMEOUT_MS);

    Ok(PluginRuntime {
        directory: canonical_dir,
        entry: canonical_entry,
        args: manifest.args.clone(),
        events,
        players,
        timeout: Duration::from_millis(timeout),
    })
}

/// Collects text files under `root`, at most two levels deep.
pub(super) fn collect_files(
    root: &Path,
    directory: &Path,
    out: &mut Vec<String>,
    depth: usize,
) -> Result<(), String> {
    let entries = fs::read_dir(directory).map_err(|error| format!("无法读取插件目录：{error}"))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("无法读取插件目录：{error}"))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("无法读取插件目录：{error}"))?;
        if file_type.is_dir() {
            if depth < 1 {
                collect_files(root, &path, out, depth + 1)?;
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        // Only offer files that are valid UTF-8 text; binaries have no place
        // in the editor.
        if fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0) > 512 * 1024 {
            continue;
        }
        if fs::read(&path)
            .map(|bytes| std::str::from_utf8(&bytes).is_err())
            .unwrap_or(true)
        {
            continue;
        }
        if let Ok(relative) = path.strip_prefix(root) {
            out.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// Validates player contributions. A malformed declaration is skipped with a
/// warning so one bad player does not disable the plugin's events.
pub(super) fn validate_players(
    canonical_dir: &Path,
    manifest: &Manifest,
) -> Result<Vec<PluginPlayer>, String> {
    if manifest.players.len() > config::MAX_PLAYERS {
        return Err(format!("players 最多 {} 项", config::MAX_PLAYERS));
    }

    let mut players = Vec::new();
    let mut seen = HashSet::new();
    for player in &manifest.players {
        if !valid_id(&player.id) {
            warn!("plugin {} player id is invalid: {}", manifest.id, player.id);
            continue;
        }
        if !seen.insert(player.id.clone()) {
            warn!("plugin {} duplicate player id: {}", manifest.id, player.id);
            continue;
        }
        if player.name.trim().is_empty() {
            warn!("plugin {} player {} has no name", manifest.id, player.id);
            continue;
        }
        if player.args.len() > config::PLUGIN_MAX_ARGS {
            warn!(
                "plugin {} player {} has too many args",
                manifest.id, player.id
            );
            continue;
        }

        let transport: PlayerTransport = player.transport.into();
        let (executable, entry) = match transport {
            PlayerTransport::Plugin => {
                // The plugin process lives inside the plugin directory.
                let relative = Path::new(player.entry.trim());
                if player.entry.trim().is_empty() || relative.is_absolute() {
                    warn!(
                        "plugin {} player {} needs a relative entry",
                        manifest.id, player.id
                    );
                    continue;
                }
                let Ok(entry) = fs::canonicalize(canonical_dir.join(relative)) else {
                    warn!(
                        "plugin {} player {} entry is missing",
                        manifest.id, player.id
                    );
                    continue;
                };
                if !entry.starts_with(canonical_dir) || !entry.is_file() {
                    warn!(
                        "plugin {} player {} entry escapes the plugin directory",
                        manifest.id, player.id
                    );
                    continue;
                }
                (String::new(), Some(entry))
            }
            // Built-in adapters drive an installed player, so the executable
            // is an absolute path or a bare name resolved on PATH. Presence is
            // probed at runtime, not here, so a temporarily missing player does
            // not invalidate the whole plugin.
            _ => {
                if player.executable.trim().is_empty() {
                    warn!(
                        "plugin {} player {} needs an executable",
                        manifest.id, player.id
                    );
                    continue;
                }
                (player.executable.trim().to_string(), None)
            }
        };

        let capabilities = match &player.capabilities {
            Some(values) => {
                let normalized = crate::domain::normalize_capabilities(values);
                for value in values {
                    if !crate::domain::PLAYER_CAPABILITIES
                        .iter()
                        .any(|known| known.eq_ignore_ascii_case(value.trim()))
                    {
                        warn!(
                            "plugin {} player {} has unknown capability: {value}",
                            manifest.id, player.id
                        );
                    }
                }
                normalized
            }
            None => crate::domain::default_capabilities(),
        };

        players.push(PluginPlayer {
            plugin_id: manifest.id.clone(),
            player_id: player.id.clone(),
            name: player.name.clone(),
            transport,
            executable,
            entry,
            args: player.args.clone(),
            proxy: player.proxy,
            capabilities,
        });
    }
    Ok(players)
}

pub(super) fn broken_plugin(
    directory: &Path,
    folder: &str,
    manifest: Option<&Manifest>,
    error: String,
) -> Plugin {
    warn!("plugin {folder} is invalid: {error}");
    Plugin {
        info: PluginInfo {
            id: manifest
                .map(|manifest| manifest.id.clone())
                .filter(|id| valid_id(id))
                .unwrap_or_else(|| folder.to_string()),
            name: manifest
                .map(|manifest| manifest.name.clone())
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| folder.to_string()),
            version: manifest
                .map(|manifest| manifest.version.clone())
                .unwrap_or_default(),
            description: manifest
                .map(|manifest| manifest.description.clone())
                .unwrap_or_default(),
            api_version: manifest
                .map_or(config::PLUGIN_API_VERSION, |manifest| manifest.api_version),
            players: manifest
                .map(|manifest| {
                    manifest
                        .players
                        .iter()
                        .map(|player| player.name.clone())
                        .collect()
                })
                .unwrap_or_default(),
            events: manifest
                .map(|manifest| manifest.events.clone())
                .unwrap_or_default(),
            enabled: false,
            validation_error: Some(error),
            last_run_error: None,
            trusted: false,
            last_run: None,
        },
        directory: directory.to_path_buf(),
        runtime: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_players_default_proxy_to_false() {
        let manifest: Manifest = serde_json::from_str(
            r#"{
                    "id": "lookie.players",
                    "name": "Players",
                    "version": "1.0.0",
                    "entry": "player.ps1",
                    "players": [
                        { "id": "plain", "name": "Plain", "entry": "player.ps1" },
                        { "id": "relayed", "name": "Relayed", "entry": "player.ps1", "proxy": true }
                    ]
                }"#,
        )
        .unwrap();
        assert_eq!(manifest.players.len(), 2);
        assert!(!manifest.players[0].proxy);
        assert!(manifest.players[1].proxy);
        assert_eq!(manifest.players[0].transport, ManifestTransport::Plugin);
    }

    #[test]
    fn manifest_players_accept_builtin_transports() {
        let manifest: Manifest = serde_json::from_str(
                r#"{
                    "id": "lookie.external",
                    "name": "External",
                    "version": "1.0.0",
                    "players": [
                        { "id": "vlc", "name": "VLC", "transport": "vlc_http", "executable": "vlc.exe" },
                        { "id": "mpc", "name": "MPC", "transport": "launch", "executable": "mpc-hc64.exe", "args": ["{uri}"] }
                    ]
                }"#,
            )
            .unwrap();
        assert_eq!(manifest.players.len(), 2);
        assert_eq!(manifest.players[0].transport, ManifestTransport::VlcHttp);
        assert_eq!(manifest.players[0].executable, "vlc.exe");
        assert_eq!(manifest.players[1].transport, ManifestTransport::Launch);
        assert_eq!(manifest.players[1].args, vec!["{uri}"]);
    }

    #[test]
    fn a_manifest_cannot_declare_events_and_players() {
        let directory =
            std::env::temp_dir().join(format!("lumacast-plugin-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let manifest: Manifest = serde_json::from_str(
                r#"{
                    "id": "lookie.mixed",
                    "name": "Mixed",
                    "version": "1.0.0",
                    "entry": "main.ps1",
                    "events": ["playback.started"],
                    "players": [
                        { "id": "vlc", "name": "VLC", "transport": "vlc_http", "executable": "vlc.exe" }
                    ]
                }"#,
            )
            .unwrap();
        let error = validate_manifest(&directory, &manifest).unwrap_err();
        assert!(error.contains("不能同时"));
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_players_only_manifest_needs_no_entry() {
        let directory =
            std::env::temp_dir().join(format!("lumacast-plugin-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let manifest: Manifest = serde_json::from_str(
                r#"{
                    "id": "lookie.vlc",
                    "name": "VLC",
                    "version": "1.0.0",
                    "players": [
                        { "id": "vlc", "name": "VLC", "transport": "vlc_http", "executable": "vlc.exe" }
                    ]
                }"#,
            )
            .unwrap();
        let runtime = validate_manifest(&directory, &manifest).unwrap();
        assert!(runtime.events.is_empty());
        assert_eq!(runtime.players.len(), 1);
        assert_eq!(runtime.players[0].transport, PlayerTransport::VlcHttp);
        assert_eq!(runtime.players[0].executable, "vlc.exe");
        assert!(runtime.players[0].entry.is_none());
        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_builtin_transport_player_without_executable_is_skipped() {
        let directory =
            std::env::temp_dir().join(format!("lumacast-plugin-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let manifest: Manifest = serde_json::from_str(
                r#"{
                    "id": "lookie.broken",
                    "name": "Broken",
                    "version": "1.0.0",
                    "players": [
                        { "id": "vlc", "name": "VLC", "transport": "vlc_http" },
                        { "id": "mpc", "name": "MPC", "transport": "launch", "executable": "mpc.exe" }
                    ]
                }"#,
            )
            .unwrap();
        let runtime = validate_manifest(&directory, &manifest).unwrap();
        assert_eq!(runtime.players.len(), 1);
        assert_eq!(runtime.players[0].player_id, "mpc");
        let _ = fs::remove_dir_all(&directory);
    }
}
