use std::sync::{Mutex, MutexGuard};

/// 取一把被 poison 的锁时恢复内部数据，而不是把整条协议路径打成 panic。
///
/// 这里被保护的都只是普通状态（时间戳、已打开页面列表、限流表），
/// 即使持锁线程 panic 也不会留下半更新的不变量，恢复后行为与正常加锁一致。
pub fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn xml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn format_dlna_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00:00".to_string();
    }
    let total = seconds.floor() as u64;
    format!(
        "{}:{:02}:{:02}",
        total / 3600,
        (total % 3600) / 60,
        total % 60
    )
}

pub fn parse_time(value: &str) -> Option<f64> {
    let mut value = value.trim();
    let negative = if let Some(rest) = value.strip_prefix('+') {
        value = rest.trim();
        false
    } else if let Some(rest) = value.strip_prefix('-') {
        value = rest.trim();
        true
    } else {
        false
    };
    let parts: Vec<&str> = value.split(':').collect();
    let parsed = match parts.as_slice() {
        [hours, minutes, seconds] => {
            let hours: f64 = hours.parse().ok()?;
            let minutes: f64 = minutes.parse().ok()?;
            let seconds: f64 = seconds.parse().ok()?;
            Some(hours * 3600.0 + minutes * 60.0 + seconds)
        }
        [minutes, seconds] => {
            let minutes: f64 = minutes.parse().ok()?;
            let seconds: f64 = seconds.parse().ok()?;
            Some(minutes * 60.0 + seconds)
        }
        [seconds] => seconds.parse().ok(),
        _ => None,
    }?;
    Some(if negative { -parsed } else { parsed })
}

pub fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_xml_special_characters() {
        assert_eq!(
            xml_escape("a&b<c>\"d\"'e'"),
            "a&amp;b&lt;c&gt;&quot;d&quot;&apos;e&apos;"
        );
    }

    #[test]
    fn formats_dlna_time() {
        assert_eq!(format_dlna_time(0.0), "0:00:00");
        assert_eq!(format_dlna_time(3661.9), "1:01:01");
        assert_eq!(format_dlna_time(-5.0), "0:00:00");
        assert_eq!(format_dlna_time(f64::NAN), "0:00:00");
    }

    #[test]
    fn parses_dlna_time() {
        assert_eq!(parse_time("1:02:03"), Some(3723.0));
        assert_eq!(parse_time("02:03"), Some(123.0));
        assert_eq!(parse_time("42"), Some(42.0));
        assert_eq!(parse_time("not-a-time"), None);
        assert_eq!(parse_time("1:2:3:4"), None);
    }

    #[test]
    fn parses_boolean_values() {
        for value in ["1", "true", "YES", " on "] {
            assert!(parse_bool(value), "{value}");
        }
        for value in ["0", "false", "no", "off", ""] {
            assert!(!parse_bool(value), "{value}");
        }
    }
}
