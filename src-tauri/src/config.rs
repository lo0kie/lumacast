pub const APP_NAME: &str = "LumaCast";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// 主窗口标签；picker 等辅助窗口标签见 interfaces::window。
pub const MAIN_WINDOW_LABEL: &str = "main";
pub const DB_URL: &str = "sqlite:lumacast.db";
/// 日志导出的默认文件名（设置页「导出日志」另存为对话框）。
pub const LOG_EXPORT_FILE_NAME: &str = "lumacast-logs.txt";
/// UDN (UUID) 前缀，与前端 contracts/config.ts 的 `device.udnPrefix` 一致。
pub const UDN_PREFIX: &str = "uuid:";

pub const DEFAULT_HTTP_PORT: u16 = 38080;
#[cfg(not(lumacast_lite))]
pub const DEFAULT_MPV_PATH: &str = "mpv";
#[cfg(not(lumacast_lite))]
pub const BUILTIN_MPV_DISPLAY_NAME: &str = "MPV";
pub const BUILTIN_BROWSER_DISPLAY_NAME: &str = "浏览器接收";
/// 内置播放器 adapter id（镜像前端 contracts/player.ts 的 BUILTIN_ADAPTER_IDS）。
#[cfg(not(lumacast_lite))]
pub const BUILTIN_MPV_ADAPTER_ID: &str = "builtin:mpv";
pub const BUILTIN_BROWSER_ADAPTER_ID: &str = "builtin:browser";
/// 插件播放器 adapter id 前缀（镜像前端 contracts/player.ts 的 PLUGIN_ADAPTER_PREFIX）。
pub const PLUGIN_ADAPTER_PREFIX: &str = "plugin:";
pub const MAX_PLAYERS: usize = 8;
pub const DEFAULT_FRIENDLY_NAME: &str = "LumaCast";
pub const MAX_FRIENDLY_NAME_LEN: usize = 64;
pub const DEFAULT_VOLUME: u8 = 80;
pub const MAX_VOLUME: u8 = 100;
pub const MIN_PLAYBACK_SPEED: f64 = 0.1;
pub const MAX_PLAYBACK_SPEED: f64 = 4.0;
pub const STATUS_POSITION_EPSILON_SECS: f64 = 0.75;
pub const MOCK_MEDIA_DURATION_SECS: f64 = 600.0;
pub const MPV_START_ATTEMPTS: u32 = 60;
pub const MPV_CONNECT_INTERVAL_MS: u64 = 100;
pub const MPV_COMMAND_TIMEOUT_SECS: u64 = 4;
#[cfg(not(lumacast_lite))]
pub const BUNDLED_MPV_DIR: &str = "mpv";
pub const VLC_START_ATTEMPTS: u32 = 60;
pub const VLC_CONNECT_INTERVAL_MS: u64 = 100;
pub const VLC_HTTP_TIMEOUT_SECS: u64 = 3;
/// VLC 进程启动失败重试次数（与就绪轮询的 VLC_START_ATTEMPTS 语义不同）。
pub const VLC_SPAWN_RETRIES: usize = 2;
pub const VLC_HTTP_HOST: &str = LOOPBACK_HOST;
pub const VLC_STATUS_PATH: &str = "/requests/status.json";

/// SSDP 与 HTTP SERVER 头共用的 UPnP 版本标识。
pub const UPNP_VERSION: &str = "UPnP/1.0";
pub const DEVICE_TYPE: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
pub const AVT_SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:AVTransport:1";
pub const RCS_SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:RenderingControl:1";
pub const CM_SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:ConnectionManager:1";

/// DLNA 服务短名，用于 SOAP action 路由与 GENA 事件订阅键。
pub const SERVICE_AV_TRANSPORT: &str = "AVTransport";
pub const SERVICE_RENDERING_CONTROL: &str = "RenderingControl";
pub const SERVICE_CONNECTION_MANAGER: &str = "ConnectionManager";
/// SCPD XML 根元素的 namespace（镜像 infrastructure/dlna/scpd.rs）。
pub const SCPD_NAMESPACE: &str = "urn:schemas-upnp-org:service-1-0";

// DLNA 服务 ID 与 description.xml 中声明的 SCPD / control / event 路径。
pub const AVT_SERVICE_ID: &str = "urn:upnp-org:serviceId:AVTransport";
pub const RCS_SERVICE_ID: &str = "urn:upnp-org:serviceId:RenderingControl";
pub const CM_SERVICE_ID: &str = "urn:upnp-org:serviceId:ConnectionManager";

pub const DESCRIPTION_PATH: &str = "/description.xml";
pub const AV_TRANSPORT_SCPD_PATH: &str = "/scpd/AVTransport.xml";
pub const RENDERING_CONTROL_SCPD_PATH: &str = "/scpd/RenderingControl.xml";
pub const CONNECTION_MANAGER_SCPD_PATH: &str = "/scpd/ConnectionManager.xml";
pub const CONTROL_PATH: &str = "/control/{service}";
pub const EVENT_PATH: &str = "/event/{service}";

// description.xml 的每条服务记录仍用具体路径；与上面的模板值共用同一份字面量。
pub const AVT_SCPD_PATH: &str = AV_TRANSPORT_SCPD_PATH;
pub const AVT_CONTROL_PATH: &str = "/control/AVTransport";
pub const AVT_EVENT_PATH: &str = "/event/AVTransport";
pub const RCS_SCPD_PATH: &str = RENDERING_CONTROL_SCPD_PATH;
pub const RCS_CONTROL_PATH: &str = "/control/RenderingControl";
pub const RCS_EVENT_PATH: &str = "/event/RenderingControl";
pub const CM_SCPD_PATH: &str = CONNECTION_MANAGER_SCPD_PATH;
pub const CM_CONTROL_PATH: &str = "/control/ConnectionManager";
pub const CM_EVENT_PATH: &str = "/event/ConnectionManager";

pub const REPOSITORY_URL: &str = "https://github.com/lo0kie/lumacast";

pub const SSDP_MULTICAST: &str = "239.255.255.250";
pub const SSDP_PORT: u16 = 1900;
/// 通告的有效期。控制端在这段时间内认这台设备；取值比通告周期略长即可。
pub const SSDP_MAX_AGE_SECS: u32 = 90;
/// 通告周期。只监听 NOTIFY、不发 M-SEARCH 的 App 要等到下一轮才能看到设备，
/// 所以不能像 900 秒那样长；又要远小于 `SSDP_MAX_AGE_SECS`，避免缓存提前过期。
pub const SSDP_NOTIFY_INTERVAL_SECS: u64 = 15;
/// 启动时连续通告的轮数，配合 `SSDP_ALIVE_BURST_GAP_MS` 对抗首包丢失。
pub const SSDP_ALIVE_BURST: u32 = 3;
pub const SSDP_ALIVE_BURST_GAP_MS: u64 = 200;
/// 组播 TTL。UPnP 规定为 4：足够穿过常见的 AP / 交换机，又不会外溢。
pub const SSDP_MULTICAST_TTL: u32 = 4;
pub const MONITOR_INTERVAL_MS: u64 = 750;
pub const GENA_NOTIFY_INTERVAL_SECS: u64 = 1;
pub const GENA_NOTIFY_TIMEOUT_SECS: u64 = 5;
pub const GENA_DEFAULT_TIMEOUT_SECS: u64 = 1800;
pub const GENA_MIN_TIMEOUT_SECS: u64 = 60;
pub const GENA_MAX_TIMEOUT_SECS: u64 = 86_400;
/// Hard cap on concurrent GENA subscriptions. Control points normally keep a
/// handful; the cap stops a LAN peer from growing the map without bound.
pub const GENA_MAX_SUBSCRIBERS: usize = 64;

pub const RECEIVER_MEDIA_PATH: &str = "/receiver/media";
// 浏览器接收页与 JSON API 路由（与 contracts/config.ts 的 receiver 段一致）。
pub const RECEIVER_PAGE_PATH: &str = "/receiver";
pub const RECEIVER_HTML_PATH: &str = "/receiver.html";
pub const RECEIVER_JS_PATH: &str = "/receiver.js";
pub const RECEIVER_HLS_JS_PATH: &str = "/receiver-hls.js";
pub const API_STATUS_PATH: &str = "/api/status";
pub const API_TRANSPORT_PATH: &str = "/api/transport";
pub const API_PROGRESS_PATH: &str = "/api/progress";
/// 接收页关闭时发来的信标，用来立即收回“接收页仍在播放”的判断。
pub const API_RECEIVER_LEAVE_PATH: &str = "/api/receiver/leave";
/// 接收页心跳的有效期。页面每秒轮询一次；后台标签页的定时器可能被浏览器
/// 节流到每分钟一次，窗口必须覆盖这种节流。正常关闭会立刻发送 leave，
/// 因此这里的超时只兜底崩溃或被系统杀掉的页面。
pub const RECEIVER_PRESENCE_TTL_SECS: u64 = 90;
/// 本机回环地址，供接收页 URL、媒体中继与 VLC HTTP 控制端点共用。
pub const LOOPBACK_HOST: &str = "127.0.0.1";
/// 前端从未报告 ready 时显示主窗口的兜底延迟。
pub const FRONTEND_READY_FALLBACK_SECS: u64 = 3;
/// Tokenized relay used when a player cannot or should not fetch the source
/// URI directly. Only the current session is served.
pub const PLAYER_STREAM_PATH: &str = "/player/stream";
pub const RECEIVER_STREAM_BUFFER_BYTES: usize = 64 * 1024;
pub const RECEIVER_MEDIA_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "webm", "ogv", "mov", "mkv", "avi", "mpg", "mpeg", "ts", "m2ts", "flv", "wmv",
    "mp3", "m4a", "aac", "flac", "wav", "ogg", "oga", "opus", "m3u8", "m3u",
];

pub const SSDP_MSEARCH_MAX_DELAY_MS: u64 = 500;
pub const SSDP_MSEARCH_MAX_CONCURRENCY: usize = 16;
pub const SSDP_MSEARCH_MIN_INTERVAL_MS: u64 = 100;
pub const SSDP_MSEARCH_MAX_TRACKED_SOURCES: usize = 1024;
pub const SSDP_BUFFER_SIZE: usize = 4096;

pub const TRAY_ID: &str = "lumacast-tray";
/// 唤出主窗口的默认全局快捷键。用户可在设置中修改；与托盘、单实例一起
/// 构成三条“回到窗口”的入口。开了“启动时最小化”后，窗口只能靠这些入口找回来。
pub const DEFAULT_SHOW_SHORTCUT: &str = "Ctrl+Alt+L";
/// 快捷键字符串的最大长度，避免异常输入写进配置。
pub const MAX_SHORTCUT_LEN: usize = 64;
/// 托盘菜单、窗口标题等系统集成文案的默认语言。
pub const DEFAULT_UI_LOCALE: &str = "zh-CN";

pub const STATUS_EVENT: &str = "lumacast://status";
/// Emitted whenever the "a cast is waiting for a target" flag is published.
/// The picker presenter decides whether a window needs to open or close.
pub const CAST_PROMPT_EVENT: &str = "lumacast://cast-prompt";

pub const PLUGIN_DIR_NAME: &str = "plugins";
pub const PLUGIN_MANIFEST_FILE: &str = "plugin.json";
pub const PLUGIN_STATE_FILE: &str = "plugins.json";
pub const PLUGIN_API_VERSION: u32 = 1;
pub const PLUGIN_MAX_COUNT: usize = 64;
pub const PLUGIN_MAX_EVENT_TASKS: usize = 8;
pub const PLUGIN_DEFAULT_TIMEOUT_MS: u64 = 5_000;
pub const PLUGIN_MIN_TIMEOUT_MS: u64 = 500;
pub const PLUGIN_MAX_TIMEOUT_MS: u64 = 60_000;
pub const PLUGIN_MAX_ARGS: usize = 32;
/// 单条插件播放器请求的控制超时。
pub const PLUGIN_PLAYER_TIMEOUT_SECS: u64 = 10;
/// 每个插件排队等待执行的事件上限；超出后丢弃新事件。
pub const PLUGIN_MAX_PENDING: usize = 32;
/// 单次插件运行保留的 stdout/stderr 末尾字节数。
pub const PLUGIN_MAX_LOG_BYTES: usize = 8 * 1024;
/// 导入插件时允许的最大文件数与总字节数。
pub const PLUGIN_IMPORT_MAX_FILES: usize = 256;
pub const PLUGIN_IMPORT_MAX_BYTES: u64 = 16 * 1024 * 1024;

pub const SINK_PROTOCOL_INFO: &str = concat!(
    "http-get:*:video/mp4:*,",
    "http-get:*:video/x-matroska:*,",
    "http-get:*:video/x-msvideo:*,",
    "http-get:*:video/x-ms-wmv:*,",
    "http-get:*:video/mpeg:*,",
    "http-get:*:video/mp2t:*,",
    "http-get:*:video/quicktime:*,",
    "http-get:*:video/webm:*,",
    "http-get:*:video/x-flv:*,",
    "http-get:*:application/vnd.apple.mpegurl:*,",
    "http-get:*:application/x-mpegURL:*,",
    "http-get:*:audio/mpeg:*,",
    "http-get:*:audio/mp4:*,",
    "http-get:*:audio/flac:*,",
    "http-get:*:audio/wav:*,",
    "http-get:*:image/jpeg:*,",
    "http-get:*:image/png:*"
);

#[cfg(test)]
mod tests {
    const CONTRACT: &str = include_str!("../../src/contracts/config.ts");
    const PLAYER_CONTRACT: &str = include_str!("../../src/contracts/player.ts");

    #[test]
    fn config_matches_frontend_contract() {
        for value in [
            "LumaCast",
            "38080",
            "sqlite:lumacast.db",
            "Ctrl+Alt+L",
            "lumacast://status",
            "lumacast://cast-prompt",
        ] {
            assert!(
                CONTRACT.contains(value),
                "contracts/config.ts 缺少契约值 {value}"
            );
        }
        assert!(
            PLAYER_CONTRACT.contains("builtin:mpv"),
            "contracts/player.ts 缺少内置 mpv adapter"
        );
    }
}
