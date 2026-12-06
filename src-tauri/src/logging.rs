use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;

use crate::config;
use crate::platform;

static GUARD: Mutex<Option<WorkerGuard>> = Mutex::new(None);
static FILE_LOG: OnceLock<bool> = OnceLock::new();

/// 开发构建输出到 stderr 并保留 debug；生产构建落到日志文件，只保留
/// info 以上的生命周期与 warn/error。`RUST_LOG` 始终可以覆盖默认级别。
pub fn init() {
    install_panic_hook();

    let default_filter = if cfg!(debug_assertions) {
        "lumacast=debug,lumacast_lib=debug"
    } else {
        "lumacast=info,lumacast_lib=info"
    };
    let mut filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));
    // 系统字体目录里可能有个别损坏或非标准的字体文件，fontdb 会逐条打 WARN；
    // 枚举字体只是列个名字，跳过这些文件不影响结果，压到 error 避免刷屏。
    filter = filter.add_directive("fontdb=error".parse().expect("valid directive"));

    if cfg!(debug_assertions) {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(true)
            .try_init();
        return;
    }

    let directory = platform::log_directory();
    if std::fs::create_dir_all(&directory).is_ok() {
        if let Ok(appender) = std::panic::catch_unwind(|| {
            tracing_appender::rolling::daily(&directory, log_file_prefix())
        }) {
            let (writer, guard) = tracing_appender::non_blocking(appender);
            if tracing_subscriber::fmt()
                .with_env_filter(filter.clone())
                .with_writer(writer)
                .with_ansi(false)
                .with_target(true)
                .try_init()
                .is_ok()
            {
                *GUARD
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(guard);
                let _ = FILE_LOG.set(true);
                return;
            }
        }
    }

    // 日志目录不可用时只保留进程内日志，不向 Windows 子系统进程的不可见
    // stdout 写东西，也不谎称文件日志已经启用。
    let _ = FILE_LOG.set(false);
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_ansi(false)
        .try_init();
}

/// 进程退出前丢掉写线程，把队列里剩余的日志刷到磁盘。
pub fn shutdown() {
    let guard = GUARD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    drop(guard);
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("unhandled panic: {info}");
        default_hook(info);
    }));
}

pub fn description() -> String {
    if cfg!(debug_assertions) {
        "stderr".to_string()
    } else if FILE_LOG.get().copied().unwrap_or(false) {
        format!("{} (daily rolling)", platform::log_directory().display())
    } else {
        "unavailable (log directory is not writable)".to_string()
    }
}

/// rolling::daily 生成的文件名前缀：`<appname lowercase>.log`，
/// 完整文件名形如 `lumacast.log.2026-12-06`。
pub fn log_file_prefix() -> String {
    format!("{}.log", config::APP_NAME.to_lowercase())
}

/// 轮转文件名里 `<前缀>.` 的部分，供 `strip_prefix` 匹配。
fn rotated_log_prefix() -> String {
    format!("{}.", log_file_prefix())
}

/// 只认本应用按日轮转出的日志文件，不把目录里的其它文件算进缓存。
fn is_rotated_log_file(name: &str) -> bool {
    let Some(date) = name.strip_prefix(&rotated_log_prefix()) else {
        return false;
    };
    date.len() == 10
        && date.as_bytes().iter().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
}

/// 日志目录下所有轮转文件，按文件名升序；目录不存在时返回空 Vec。
pub fn log_files() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(platform::log_directory()) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_file())
                && entry.file_name().to_str().is_some_and(is_rotated_log_file)
        })
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
}

/// (总字节数, 文件数, 日志目录)。只统计轮转日志文件，含当天仍写入的活跃文件。
pub fn cache_stats() -> (u64, usize, PathBuf) {
    let directory = platform::log_directory();
    let files = log_files();
    let bytes: u64 = files
        .iter()
        .filter_map(|path| std::fs::metadata(path).ok().map(|meta| meta.len()))
        .sum();
    (bytes, files.len(), directory)
}

/// 当天的 UTC 日期后缀，与 tracing_appender::rolling::daily 的命名一致。
fn today_suffix() -> String {
    time::OffsetDateTime::now_utc()
        .date()
        .format(&time::macros::format_description!("[year]-[month]-[day]"))
        .unwrap_or_default()
}

/// 删除旧日志，跳过当天文件：它的写句柄仍被 GUARD 中的 WorkerGuard 持有，
/// Windows 上删不掉，且删了会让后续日志写进已删除的文件。
pub fn clear_old_log_files() -> usize {
    let today = today_suffix();
    let mut removed = 0usize;
    for path in log_files() {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if name.ends_with(&today) {
            continue;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => removed += 1,
            Err(error) => {
                tracing::warn!("failed to remove old log {}: {error}", path.display());
            }
        }
    }
    removed
}

/// 把所有日志按文件名顺序合成一份 UTF-8 文本；没有日志时给一个说明文件。
pub fn merged_logs() -> String {
    let files = log_files();
    if files.is_empty() {
        return "no logs".to_string();
    }
    let mut output = String::new();
    for path in files {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        output.push_str(&format!("\n===== {name} =====\n"));
        match std::fs::read_to_string(&path) {
            Ok(content) => output.push_str(&content),
            Err(error) => {
                tracing::warn!("failed to read log {} for export: {error}", path.display());
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::is_rotated_log_file;

    #[test]
    fn recognizes_only_rolling_log_names() {
        let prefix = format!("{}.log", crate::config::APP_NAME.to_lowercase());
        assert!(is_rotated_log_file(&format!("{prefix}.2026-12-06")));
        assert!(!is_rotated_log_file("lumacast.log"));
        assert!(!is_rotated_log_file(&format!("{prefix}.2026-12-6")));
        assert!(!is_rotated_log_file("other.log.2026-12-06"));
    }
}
