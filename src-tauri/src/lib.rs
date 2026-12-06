mod application;
mod config;
mod domain;
mod error;
mod infrastructure;
mod interfaces;
mod logging;
mod platform;
mod state;

use tauri::{App, AppHandle, Manager, RunEvent, WindowEvent};
use tracing::{error, info};

fn migrations() -> Vec<tauri_plugin_sql::Migration> {
    vec![tauri_plugin_sql::Migration {
        version: 1,
        description: "create kv table",
        sql: "CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL, updated_at TEXT NOT NULL);",
        kind: tauri_plugin_sql::MigrationKind::Up,
    }]
}

fn setup_logging() {
    logging::init();
    info!(
        "LumaCast {} starting on {} ({})",
        config::APP_VERSION,
        platform::name(),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    info!("log output: {}", logging::description());
}

/// 第二个实例被启动时把已有窗口拉回前台，然后由单实例插件退出新进程。
fn focus_running_instance(app: &AppHandle) {
    tracing::debug!("second instance activated; showing main window");
    interfaces::window::show_main_window(app);
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    interfaces::tray::create_tray(app)
}

/// 快捷键在托盘之后绑定：注册失败只记警告，不阻塞应用启动。
/// 放到异步任务里执行，避免 macOS 上插件回主线程注册时与 setup 互相等待。
fn setup_shortcuts(handle: &AppHandle, shortcut: String) {
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let shortcuts = handle.state::<state::AppState>().shortcuts.clone();
        if let Err(error) = shortcuts.bind(&shortcut) {
            tracing::warn!("unable to register shortcut {shortcut}: {error}");
        }
    });
}

/// 接收页与选择窗口的事件桥接；先于窗口显示安装，避免丢掉最早的事件。
fn setup_ipc(handle: &AppHandle) {
    interfaces::presentation::PickerPresenter::new(handle.clone()).install();
}

/// 主窗口的显示策略：正常情况由前端首帧后调用 `frontend_ready` 显示，
/// 前端脚本加载失败时用兜底定时器显示，另外接管关闭按钮的“收进托盘”行为。
fn setup_window(app: &App, handle: &AppHandle, settings: &crate::domain::Settings) {
    let Some(window) = app.get_webview_window(config::MAIN_WINDOW_LABEL) else {
        return;
    };
    interfaces::window::set_reveal_on_ready(!settings.start_minimized);
    if !settings.start_minimized {
        spawn_reveal_fallback(handle.clone());
    }

    let runtime = app.state::<state::AppState>().runtime.clone();
    let event_handle = handle.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            let close_to_tray =
                tauri::async_runtime::block_on(async { runtime.settings().await.close_to_tray });
            if close_to_tray {
                // 收进托盘：进程继续跑，DMR 保持可被发现。
                api.prevent_close();
                interfaces::window::hide_window(&event_handle, config::MAIN_WINDOW_LABEL);
                interfaces::window::set_reveal_on_ready(false);
            }
            // 设置关闭后放行默认行为，窗口关闭即退出应用。
        }
    });
}

/// 前端迟迟不上报首帧时兜底显示主窗口，避免应用永远没有窗口。
fn spawn_reveal_fallback(handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(
            config::FRONTEND_READY_FALLBACK_SECS,
        ))
        .await;
        if interfaces::window::FRONTEND_READY.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        if let Some(window) = handle.get_webview_window(config::MAIN_WINDOW_LABEL) {
            if !window.is_visible().unwrap_or(false) {
                tracing::warn!("frontend did not report ready; showing the main window anyway");
                let _ = window.show();
            }
        }
    });
}

fn setup_shell(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let settings = state::bootstrap(&handle)?;
    let close_to_tray = settings.close_to_tray;

    setup_tray(&handle)?;
    setup_shortcuts(&handle, settings.show_shortcut.clone());
    setup_ipc(&handle);
    info!(
        "application shell ready (start minimized: {}, close to tray: {})",
        settings.start_minimized, close_to_tray
    );
    setup_window(app, &handle, &settings);
    Ok(())
}

pub fn run() {
    setup_logging();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_running_instance(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        // 右键菜单里的剪切/复制/粘贴走系统剪贴板。
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(
            tauri_plugin_sql::Builder::default()
                .add_migrations(config::DB_URL, migrations())
                .build(),
        )
        // 检查更新：端点与公钥在 tauri.conf.json 的 plugins.updater。
        .plugin(tauri_plugin_updater::Builder::new().build())
        // 打开外部链接（仓库地址、下载页）。
        .plugin(tauri_plugin_opener::init())
        // 安装完更新后重启自身；由前端 `@tauri-apps/plugin-process` 的 relaunch 调用。
        .plugin(tauri_plugin_process::init())
        .setup(setup_shell)
        .invoke_handler(tauri::generate_handler![
            interfaces::commands::get_status,
            interfaces::commands::frontend_ready,
            interfaces::commands::system_accent_color,
            interfaces::commands::pick_player_executable,
            interfaces::commands::list_system_fonts,
            interfaces::commands::configure_device,
            interfaces::commands::restart_device,
            interfaces::commands::begin_shortcut_capture,
            interfaces::commands::resume_shortcut,
            interfaces::commands::set_ui_locale,
            interfaces::commands::transport,
            interfaces::commands::select_cast,
            interfaces::commands::dismiss_cast,
            interfaces::commands::open_cast_picker,
            interfaces::commands::close_cast_picker_window,
            interfaces::commands::list_plugins,
            interfaces::commands::reload_plugins,
            interfaces::commands::set_plugin_enabled,
            interfaces::commands::trust_plugin,
            interfaces::commands::untrust_plugin,
            interfaces::commands::import_plugin,
            interfaces::commands::test_plugin,
            interfaces::commands::pick_plugin_folder,
            interfaces::commands::pick_plugin_archive,
            interfaces::commands::save_plugin,
            interfaces::commands::delete_plugin,
            interfaces::commands::read_plugin_draft,
            interfaces::commands::list_plugin_files,
            interfaces::commands::read_plugin_file,
            interfaces::commands::write_plugin_file,
            interfaces::commands::get_plugins_dir,
            interfaces::commands::open_plugins_dir,
            interfaces::commands::set_builtin_player_enabled,
            interfaces::commands::plugin_runtime,
            interfaces::commands::get_cache_info,
            interfaces::commands::clear_cache,
            interfaces::commands::export_logs,
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(error) => {
            error!("failed to build LumaCast: {error}");
            return;
        }
    };

    app.run(|_, event| {
        if let RunEvent::Exit = event {
            info!("LumaCast stopped");
            logging::shutdown();
        }
    });
}
