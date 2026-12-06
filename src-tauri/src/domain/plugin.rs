use serde::{Deserialize, Serialize};

use super::PlayerTransport;

/// Transport declared by a plugin manifest/player draft.
///
/// It lives in the domain layer because both the application DTOs and the
/// plugin-file infrastructure use it; keeping it here avoids an application →
/// infrastructure dependency. The four wire literals mirror
/// `src/contracts/player.ts` (`PLUGIN_TRANSPORTS`) and are asserted by the
/// round-trip test below.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ManifestTransport {
    /// A plugin process speaking the player protocol (default).
    #[default]
    Plugin,
    MpvIpc,
    VlcHttp,
    Launch,
}

/// The only place the manifest transport literals exist. Serde, `as_str`,
/// `parse` and the `TryFrom`/`From` impls all read this table, so a new
/// transport is one row plus one variant. `src/contracts/player.ts`
/// (`PLUGIN_TRANSPORTS`) mirrors these names and is asserted below.
const TRANSPORT_WIRE: [(ManifestTransport, &str); 4] = [
    (ManifestTransport::Plugin, "plugin"),
    (ManifestTransport::MpvIpc, "mpv_ipc"),
    (ManifestTransport::VlcHttp, "vlc_http"),
    (ManifestTransport::Launch, "launch"),
];

impl ManifestTransport {
    /// The manifest literal for this transport.
    pub fn as_str(self) -> &'static str {
        TRANSPORT_WIRE
            .iter()
            .find_map(|(transport, wire)| (*transport == self).then_some(*wire))
            .expect("every ManifestTransport has a wire name")
    }

    /// Parses a manifest literal, keeping the message shown to plugin authors.
    pub fn parse(value: &str) -> Result<Self, String> {
        TRANSPORT_WIRE
            .iter()
            .find_map(|(transport, wire)| (*wire == value).then_some(*transport))
            .ok_or_else(|| format!("未知的传输方式：{value}"))
    }
}

impl Serialize for ManifestTransport {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ManifestTransport {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(value.trim()).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<&str> for ManifestTransport {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<ManifestTransport> for &'static str {
    fn from(transport: ManifestTransport) -> Self {
        transport.as_str()
    }
}

impl From<ManifestTransport> for PlayerTransport {
    fn from(transport: ManifestTransport) -> Self {
        // The transport semantics of a manifest player map onto the runtime
        // transport one-to-one; the names above are a separate concern.
        match transport {
            ManifestTransport::Plugin => Self::Plugin,
            ManifestTransport::MpvIpc => Self::MpvIpc,
            ManifestTransport::VlcHttp => Self::VlcHttp,
            ManifestTransport::Launch => Self::Launch,
        }
    }
}

/// Events that external plugins can subscribe to via `plugin.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginEventKind {
    PlaybackStarted,
    PlaybackPaused,
    PlaybackResumed,
    PlaybackStopped,
    VolumeChanged,
    DeviceStarted,
    DeviceStopped,
}

/// One row per event: kind, wire name, form description, author hint.
///
/// This is the only list of events. `ALL`, `as_str`, `from_name`,
/// `description` and `hint` are derived from it, so a new event is one row
/// plus one variant. The names mirror `src/contracts/plugin.ts`
/// (`PLUGIN_EVENT_KINDS`) and are asserted by the test at the bottom.
const EVENT_WIRE: [(PluginEventKind, &str, &str, &str); 7] = [
    (
        PluginEventKind::PlaybackStarted,
        "playback.started",
        "选定播放方式，或投屏切换到新的媒体时触发",
        "适合记录播放历史、发送通知、开始外部联动",
    ),
    (
        PluginEventKind::PlaybackPaused,
        "playback.paused",
        "播放中变为暂停时触发",
        "适合暂停联动设备或记录观看进度",
    ),
    (
        PluginEventKind::PlaybackResumed,
        "playback.resumed",
        "从暂停或停止恢复播放时触发",
        "适合恢复联动设备",
    ),
    (
        PluginEventKind::PlaybackStopped,
        "playback.stopped",
        "停止播放或回到无媒体状态时触发",
        "适合收尾：关闭联动、写日志、上报统计",
    ),
    (
        PluginEventKind::VolumeChanged,
        "volume.changed",
        "音量或静音状态变化时触发",
        "收到新的音量与静音值，适合同步外部音量",
    ),
    (
        PluginEventKind::DeviceStarted,
        "device.started",
        "DLNA 设备服务启动时触发",
        "适合在应用开始服务时初始化资源",
    ),
    (
        PluginEventKind::DeviceStopped,
        "device.stopped",
        "DLNA 设备服务停止时触发",
        "适合释放资源、通知外部系统设备离线",
    ),
];

impl PluginEventKind {
    pub const ALL: [Self; 7] = event_kinds();

    /// The row for this kind; the table is exhaustive, so a missing row is a
    /// programming error rather than a runtime case.
    fn row(self) -> &'static (Self, &'static str, &'static str, &'static str) {
        EVENT_WIRE
            .iter()
            .find(|(kind, ..)| *kind == self)
            .expect("every PluginEventKind has an EVENT_WIRE row")
    }

    pub fn as_str(self) -> &'static str {
        self.row().1
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.trim();
        EVENT_WIRE
            .iter()
            .find_map(|(kind, wire, ..)| (*wire == name).then_some(*kind))
    }

    /// When the app fires this event, shown in the plugin form.
    pub fn description(self) -> &'static str {
        self.row().2
    }

    /// What a plugin author usually does with this event.
    pub fn hint(self) -> &'static str {
        self.row().3
    }
}

/// `ALL` is derived from `EVENT_WIRE` so the two cannot drift apart.
const fn event_kinds() -> [PluginEventKind; 7] {
    let mut kinds = [PluginEventKind::PlaybackStarted; 7];
    let mut index = 0;
    while index < EVENT_WIRE.len() {
        kinds[index] = EVENT_WIRE[index].0;
        index += 1;
    }
    kinds
}

/// Public description of an installed plugin, returned to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub api_version: u32,
    pub events: Vec<String>,
    /// Display names of the players this plugin declares.
    #[serde(default)]
    pub players: Vec<String>,
    pub enabled: bool,
    /// The manifest could not be loaded or validated. Enabling is unavailable
    /// until the file is fixed.
    #[serde(default)]
    pub validation_error: Option<String>,
    /// The last event run failed. This does not make the plugin unmanageable:
    /// the user can still enable or disable it.
    #[serde(default)]
    pub last_run_error: Option<String>,
    /// The user confirmed that this plugin's code may run. New plugins start
    /// untrusted; enabling them asks for confirmation first. Plugins that were
    /// already enabled before trust state existed are treated as trusted.
    #[serde(default)]
    pub trusted: bool,
    /// Details of the most recent run: outcome, duration, exit code and the
    /// tail of stdout/stderr. In-memory only; a restart starts fresh.
    /// Serialized as `null` when absent so the frontend type stays `| null`.
    #[serde(default)]
    pub last_run: Option<PluginRunInfo>,
}

/// One event-plugin execution, surfaced in the plugin card and test dialog.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRunInfo {
    /// RFC 3339 timestamp of when the run finished.
    pub at: String,
    /// Event name, or `test` for a manual test run.
    pub event: String,
    pub duration_ms: u64,
    pub ok: bool,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub timed_out: bool,
    #[serde(default)]
    pub error: Option<String>,
    /// Tail of the process output, capped by `PLUGIN_MAX_LOG_BYTES`.
    #[serde(default)]
    pub stdout: String,
    #[serde(default)]
    pub stderr: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The event names are part of the plugin contract in `src/contracts/plugin.ts`.
    const CONTRACT: &str = include_str!("../../../src/contracts/plugin.ts");
    /// Transport wire names live in `src/contracts/player.ts`.
    const PLAYER_CONTRACT: &str = include_str!("../../../src/contracts/player.ts");

    #[test]
    fn event_names_match_contract() {
        for kind in PluginEventKind::ALL {
            let name = kind.as_str();
            assert!(
                CONTRACT.contains(name),
                "event name {name} missing from plugin.ts"
            );
        }
    }

    /// The table is the single list of events: no kind may be missing a row,
    /// and no row may be duplicated.
    #[test]
    fn event_table_covers_every_kind() {
        for kind in PluginEventKind::ALL {
            let rows = EVENT_WIRE.iter().filter(|(row, ..)| *row == kind).count();
            assert_eq!(rows, 1, "EVENT_WIRE must list {kind:?} exactly once");
            assert!(!kind.description().is_empty());
            assert!(!kind.hint().is_empty());
        }
    }

    #[test]
    fn event_names_round_trip() {
        for kind in PluginEventKind::ALL {
            assert_eq!(PluginEventKind::from_name(kind.as_str()), Some(kind));
        }
        assert_eq!(
            PluginEventKind::from_name(" playback.started "),
            Some(PluginEventKind::PlaybackStarted)
        );
        assert_eq!(PluginEventKind::from_name("unknown"), None);
    }

    #[test]
    fn manifest_transport_names_match_contract() {
        for (transport, name) in TRANSPORT_WIRE {
            assert!(
                PLAYER_CONTRACT.contains(name),
                "transport name {name} missing from player.ts"
            );
            assert_eq!(transport.as_str(), name);
            let wire: &'static str = ManifestTransport::try_from(name).unwrap().into();
            assert_eq!(wire, name);
            assert_eq!(ManifestTransport::parse(name), Ok(transport));
        }
        assert_eq!(
            ManifestTransport::try_from("carrier-pigeon").unwrap_err(),
            "未知的传输方式：carrier-pigeon"
        );
    }
}
