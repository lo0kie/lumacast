use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::application::{AppStatus, TransportCommand};
use crate::config;
use crate::domain::{PlayerTransport, PluginInfo, Settings};
use crate::state::AppState;

use super::error::{CommandError, CommandErrorCode};

/// 文件选择器要选什么：单个文件还是目录。
#[derive(Debug, Clone, Copy)]
enum PickKind {
    File,
    Folder,
}

/// 一个扩展名过滤器：显示名 + 允许的扩展名。
type PickFilter = (&'static str, &'static [&'static str]);

/// 播放器程序可选的扩展名，按平台决定。
const PLAYER_FILTER_NAME: &str = "可执行文件";

fn player_filters() -> [PickFilter; 1] {
    [(PLAYER_FILTER_NAME, crate::platform::executable_filters())]
}

const ARCHIVE_FILTERS: &[PickFilter] = &[("插件压缩包", &["zip"])];

/// 系统对话框是模态的，必须放到阻塞线程池上跑，否则会卡住异步运行时。
async fn run_file_dialog<F>(
    code: CommandErrorCode,
    dialog: F,
) -> Result<Option<tauri_plugin_dialog::FilePath>, CommandError>
where
    F: FnOnce() -> Option<tauri_plugin_dialog::FilePath> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(dialog)
        .await
        .map_err(|error| CommandError::new(code, error.to_string()))
}

/// 弹系统文件选择器并返回选中路径的字符串形式。
///
/// 取消选择、或系统给回的不是本地路径，都按“没有选择”处理，前端保留原值。
/// 三个 `pick_*` 命令只差标题、模式和扩展名过滤，其余样板都在这里。
async fn pick_path(
    app: AppHandle,
    title: &'static str,
    kind: PickKind,
    filters: &[PickFilter],
) -> Result<Option<String>, CommandError> {
    // 过滤器本身全是 `'static` 字符串，拷成 `Vec` 后就能安全地移进阻塞任务。
    let filters = filters.to_vec();
    let picked = run_file_dialog(CommandErrorCode::PickerFailed, move || {
        use tauri_plugin_dialog::DialogExt;
        let mut dialog = app.dialog().file().set_title(title);
        for (name, extensions) in filters {
            dialog = dialog.add_filter(name, extensions);
        }
        match kind {
            PickKind::File => dialog.blocking_pick_file(),
            PickKind::Folder => dialog.blocking_pick_folder(),
        }
    })
    .await?;

    Ok(picked
        .and_then(|file| file.into_path().ok())
        .map(|path| path.display().to_string()))
}

#[tauri::command]
pub async fn get_status(state: State<'_, AppState>) -> Result<AppStatus, CommandError> {
    Ok(state.runtime.status().await)
}

/// 前端应用完主题、渲染出第一帧后调用；Rust 此时才显示主窗口。
///
/// 只认主窗口：接收页与独立选择窗口也加载同一份前端，不能让它们把主窗口拉出来。
#[tauri::command]
pub fn frontend_ready(
    app: AppHandle,
    window: tauri::WebviewWindow,
    theme: Option<String>,
) -> Result<(), CommandError> {
    if window.label() != config::MAIN_WINDOW_LABEL {
        return Ok(());
    }
    tracing::debug!("command frontend_ready: theme={theme:?}");
    super::window::FRONTEND_READY.store(true, std::sync::atomic::Ordering::Relaxed);
    super::window::reveal_main_window(&app, theme.as_deref());
    Ok(())
}

#[tauri::command]
pub async fn list_system_fonts() -> Result<Vec<String>, CommandError> {
    tauri::async_runtime::spawn_blocking(crate::platform::system_fonts)
        .await
        .map_err(|error| CommandError::new(CommandErrorCode::FontListFailed, error.to_string()))
}

/// 系统强调色（`#rrggbb`）；非 Windows 或读取失败时返回 null，前端退回默认色板。
#[tauri::command]
pub async fn system_accent_color() -> Result<Option<String>, CommandError> {
    tauri::async_runtime::spawn_blocking(crate::platform::system_accent_color)
        .await
        .map_err(|error| CommandError::new(CommandErrorCode::AccentColorFailed, error.to_string()))
}

/// Opens the system file picker for a player executable.
///
/// Runs on the blocking pool: the dialog is modal and must not tie up the
/// async runtime. Cancelling returns `None`; the UI keeps the old value.
#[tauri::command]
pub async fn pick_player_executable(app: AppHandle) -> Result<Option<String>, CommandError> {
    pick_path(app, "选择播放器程序", PickKind::File, &player_filters()).await
}

#[tauri::command]
pub async fn configure_device(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<AppStatus, CommandError> {
    tracing::debug!("command configure_device: port={}", settings.http_port);
    Ok(state.configure.execute(settings).await?)
}

/// Restarts the DLNA renderer without touching persisted settings.
///
/// Stops the SSDP/HTTP services and starts them again, which re-announces the
/// device and re-binds the listening socket. Useful when a router or firewall
/// change made the renderer unreachable.
#[tauri::command]
pub async fn restart_device(state: State<'_, AppState>) -> Result<AppStatus, CommandError> {
    tracing::info!("command restart_device");
    state
        .device
        .restart()
        .await
        .map_err(|error| CommandError::new(CommandErrorCode::RendererRestartFailed, error))?;
    Ok(state.runtime.status().await)
}

/// 开始录制快捷键时临时释放全局组合键。
///
/// 已注册的全局组合键会先于 WebView 收到按键，不释放的话录制控件永远
/// 看不到用户按下的那一组键。
#[tauri::command]
pub async fn begin_shortcut_capture(state: State<'_, AppState>) -> Result<(), CommandError> {
    state
        .shortcuts
        .suspend()
        .map_err(|error| CommandError::new(CommandErrorCode::ShortcutSuspendFailed, error))
}

#[tauri::command]
pub async fn resume_shortcut(state: State<'_, AppState>) -> Result<(), CommandError> {
    state
        .shortcuts
        .resume()
        .map_err(|error| CommandError::new(CommandErrorCode::ShortcutResumeFailed, error))
}

/// 前端把实际生效的界面语言同步过来，用于托盘菜单和窗口标题。
#[tauri::command]
pub fn set_ui_locale(app: AppHandle, locale: String) -> Result<(), CommandError> {
    tracing::debug!("command set_ui_locale: {locale}");
    super::tray::apply_locale(&app, &locale);
    Ok(())
}

#[tauri::command]
pub async fn transport(
    state: State<'_, AppState>,
    command: TransportCommand,
) -> Result<AppStatus, CommandError> {
    tracing::debug!("command transport: {command:?}");
    Ok(state.runtime.transport(command).await?)
}

#[tauri::command]
pub async fn select_cast(
    state: State<'_, AppState>,
    adapter_id: Option<String>,
) -> Result<AppStatus, CommandError> {
    tracing::info!("command select_cast: adapter={adapter_id:?}");
    let (status, selected) = state
        .runtime
        .select_cast_with_result(adapter_id.clone())
        .await?;
    if !selected {
        return Ok(status);
    }

    // Open the receiver page from Rust: the picker window is destroyed as soon
    // as the target is assigned, so the page cannot reliably open it itself.
    let opens_browser = match adapter_id.as_deref() {
        Some(id) => {
            status.device.session.target.as_deref() == Some(id)
                && state.runtime.adapters().await.iter().any(|adapter| {
                    adapter.id == id && adapter.transport == PlayerTransport::Browser
                })
        }
        None => {
            status.device.session.target.is_some() && {
                let target = status.device.session.target.as_deref().unwrap_or_default();
                state.runtime.adapters().await.iter().any(|adapter| {
                    adapter.id == target && adapter.transport == PlayerTransport::Browser
                })
            }
        }
    };
    if opens_browser {
        let url = browser_receiver_url(&state).await;
        if let Err(error) = state.launcher.open(&url) {
            tracing::warn!("unable to open browser receiver: {error}");
        }
    }

    Ok(status)
}

#[tauri::command]
pub async fn dismiss_cast(state: State<'_, AppState>) -> Result<AppStatus, CommandError> {
    tracing::info!("command dismiss_cast");
    Ok(state.runtime.dismiss_cast().await)
}

#[tauri::command]
pub async fn open_cast_picker(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppStatus, CommandError> {
    let status = state.runtime.status().await;
    if !status.device.session.is_pending() {
        return Err(CommandError::new(
            CommandErrorCode::NoPendingCast,
            "no cast is waiting for a target",
        ));
    }
    crate::interfaces::window::show_cast_picker(&app);
    Ok(status)
}

#[tauri::command]
pub fn close_cast_picker_window(app: AppHandle) {
    crate::interfaces::window::close_cast_picker(&app);
}

async fn browser_receiver_url(state: &AppState) -> String {
    let status = state.runtime.status().await;
    let address = status
        .device
        .address
        .unwrap_or_else(|| config::LOOPBACK_HOST.to_string());
    format!(
        "http://{address}:{}{}",
        status.device.port,
        config::RECEIVER_PAGE_PATH
    )
}

/// Re-resolves the player catalog after plugin state changed and republishes
/// the status so the picker and dashboard see the new adapters.
async fn sync_players(state: &AppState) {
    let players = crate::domain::catalog_plugins(state.plugins.players().await);
    state.runtime.registry().set_plugins(players).await;
    state.runtime.refresh_players().await;
    state.runtime.refresh_active_player().await;
}

#[tauri::command]
pub async fn list_plugins(state: State<'_, AppState>) -> Result<Vec<PluginInfo>, CommandError> {
    Ok(state.plugins.list().await)
}

#[tauri::command]
pub async fn reload_plugins(state: State<'_, AppState>) -> Result<Vec<PluginInfo>, CommandError> {
    let infos = state.plugins.reload().await;
    sync_players(&state).await;
    Ok(infos)
}

#[tauri::command]
pub async fn set_plugin_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<Vec<PluginInfo>, CommandError> {
    let infos = state
        .plugins
        .set_enabled(&id, enabled)
        .await
        .map_err(CommandError::from)?;
    // Enabling or disabling a plugin adds or removes its player adapters.
    sync_players(&state).await;
    Ok(infos)
}

/// Confirms that a plugin's code may run before its switch is turned on.
#[tauri::command]
pub async fn trust_plugin(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<PluginInfo>, CommandError> {
    state.plugins.trust(&id).await.map_err(CommandError::from)
}

/// Revokes the trust decision. The plugin is disabled in the same step, so
/// its player adapters must be refreshed as well.
#[tauri::command]
pub async fn untrust_plugin(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<PluginInfo>, CommandError> {
    let infos = state
        .plugins
        .untrust(&id)
        .await
        .map_err(CommandError::from)?;
    sync_players(&state).await;
    Ok(infos)
}

/// Copies a folder or `.zip` into the plugin directory. The plugin is left
/// disabled and untrusted.
#[tauri::command]
pub async fn import_plugin(
    state: State<'_, AppState>,
    source: String,
) -> Result<Vec<PluginInfo>, CommandError> {
    let infos = state
        .plugins
        .import(&source)
        .await
        .map_err(CommandError::from)?;
    sync_players(&state).await;
    Ok(infos)
}

/// Runs an event plugin once with a synthetic payload and returns the updated
/// info, including its last-run output.
#[tauri::command]
pub async fn test_plugin(
    state: State<'_, AppState>,
    id: String,
) -> Result<PluginInfo, CommandError> {
    state.plugins.test(&id).await.map_err(CommandError::from)
}

#[tauri::command]
pub async fn pick_plugin_folder(app: AppHandle) -> Result<Option<String>, CommandError> {
    pick_path(app, "选择插件文件夹", PickKind::Folder, &[]).await
}

#[tauri::command]
pub async fn pick_plugin_archive(app: AppHandle) -> Result<Option<String>, CommandError> {
    pick_path(app, "选择插件压缩包", PickKind::File, ARCHIVE_FILTERS).await
}

#[tauri::command]
pub async fn save_plugin(
    state: State<'_, AppState>,
    draft: crate::application::dto::PluginDraft,
) -> Result<Vec<PluginInfo>, CommandError> {
    let infos = state
        .plugins
        .save(draft)
        .await
        .map_err(CommandError::from)?;
    sync_players(&state).await;
    Ok(infos)
}

#[tauri::command]
pub async fn delete_plugin(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<PluginInfo>, CommandError> {
    let infos = state
        .plugins
        .delete(&id)
        .await
        .map_err(CommandError::from)?;
    sync_players(&state).await;
    Ok(infos)
}

#[tauri::command]
pub async fn read_plugin_draft(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<crate::application::dto::PluginDraft>, CommandError> {
    state
        .plugins
        .read_draft(&id)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_plugin_files(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<String>, CommandError> {
    state
        .plugin_files
        .list_files(&id)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn read_plugin_file(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> Result<String, CommandError> {
    state
        .plugin_files
        .read_file(&id, &path)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn write_plugin_file(
    state: State<'_, AppState>,
    id: String,
    path: String,
    content: String,
) -> Result<Vec<PluginInfo>, CommandError> {
    let infos = state
        .plugin_files
        .write_file(&id, &path, &content)
        .await
        .map_err(CommandError::from)?;
    sync_players(&state).await;
    Ok(infos)
}

#[tauri::command]
pub fn get_plugins_dir(state: State<'_, AppState>) -> String {
    state.plugin_files.directory().display().to_string()
}

#[tauri::command]
pub fn open_plugins_dir(state: State<'_, AppState>) -> Result<String, CommandError> {
    state
        .plugin_files
        .open_directory()
        .map_err(CommandError::from)
}

/// Switches one of the player adapters that ship with the app.
#[tauri::command]
pub async fn set_builtin_player_enabled(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<AppStatus, CommandError> {
    state
        .player_settings
        .set_player_enabled(&id, enabled)
        .await
        .map_err(CommandError::from)?;
    state
        .runtime
        .registry()
        .set_builtin_disabled(state.player_settings.disabled().await)
        .await;
    state.runtime.refresh_players().await;
    state.runtime.refresh_active_player().await;
    Ok(state.runtime.status().await)
}

#[tauri::command]
pub fn plugin_runtime() -> crate::application::dto::PluginRuntimeInfo {
    crate::application::dto::PluginRuntimeInfo {
        api_version: config::PLUGIN_API_VERSION,
        events: crate::domain::PluginEventKind::ALL
            .into_iter()
            .map(|kind| crate::application::dto::PluginEventInfo {
                name: kind.as_str().to_string(),
                description: kind.description().to_string(),
                hint: kind.hint().to_string(),
            })
            .collect(),
    }
}

/// 缓存占用统计，镜像前端 contracts/cache.ts 的 CacheInfo。
/// WebView 浏览数据大小在 Rust 侧拿不到，所以只统计日志文件。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    pub log_bytes: u64,
    pub log_files: usize,
    pub log_directory: String,
}

/// 导出日志链路上每一步的失败都是同一类错误，统一在这里构造。
fn export_failed(error: impl std::fmt::Display) -> CommandError {
    CommandError::new(CommandErrorCode::ExportLogsFailed, error.to_string())
}

fn cache_info_from(stats: (u64, usize, std::path::PathBuf)) -> CacheInfo {
    let (log_bytes, log_files, log_directory) = stats;
    CacheInfo {
        log_bytes,
        log_files,
        log_directory: log_directory.display().to_string(),
    }
}

/// 设置页「日志与缓存」：展示日志文件占用。
#[tauri::command]
pub async fn get_cache_info() -> Result<CacheInfo, CommandError> {
    let info =
        tauri::async_runtime::spawn_blocking(|| cache_info_from(crate::logging::cache_stats()))
            .await
            .map_err(|error| {
                CommandError::new(CommandErrorCode::CacheInfoFailed, error.to_string())
            })?;
    Ok(info)
}

/// 清掉旧日志与 WebView 浏览数据；当天日志仍被写句柄占用，不能删。
#[tauri::command]
pub async fn clear_cache(app: AppHandle) -> Result<CacheInfo, CommandError> {
    let info = tauri::async_runtime::spawn_blocking(|| {
        crate::logging::clear_old_log_files();
        cache_info_from(crate::logging::cache_stats())
    })
    .await
    .map_err(|error| CommandError::new(CommandErrorCode::CacheClearFailed, error.to_string()))?;

    // 偏好存在 SQLite，清 WebView 数据不会丢设置；localStorage 只有首帧主题镜像。
    if let Some(window) = app.get_webview_window(config::MAIN_WINDOW_LABEL) {
        if let Err(error) = window.clear_all_browsing_data() {
            tracing::warn!("failed to clear webview browsing data: {error}");
        }
    } else {
        tracing::warn!("main window not found; skipped webview browsing data clear");
    }

    Ok(info)
}

/// 弹出另存为对话框，把所有日志合并成一份 UTF-8 文本导出。
#[tauri::command]
pub async fn export_logs(app: AppHandle) -> Result<Option<String>, CommandError> {
    let picked = run_file_dialog(CommandErrorCode::ExportLogsFailed, move || {
        use tauri_plugin_dialog::DialogExt;
        app.dialog()
            .file()
            .set_title("导出日志")
            .set_file_name(config::LOG_EXPORT_FILE_NAME)
            .add_filter("文本文件", &["txt"])
            .blocking_save_file()
    })
    .await?;

    let Some(file) = picked else {
        return Ok(None);
    };
    let path = file.into_path().map_err(export_failed)?;

    let content = tauri::async_runtime::spawn_blocking(crate::logging::merged_logs)
        .await
        .map_err(export_failed)?;

    let displayed = path.display().to_string();
    tauri::async_runtime::spawn_blocking(move || std::fs::write(&path, content))
        .await
        .map_err(export_failed)?
        .map_err(export_failed)?;

    Ok(Some(displayed))
}
