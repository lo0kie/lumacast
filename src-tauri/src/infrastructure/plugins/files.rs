//! Plugin folder access: file listing, reading, writing and opening.

use super::*;

impl PluginManager {
    /// Resolves a plugin's folder.
    pub(super) async fn plugin_dir(&self, id: &str) -> Result<PathBuf, String> {
        let plugins = self.plugins.read().await;
        plugins
            .get(id)
            .map(|plugin| plugin.directory.clone())
            .ok_or_else(|| missing_plugin(id))
    }
}

impl PluginManager {
    /// Resolves a relative path inside `root`, rejecting absolute paths and
    /// anything that escapes the folder (including via symlinks).
    pub(super) fn resolve_inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
        let trimmed = relative.trim();
        if trimmed.is_empty() {
            return Err("文件路径不能为空".to_string());
        }
        let candidate = Path::new(trimmed);
        if candidate.is_absolute() {
            return Err("文件路径必须是插件目录内的相对路径".to_string());
        }
        if candidate.components().any(|part| {
            matches!(
                part,
                std::path::Component::ParentDir
                    | std::path::Component::RootDir
                    | std::path::Component::Prefix(_)
            )
        }) {
            return Err("文件路径不能跳出插件目录".to_string());
        }
        Ok(root.join(candidate))
    }
}

impl PluginManager {
    /// Text files in the plugin folder (one level of subdirectories), sorted.
    pub(super) async fn list_files(&self, id: &str) -> Result<Vec<String>, String> {
        let root = self.plugin_dir(id).await?;
        let mut files = Vec::new();
        collect_files(&root, &root, &mut files, 0)?;
        files.sort();
        Ok(files)
    }
}

impl PluginManager {
    /// Reads a UTF-8 text file inside the plugin folder.
    pub(super) async fn read_file(&self, id: &str, path: &str) -> Result<String, String> {
        let root = self.plugin_dir(id).await?;
        let target = Self::resolve_inside(&root, path)?;
        let canonical_root =
            fs::canonicalize(&root).map_err(|error| format!("无法解析插件目录：{error}"))?;
        let canonical =
            fs::canonicalize(&target).map_err(|error| format!("找不到文件：{error}"))?;
        if !canonical.starts_with(&canonical_root) || !canonical.is_file() {
            return Err("文件必须位于插件目录内".to_string());
        }
        fs::read_to_string(&canonical).map_err(|error| format!("无法读取文件：{error}"))
    }
}

impl PluginManager {
    /// Writes a text file inside the plugin folder and rescans.
    ///
    /// `plugin.json` is owned by the form; editing it here would let the two
    /// views disagree, so it is rejected.
    pub(super) async fn write_file(
        &self,
        id: &str,
        path: &str,
        content: &str,
    ) -> Result<Vec<PluginInfo>, String> {
        let root = self.plugin_dir(id).await?;
        let target = Self::resolve_inside(&root, path)?;
        let relative = target
            .strip_prefix(&root)
            .unwrap_or(&target)
            .components()
            .filter_map(|part| match part {
                std::path::Component::CurDir => None,
                _ => Some(part.as_os_str().to_string_lossy()),
            })
            .collect::<Vec<_>>()
            .join("/");
        if relative == config::PLUGIN_MANIFEST_FILE {
            return Err("plugin.json 请通过插件表单编辑".to_string());
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("无法创建目录：{error}"))?;
        }
        // Re-canonicalize the parent after creation so a symlinked folder
        // cannot redirect the write outside the plugin.
        let canonical_root =
            fs::canonicalize(&root).map_err(|error| format!("无法解析插件目录：{error}"))?;
        let canonical_parent = fs::canonicalize(target.parent().unwrap_or(&root))
            .map_err(|error| format!("无法解析文件目录：{error}"))?;
        if !canonical_parent.starts_with(&canonical_root) {
            return Err("文件必须位于插件目录内".to_string());
        }
        // An existing target may itself be a symlink to a directory outside
        // the plugin. write_atomic's rename would replace the link, but
        // rejecting it here keeps the boundary explicit and portable.
        if let Ok(canonical_target) = fs::canonicalize(&target) {
            if !canonical_target.starts_with(&canonical_root) || !canonical_target.is_file() {
                return Err("文件必须位于插件目录内".to_string());
            }
        }
        crate::infrastructure::storage::write_atomic(&target, content.as_bytes())
            .map_err(|error| format!("无法保存文件：{error}"))?;
        info!("plugin {id} file saved: {}", path.trim());
        Ok(self.reload().await)
    }
}

impl PluginManager {
    pub(super) fn open_directory(&self) -> Result<String, String> {
        let _ = fs::create_dir_all(&self.directory);
        self.launcher
            .open(&self.directory.display().to_string())
            .map_err(|error| format!("无法打开插件目录：{error}"))?;
        Ok(self.directory.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::plugins::test_support::*;

    #[tokio::test]
    async fn reads_and_writes_plugin_files_within_the_folder() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);
        manager.save(sample_draft("lookie.files")).await.unwrap();

        manager
            .write_file("lookie.files", "player.ps1", "Write-Output 1")
            .await
            .unwrap();
        let files = manager.list_files("lookie.files").await.unwrap();
        assert!(files.contains(&"player.ps1".to_string()));
        assert!(files.contains(&"plugin.json".to_string()));
        let text = manager
            .read_file("lookie.files", "player.ps1")
            .await
            .unwrap();
        assert_eq!(text, "Write-Output 1");

        // Escapes and the manifest are refused.
        assert!(manager
            .read_file("lookie.files", "../outside.txt")
            .await
            .is_err());
        assert!(manager
            .write_file("lookie.files", "../outside.txt", "x")
            .await
            .is_err());
        assert!(manager
            .write_file("lookie.files", "plugin.json", "{}")
            .await
            .is_err());
        assert!(!root.join("outside.txt").exists());

        let _ = fs::remove_dir_all(&root);
    }
}
