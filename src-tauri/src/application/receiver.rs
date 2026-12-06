use serde::{Deserialize, Serialize};

use crate::domain::MediaSession;

/// 浏览器接收页的状态视图。
///
/// 刻意只暴露接收页需要的字段：设置、播放器路径等敏感信息不离开桌面端。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiverStatus {
    pub name: String,
    pub running: bool,
    pub session: MediaSession,
    /// Whether the adapter that owns the session uses the browser transport.
    /// The page reports progress only in that case.
    pub browser: bool,
    pub volume: u8,
    pub muted: bool,
}

/// 浏览器回报的播放进度。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressReport {
    pub position_secs: f64,
    pub duration_secs: Option<f64>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// 前后端契约的唯一 TS 定义；这里把它当作断言来源。
    const CONTRACT: &str = include_str!("../../../src/contracts/receiver.ts");

    /// 契约里声明的字段名必须真的出现在序列化结果中。
    #[test]
    fn receiver_status_matches_shared_contract() {
        let value = serde_json::to_value(ReceiverStatus {
            name: "LumaCast".to_string(),
            running: true,
            session: MediaSession::default(),
            browser: true,
            volume: 80,
            muted: false,
        })
        .unwrap();

        for field in ["name", "running", "session", "browser", "volume", "muted"] {
            assert!(
                value.get(field).is_some(),
                "契约字段 {field} 未出现在 ReceiverStatus 中"
            );
        }

        // 嵌套会话字段同样要真的出现在序列化结果里。
        let session = value.get("session").unwrap();
        for field in [
            "uri",
            "title",
            "metadata",
            "durationSecs",
            "positionSecs",
            "state",
            "speed",
            "updatedAt",
            "target",
        ] {
            assert!(
                session.get(field).is_some(),
                "契约会话字段 {field} 未出现在 MediaSession 序列化结果中"
            );
        }

        // 契约有明确约定的字段名，Rust 侧不能改名。
        for field in ["name", "session", "browser", "volume", "muted", "running"] {
            assert!(
                CONTRACT.contains(field),
                "src/contracts/receiver.ts 缺少字段 {field}"
            );
        }
    }

    #[test]
    fn progress_report_accepts_camel_case_payload() {
        let report: ProgressReport = serde_json::from_value(json!({
            "positionSecs": 12.5,
            "durationSecs": 100.0
        }))
        .unwrap();
        assert_eq!(report.position_secs, 12.5);
        assert_eq!(report.duration_secs, Some(100.0));

        // duration 允许缺省，对应 TS 的 `number | null`。
        let report: ProgressReport =
            serde_json::from_value(json!({ "positionSecs": 1.0 })).unwrap();
        assert_eq!(report.duration_secs, None);
    }

    #[test]
    fn contract_declares_the_fields_the_page_consumes() {
        // 接收页只读这些字段；契约文件是它们的唯一定义处。
        for field in [
            "uri",
            "title",
            "metadata",
            "durationSecs",
            "positionSecs",
            "state",
            "speed",
            "updatedAt",
            "target",
        ] {
            assert!(
                CONTRACT.contains(field),
                "src/contracts/receiver.ts 缺少会话字段 {field}"
            );
        }
    }
}
