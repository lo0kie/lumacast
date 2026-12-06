//! 全局快捷键字符串的规范化与校验。
//!
//! 存储格式固定为“修饰键 + 一个主键”，例如 `Ctrl+Alt+L`。这里不依赖具体
//! 的全局快捷键插件，领域层只保证值有确定形状；真正的平台注册由基础设施
//! 适配器完成。

use crate::config;

const MODIFIERS: [(&str, &str); 8] = [
    ("CTRL", "Ctrl"),
    ("CONTROL", "Ctrl"),
    ("ALT", "Alt"),
    ("OPTION", "Alt"),
    ("SHIFT", "Shift"),
    ("SUPER", "Super"),
    ("CMD", "Super"),
    ("COMMAND", "Super"),
];

/// 返回规范化的快捷键；无效输入返回 `None`。
///
/// 至少需要一个修饰键：单键全局快捷键会抢占正常输入，不适合作为默认行为。
pub fn normalize(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.len() > config::MAX_SHORTCUT_LEN {
        return None;
    }

    let mut modifiers: Vec<&'static str> = Vec::with_capacity(4);
    let mut key: Option<String> = None;
    for raw in value.split('+') {
        let token = raw.trim();
        if token.is_empty() {
            return None;
        }
        let upper = token.to_ascii_uppercase();
        if let Some((_, canonical)) = MODIFIERS.iter().find(|(name, _)| *name == upper) {
            if key.is_some() || modifiers.contains(canonical) {
                return None;
            }
            modifiers.push(canonical);
            continue;
        }
        if key.is_some() {
            return None;
        }
        key = Some(normalize_key(&upper)?);
    }

    if modifiers.is_empty() {
        return None;
    }
    modifiers.sort_by_key(|modifier| modifier_order(modifier));
    Some(format!("{}+{}", modifiers.join("+"), key?))
}

fn modifier_order(modifier: &str) -> u8 {
    match modifier {
        "Ctrl" => 0,
        "Alt" => 1,
        "Shift" => 2,
        _ => 3,
    }
}

fn normalize_key(upper: &str) -> Option<String> {
    if upper.len() == 1 {
        let ch = upper.chars().next()?;
        if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
            return Some(upper.to_string());
        }
        if matches!(
            ch,
            '`' | '\\' | '[' | ']' | ',' | '=' | '-' | '.' | '\'' | ';' | '/'
        ) {
            return Some(upper.to_string());
        }
        return None;
    }

    if let Some(number) = upper.strip_prefix('F') {
        if let Ok(index) = number.parse::<u8>() {
            if (1..=24).contains(&index) {
                return Some(format!("F{index}"));
            }
        }
    }

    let named = match upper {
        "SPACE" => "Space",
        "TAB" => "Tab",
        "ENTER" => "Enter",
        "ESCAPE" | "ESC" => "Escape",
        "BACKSPACE" => "Backspace",
        "DELETE" => "Delete",
        "HOME" => "Home",
        "END" => "End",
        "PAGEUP" => "PageUp",
        "PAGEDOWN" => "PageDown",
        "INSERT" => "Insert",
        "UP" | "ARROWUP" => "Up",
        "DOWN" | "ARROWDOWN" => "Down",
        "LEFT" | "ARROWLEFT" => "Left",
        "RIGHT" | "ARROWRIGHT" => "Right",
        "NUMLOCK" => "NumLock",
        "CAPSLOCK" => "CapsLock",
        "SCROLLLOCK" => "ScrollLock",
        "PRINTSCREEN" => "PrintScreen",
        "PAUSE" | "PAUSEBREAK" => "Pause",
        "NUMPAD0" => "Numpad0",
        "NUMPAD1" => "Numpad1",
        "NUMPAD2" => "Numpad2",
        "NUMPAD3" => "Numpad3",
        "NUMPAD4" => "Numpad4",
        "NUMPAD5" => "Numpad5",
        "NUMPAD6" => "Numpad6",
        "NUMPAD7" => "Numpad7",
        "NUMPAD8" => "Numpad8",
        "NUMPAD9" => "Numpad9",
        "NUMPADADD" | "NUMPADPLUS" => "NumpadAdd",
        "NUMPADDECIMAL" => "NumpadDecimal",
        "NUMPADDIVIDE" => "NumpadDivide",
        "NUMPADENTER" => "NumpadEnter",
        "NUMPADEQUAL" => "NumpadEqual",
        "NUMPADMULTIPLY" => "NumpadMultiply",
        "NUMPADSUBTRACT" => "NumpadSubtract",
        "MEDIAPLAY" => "MediaPlay",
        "MEDIAPAUSE" => "MediaPause",
        "MEDIAPLAYPAUSE" => "MediaPlayPause",
        "MEDIASTOP" => "MediaStop",
        "MEDIATRACKNEXT" => "MediaTrackNext",
        "MEDIATRACKPREV" | "MEDIATRACKPREVIOUS" => "MediaTrackPrevious",
        _ => return None,
    };
    Some(named.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTRACT: &str = include_str!("../../../src/contracts/shortcut.ts");

    #[test]
    fn shortcut_names_match_frontend_contract() {
        for name in [
            "CTRL", "CONTROL", "ALT", "OPTION", "SHIFT", "SUPER", "CMD", "COMMAND", "Ctrl", "Alt",
            "Shift", "Super",
        ] {
            assert!(
                CONTRACT.contains(name),
                "shortcut.ts is missing modifier name: {name}"
            );
        }
    }

    #[test]
    fn normalizes_modifier_order_and_case() {
        assert_eq!(normalize("shift+ctrl+l"), Some("Ctrl+Shift+L".to_string()));
        assert_eq!(
            normalize(" ALT + ctrl + f5 "),
            Some("Ctrl+Alt+F5".to_string())
        );
        assert_eq!(normalize("Ctrl+F01"), Some("Ctrl+F1".to_string()));
    }

    #[test]
    fn rejects_incomplete_or_ambiguous_values() {
        assert_eq!(normalize(""), None);
        assert_eq!(normalize("L"), None);
        assert_eq!(normalize("Ctrl"), None);
        assert_eq!(normalize("Ctrl+L+Alt"), None);
        assert_eq!(normalize("Ctrl+L+K"), None);
        assert_eq!(normalize("Ctrl++L"), None);
    }

    #[test]
    fn accepts_named_and_punctuation_keys() {
        assert_eq!(normalize("Ctrl+Space"), Some("Ctrl+Space".to_string()));
        assert_eq!(normalize("Ctrl+ArrowUp"), Some("Ctrl+Up".to_string()));
        assert_eq!(normalize("Ctrl+/"), Some("Ctrl+/".to_string()));
    }
}
