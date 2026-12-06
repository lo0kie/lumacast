//! Platform boundary for desktop integration.
//!
//! The product target is Windows for now. Everything that differs between
//! Windows, macOS and Linux is collected here so adding another target later
//! does not leak `cfg` branches through the rest of the backend. The non-Windows
//! branches are deliberately conservative placeholders: they compile and use
//! the portable conventions (`command -v`, Unix sockets, `open`/`xdg-open`),
//! but internal player playback stays behind [`ensure_player_support`] until
//! that platform is implemented and tested.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;

use crate::config;
use crate::error::PlayerError;

// Non-Windows variants are reserved for the platform work described above.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopOs {
    Windows,
    MacOs,
    Linux,
    Other,
}

pub const fn os() -> DesktopOs {
    #[cfg(target_os = "windows")]
    {
        DesktopOs::Windows
    }
    #[cfg(target_os = "macos")]
    {
        DesktopOs::MacOs
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        DesktopOs::Linux
    }
    #[cfg(not(any(windows, unix)))]
    {
        DesktopOs::Other
    }
}

pub fn name() -> &'static str {
    match os() {
        DesktopOs::Windows => "Windows",
        DesktopOs::MacOs => "macOS",
        DesktopOs::Linux => "Linux",
        DesktopOs::Other => "当前平台",
    }
}

/// 生产构建的日志目录。开发构建直接写 stderr，不创建文件。
pub fn log_directory() -> PathBuf {
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(base).join(config::APP_NAME).join("logs");
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if cfg!(target_os = "macos") {
            return home.join("Library").join("Logs").join(config::APP_NAME);
        }
        return home
            .join(".local")
            .join("state")
            .join(config::APP_NAME.to_lowercase())
            .join("logs");
    }
    std::env::temp_dir().join(format!("{}-logs", config::APP_NAME.to_lowercase()))
}

/// 返回系统已安装的字体族名称。首次枚举后缓存，安装新字体需重启应用生效。
pub fn system_fonts() -> Vec<String> {
    static FONTS: OnceLock<Vec<String>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut database = fontdb::Database::new();
            database.load_system_fonts();

            let mut names = Vec::new();
            for face in database.faces() {
                for (family, _) in &face.families {
                    let family = family.trim();
                    if !family.is_empty() {
                        names.push(family.to_string());
                    }
                }
            }
            names.sort_by_cached_key(|name| name.to_lowercase());
            names.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
            names
        })
        .clone()
}

/// 读取 Windows 系统强调色，返回 `#rrggbb`。
///
/// `DWM\AccentColor` 是 ABGR 顺序的 DWORD（0xAABBGGRR，低字节是 R），
/// 注册表里存的是用户为强调色选的基色；取不到时返回 None，由前端退回默认色板。
pub fn system_accent_color() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use windows_registry::CURRENT_USER;

        let key = CURRENT_USER.open(r"Software\Microsoft\Windows\DWM").ok()?;
        let value = key.get_u32("AccentColor").ok()?;
        let red = (value & 0xff) as u8;
        let green = ((value >> 8) & 0xff) as u8;
        let blue = ((value >> 16) & 0xff) as u8;
        Some(format!("#{red:02x}{green:02x}{blue:02x}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// 随包可执行文件的平台命名。集中在这里，避免适配器里散落 `cfg!(windows)`。
#[cfg(not(lumacast_lite))]
pub fn bundled_executable_name() -> &'static str {
    match os() {
        DesktopOs::Windows => "mpv.exe",
        _ => "mpv",
    }
}

/// Windows is the only implemented target. Keep this single switch instead of
/// scattering `cfg!(windows)` checks through the player code.
pub fn supports_internal_players() -> bool {
    matches!(os(), DesktopOs::Windows)
}

pub fn support_error() -> Option<String> {
    (!supports_internal_players()).then(|| {
        format!(
            "当前版本仅支持 Windows；{} 的内部播放器接入尚未实现",
            name()
        )
    })
}

pub fn ensure_player_support() -> Result<(), PlayerError> {
    match support_error() {
        Some(message) => Err(PlayerError::UnsupportedPlatform(message)),
        None => Ok(()),
    }
}

/// Checks that an executable exists without launching it.
///
/// Absolute and relative paths are checked on disk; bare names are resolved
/// through the platform search path. Never spawn the player just to test it:
/// GUI players such as PotPlayer would open a window on every settings edit.
pub fn resolve_executable(path: &str) -> bool {
    let path = path.trim();
    if path.is_empty() {
        return false;
    }

    let candidate = Path::new(path);
    if candidate.is_absolute() || path.contains('/') || path.contains('\\') {
        return candidate.is_file();
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let mut command = std::process::Command::new("where.exe");
        command
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        command
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let mut command = std::process::Command::new("sh");
        command
            .arg("-c")
            .arg("command -v -- \"$1\" >/dev/null 2>&1")
            .arg("sh")
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }
}

/// Keeps helper processes out of a console window on Windows.
pub fn configure_tokio_command(command: &mut tokio::process::Command) {
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = command;
    }
}

/// mpv IPC endpoint. Windows uses a named pipe; other Unix hosts use a
/// per-instance socket in the temp directory.
pub fn player_ipc_endpoint(id: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(format!(r"\\.\pipe\lumacast-{id}"))
    } else {
        std::env::temp_dir().join(format!("lumacast-{id}.sock"))
    }
}

/// Extensions the player picker offers, per platform. An empty filter would
/// hide every file, so each platform lists at least one common form.
pub fn executable_filters() -> &'static [&'static str] {
    match os() {
        DesktopOs::Windows => &["exe", "com", "bat", "cmd"],
        DesktopOs::MacOs => &["app", "sh", "command"],
        DesktopOs::Linux => &["sh", "run"],
        DesktopOs::Other => &["exe", "sh"],
    }
}

/// Windows 上给 `cmd /C` 用的命令行：路径整体加双引号，内部的双引号按
/// cmd 的规则转义成 `""`，这样路径里的空格、`&`、`^`、`(`、`)` 都不会
/// 被当作命令语法。
fn quoted_command_line(entry: &Path) -> String {
    format!("\"{}\"", entry.display().to_string().replace('"', "\"\""))
}

/// `.bat`/`.cmd` 只能由 cmd 解释执行。脚本路径不再交给 cmd 去解析：
/// Windows 上用 `raw_arg` 把已经加好引号的命令行原样拼在 `/C` 之后，
/// 避免 `cmd /C "..."` 在路径含元字符时被截断或注入。
#[cfg(target_os = "windows")]
fn cmd_script_command(entry: &Path) -> tokio::process::Command {
    let mut command = tokio::process::Command::new("cmd");
    command
        .args(["/D", "/S", "/C"])
        .raw_arg(quoted_command_line(entry));
    command
}

/// 非 Windows 平台不会走到这里，保留一份可编译的等价实现。
#[cfg(not(target_os = "windows"))]
fn cmd_script_command(entry: &Path) -> tokio::process::Command {
    let mut command = tokio::process::Command::new("cmd");
    command
        .args(["/D", "/S", "/C"])
        .arg(quoted_command_line(entry));
    command
}

/// Builds the process that runs an external plugin entry point.
///
/// Windows scripts need an explicit interpreter; on Unix the entry point is
/// executed directly (executable bit + shebang), with `.sh` routed through
/// `sh` as a portable fallback.
pub fn plugin_command(entry: &Path) -> tokio::process::Command {
    let extension = entry
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);

    let mut command = match (os(), extension.as_deref()) {
        (DesktopOs::Windows, Some("bat" | "cmd")) => cmd_script_command(entry),
        (DesktopOs::Windows, Some("ps1")) => {
            let mut command = tokio::process::Command::new("powershell");
            command
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(entry);
            command
        }
        (DesktopOs::MacOs | DesktopOs::Linux, Some("sh")) => {
            let mut command = tokio::process::Command::new("sh");
            command.arg(entry);
            command
        }
        _ => tokio::process::Command::new(entry),
    };

    configure_tokio_command(&mut command);
    command
}

/// Name-based preference for physical LAN adapters. This only covers naming
/// conventions; callers still add address-based rules (private range, subnet).
pub fn interface_name_score(name: &str) -> i32 {
    let name = name.to_lowercase();

    const VIRTUAL_MARKERS: &[&str] = &[
        "virtual",
        "vmware",
        "vbox",
        "virtualbox",
        "docker",
        "tun",
        "tap",
        "wireguard",
        "tailscale",
        "zerotier",
        "clash",
        "loopback",
    ];
    let platform_virtual: &[&str] = match os() {
        DesktopOs::Windows => &["hyper-v", "vethernet", "wsl", "host-only", "npcap"],
        DesktopOs::MacOs => &["bridge", "utun", "awdl", "llw", "ap1"],
        DesktopOs::Linux => &["veth", "br-", "virbr", "wg"],
        DesktopOs::Other => &[],
    };

    // Virtual names can also contain a physical marker (`vEthernet` contains
    // `Ethernet`), so reject them before awarding a physical-adapter score.
    if VIRTUAL_MARKERS.iter().any(|marker| name.contains(marker))
        || platform_virtual.iter().any(|marker| name.contains(marker))
    {
        return -40;
    }

    match os() {
        DesktopOs::Windows => {
            if name.contains("wlan")
                || name.contains("wi-fi")
                || name.contains("wifi")
                || name.contains("无线")
            {
                20
            } else if name.contains("ethernet") || name.contains("以太网") {
                12
            } else {
                0
            }
        }
        DesktopOs::MacOs => {
            if name.starts_with("en") {
                20
            } else if name.contains("eth") {
                12
            } else {
                0
            }
        }
        DesktopOs::Linux => {
            if name.starts_with("wl") {
                20
            } else if name.starts_with("en") || name.starts_with("eth") {
                12
            } else {
                0
            }
        }
        DesktopOs::Other => 0,
    }
}

/// SSDP needs address/port reuse on every platform. Unix additionally needs
/// `SO_REUSEPORT` to coexist with other UPnP servers; Windows does not expose
/// that option.
pub fn prepare_ssdp_socket(socket: &socket2::Socket) -> std::io::Result<()> {
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    {
        socket.set_reuse_port(true)?;
    }
    Ok(())
}

/// macOS convention: clicking the tray icon opens its menu. Windows and Linux
/// keep the menu on right click while left click restores the main window.
pub fn tray_menu_on_left_click() -> bool {
    matches!(os(), DesktopOs::MacOs)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    #[test]
    fn resolves_absolute_paths_without_spawning() {
        let exe = std::env::current_exe().unwrap();
        assert!(resolve_executable(&exe.to_string_lossy()));
        assert!(!resolve_executable("C:\\definitely-missing\\lumacast.exe"));
        assert!(!resolve_executable("   "));
    }

    #[test]
    fn ipc_endpoint_is_per_instance() {
        assert_ne!(player_ipc_endpoint("a"), player_ipc_endpoint("b"));
    }

    #[test]
    fn internal_players_are_windows_only_for_now() {
        #[cfg(target_os = "windows")]
        {
            assert!(supports_internal_players());
            assert!(support_error().is_none());
        }
        #[cfg(not(target_os = "windows"))]
        {
            assert!(!supports_internal_players());
            assert!(support_error().is_some());
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_plugin_scripts_use_an_interpreter() {
        let command = plugin_command(Path::new("run.ps1"));
        let command = command.as_std();
        assert_eq!(command.get_program(), OsStr::new("powershell"));
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args.iter().any(|arg| arg == "-File"));
        assert!(args.iter().any(|arg| arg == "run.ps1"));

        let command = plugin_command(Path::new("run.cmd"));
        assert_eq!(command.as_std().get_program(), OsStr::new("cmd"));
    }

    #[test]
    fn script_paths_are_quoted_for_cmd() {
        // 元字符必须留在引号内部，否则 cmd 会把 `&` 之后的部分当成另一条命令。
        assert_eq!(
            quoted_command_line(Path::new(r"C:\Program Files\a&b\run.cmd")),
            "\"C:\\Program Files\\a&b\\run.cmd\""
        );
        // 路径里的双引号按 cmd 规则成对转义。
        assert_eq!(quoted_command_line(Path::new("a\"b")), "\"a\"\"b\"");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn adapter_names_prefer_physical_lan_interfaces() {
        assert!(interface_name_score("WLAN") > interface_name_score("Ethernet"));
        assert!(interface_name_score("以太网") > 0);
        assert!(interface_name_score("vEthernet (WSL)") < 0);
        assert!(interface_name_score("Clash Tun") < 0);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn tray_click_keeps_the_windows_convention() {
        assert!(!tray_menu_on_left_click());
    }

    #[test]
    fn system_accent_color_is_a_valid_hex_or_absent() {
        // 注册表值因机器而异；只断言格式，不让测试依赖某台机器的设置。
        if let Some(color) = system_accent_color() {
            assert_eq!(color.len(), 7, "unexpected accent color: {color}");
            assert!(color.starts_with('#'));
            assert!(color[1..].chars().all(|c| c.is_ascii_hexdigit()));
        }
    }
}
