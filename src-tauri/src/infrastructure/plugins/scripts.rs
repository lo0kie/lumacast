//! Ids and starter scripts for newly created plugins.

#[allow(unused_imports)]
use super::*;

pub(super) fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    id.len() <= 64
        && first.is_ascii_alphanumeric()
        && chars.all(|value| value.is_ascii_alphanumeric() || matches!(value, '.' | '_' | '-'))
}

/// Turns a display name into a valid id fragment: lowercase ASCII letters and
/// digits, with non-ASCII (e.g. Chinese) characters dropped. Falls back to
/// `fallback` when nothing usable is left.
pub(super) fn slug(name: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    let trimmed: String = out.chars().take(48).collect();
    let trimmed = trimmed.trim_end_matches('-').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

/// Four random alphanumeric characters, enough to keep auto-generated ids
/// apart without making them unreadable.
pub(super) fn short_suffix() -> String {
    (0..4).map(|_| fastrand::alphanumeric()).collect()
}

pub(super) fn script_extension() -> &'static str {
    match crate::platform::os() {
        crate::platform::DesktopOs::Windows => "ps1",
        _ => "sh",
    }
}

/// A starting event entry point: reads the JSON payload and appends it to a
/// log, which is enough to see the plugin fire without any setup.
pub(super) fn event_script_template() -> &'static str {
    match crate::platform::os() {
        crate::platform::DesktopOs::Windows => {
            "$payload = [Console]::In.ReadToEnd()\n\
             Add-Content -LiteralPath (Join-Path $PSScriptRoot 'events.log') -Value $payload -Encoding UTF8\n"
        }
        _ => "#!/bin/sh\ncat >> \"$(dirname \"$0\")/events.log\"\n",
    }
}

/// A starting player entry point. The protocol is line-oriented JSON on
/// stdin/stdout; this stub answers every request with an error so the shape is
/// visible without pretending to play anything.
pub(super) fn player_script_template(name: &str) -> String {
    let title = name.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "# {title}: speaks the LumaCast player protocol on stdin/stdout.\n\
         # Replace the error below with real playback; see docs/PLUGINS.md.\n\
         #\n\
         # Request:  {{\"id\":1,\"command\":\"load\",\"uri\":\"...\"}}\n\
         # Response: {{\"id\":1,\"ok\":false,\"error\":\"not implemented\"}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ids() {
        assert!(valid_id("com.example.plugin"));
        assert!(valid_id("plugin_1"));
        assert!(!valid_id(""));
        assert!(!valid_id(".hidden"));
        assert!(!valid_id("has space"));
        assert!(!valid_id("path/escape"));
        assert!(!valid_id(&"a".repeat(65)));
    }
}
