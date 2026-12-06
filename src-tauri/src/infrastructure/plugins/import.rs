//! Importing a plugin folder or zip into the plugin directory.

use super::*;

impl PluginManager {
    /// Copies a folder or zip into the plugin directory. Imported plugins stay
    /// disabled and untrusted; the user reviews and enables them afterwards.
    pub(super) async fn import(&self, source: &str) -> Result<Vec<PluginInfo>, String> {
        let _state = self.state_lock.lock().await;
        let source = Path::new(source.trim());
        if source.as_os_str().is_empty() {
            return Err("请选择插件文件夹或压缩包".to_string());
        }
        if !source.exists() {
            return Err("所选路径不存在".to_string());
        }

        // Stage the source in a private temp folder so a zip can be inspected
        // exactly like a folder before anything reaches the plugin directory.
        let staging = self
            .directory
            .join(format!(".import-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&staging).map_err(|error| format!("无法创建导入临时目录：{error}"))?;

        let result = async {
            if source.is_dir() {
                copy_plugin_tree(source, &staging)?;
            } else if source
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
            {
                extract_zip(source, &staging)?;
            } else {
                return Err("只支持导入插件文件夹或 .zip 压缩包".to_string());
            }

            let root = find_plugin_root(&staging)?;
            let manifest_text = fs::read_to_string(root.join(config::PLUGIN_MANIFEST_FILE))
                .map_err(|error| format!("无法读取 plugin.json：{error}"))?;
            let manifest: Manifest = serde_json::from_str(&manifest_text)
                .map_err(|error| format!("plugin.json 解析失败：{error}"))?;
            if !valid_id(manifest.id.trim()) {
                return Err("插件清单的 id 无效".to_string());
            }
            // Validate from a stable relative location before moving anything.
            validate_manifest(&root, &manifest)?;

            let id = manifest.id.trim().to_string();
            let destination = self.directory.join(&id);
            if destination.exists() {
                return Err(format!("插件已存在：{id}"));
            }
            if source.is_dir() {
                if let (Ok(source), Ok(target)) =
                    (fs::canonicalize(source), fs::canonicalize(&root))
                {
                    if source == target && target.starts_with(&self.directory) {
                        return Err("该插件已经在插件目录中".to_string());
                    }
                }
            }
            move_into_place(&root, &destination)?;
            info!("plugin {id} imported");
            Ok::<(), String>(())
        }
        .await;

        let _ = fs::remove_dir_all(&staging);
        result?;
        Ok(self.reload_inner().await)
    }
}

/// Copies a plugin folder into `destination`, refusing links and enforcing
/// the import size limits.
fn copy_plugin_tree(source: &Path, destination: &Path) -> Result<(), String> {
    let mut budget = config::PLUGIN_IMPORT_MAX_BYTES;
    let mut files = 0usize;
    copy_tree_inner(source, destination, &mut files, &mut budget)
}

fn copy_tree_inner(
    source: &Path,
    destination: &Path,
    files: &mut usize,
    budget: &mut u64,
) -> Result<(), String> {
    for entry in fs::read_dir(source).map_err(|error| format!("无法读取插件目录：{error}"))?
    {
        let entry = entry.map_err(|error| format!("无法读取插件目录：{error}"))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("无法读取插件文件：{error}"))?;
        // Symlinks could point outside the plugin and copy unrelated data.
        if file_type.is_symlink() {
            return Err("插件目录不能包含符号链接".to_string());
        }
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            fs::create_dir_all(&target).map_err(|error| format!("无法创建插件子目录：{error}"))?;
            copy_tree_inner(&path, &target, files, budget)?;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        *files += 1;
        if *files > config::PLUGIN_IMPORT_MAX_FILES {
            return Err(format!(
                "插件文件过多（上限 {} 个）",
                config::PLUGIN_IMPORT_MAX_FILES
            ));
        }
        let length = entry
            .metadata()
            .map_err(|error| format!("无法读取插件文件大小：{error}"))?
            .len();
        if length > *budget {
            return Err(format!(
                "插件超过大小上限（{} MB）",
                config::PLUGIN_IMPORT_MAX_BYTES / (1024 * 1024)
            ));
        }
        *budget -= length;
        fs::copy(&path, &target).map_err(|error| format!("无法复制插件文件：{error}"))?;
    }
    Ok(())
}

/// Extracts a zip into `destination`, rejecting path traversal, links and
/// oversized archives.
fn extract_zip(source: &Path, destination: &Path) -> Result<(), String> {
    let file = fs::File::open(source).map_err(|error| format!("无法打开压缩包：{error}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| format!("无法读取压缩包：{error}"))?;
    if archive.len() > config::PLUGIN_IMPORT_MAX_FILES {
        return Err(format!(
            "压缩包文件过多（上限 {} 个）",
            config::PLUGIN_IMPORT_MAX_FILES
        ));
    }
    let mut budget = config::PLUGIN_IMPORT_MAX_BYTES;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("无法读取压缩包条目：{error}"))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err("压缩包包含非法路径".to_string());
        };
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err("压缩包不能包含符号链接".to_string());
        }
        let target = destination.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|error| format!("无法创建插件子目录：{error}"))?;
            continue;
        }
        let length = entry.size();
        if length > budget {
            return Err(format!(
                "插件超过大小上限（{} MB）",
                config::PLUGIN_IMPORT_MAX_BYTES / (1024 * 1024)
            ));
        }
        budget -= length;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("无法创建插件子目录：{error}"))?;
        }
        let mut out =
            fs::File::create(&target).map_err(|error| format!("无法写入插件文件：{error}"))?;
        std::io::copy(&mut entry, &mut out)
            .map_err(|error| format!("无法解压插件文件：{error}"))?;
    }
    Ok(())
}

/// Accepts either a manifest at the archive root or one inside a single
/// top-level folder (the usual "zip a folder" layout).
fn find_plugin_root(directory: &Path) -> Result<PathBuf, String> {
    if directory.join(config::PLUGIN_MANIFEST_FILE).is_file() {
        return Ok(directory.to_path_buf());
    }
    let mut candidates = Vec::new();
    for entry in fs::read_dir(directory).map_err(|error| format!("无法读取插件目录：{error}"))?
    {
        let entry = entry.map_err(|error| format!("无法读取插件目录：{error}"))?;
        if entry
            .file_type()
            .map_err(|error| format!("无法读取插件文件：{error}"))?
            .is_dir()
            && entry.path().join(config::PLUGIN_MANIFEST_FILE).is_file()
        {
            candidates.push(entry.path());
        }
    }
    match candidates.len() {
        1 => Ok(candidates.remove(0)),
        0 => Err("找不到 plugin.json".to_string()),
        _ => Err("压缩包包含多个插件，请一次导入一个".to_string()),
    }
}

/// Renames a validated staging folder into the plugin directory. Falls back
/// to a copy when the temp and target are on different volumes.
fn move_into_place(staged: &Path, destination: &Path) -> Result<(), String> {
    if fs::rename(staged, destination).is_ok() {
        return Ok(());
    }
    if let Err(error) = copy_plugin_tree(staged, destination) {
        // Do not leave a half-copied plugin behind: its folder would block a
        // retry with "already exists".
        let _ = fs::remove_dir_all(destination);
        return Err(error);
    }
    fs::remove_dir_all(staged).map_err(|error| format!("无法清理导入临时目录：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::plugins::test_support::*;

    #[tokio::test]
    async fn import_copies_a_folder_as_an_untrusted_disabled_plugin() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        let source = std::env::temp_dir().join(format!("lumacast-import-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join("plugin.json"),
            r#"{
                    "id": "lookie.imported",
                    "name": "Imported",
                    "version": "1.0.0",
                    "events": ["playback.started"],
                    "entry": "main.ps1"
                }"#,
        )
        .unwrap();
        fs::write(source.join("main.ps1"), "Write-Output ok").unwrap();

        let manager = test_manager(&root);
        let infos = manager.import(source.to_str().unwrap()).await.unwrap();
        let plugin = infos
            .iter()
            .find(|info| info.id == "lookie.imported")
            .unwrap();
        assert!(plugin.validation_error.is_none());
        assert!(!plugin.enabled);
        assert!(!plugin.trusted);
        assert!(root.join("lookie.imported").join("plugin.json").is_file());
        assert!(root.join("lookie.imported").join("main.ps1").is_file());

        // Importing the same id again is refused instead of overwriting.
        assert!(manager.import(source.to_str().unwrap()).await.is_err());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&source);
    }
}
