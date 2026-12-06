pub mod settings;
pub mod udn;

use std::io::{self, ErrorKind, Write};
use std::path::Path;

/// Writes `bytes` to `path` via a sibling temp file and an atomic rename.
///
/// A crash mid-write leaves the previous file intact instead of a truncated
/// one. The temp file shares the target directory so the rename stays on the
/// same filesystem.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let base = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("settings");
    let (temp, mut file) = (0u32..10_000)
        .find_map(|suffix| {
            let suffix = if suffix == 0 {
                String::new()
            } else {
                format!(".{suffix}")
            };
            let candidate = parent.join(format!(".{base}.{}{suffix}.tmp", std::process::id()));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(file) => Some(Ok((candidate, file))),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => None,
                Err(error) => Some(Err(error)),
            }
        })
        .transpose()?
        .ok_or_else(|| io::Error::new(ErrorKind::AlreadyExists, "temporary file unavailable"))?;

    let write_result = (|| {
        file.write_all(bytes)?;
        file.sync_all()
    })();
    drop(file);
    let result = write_result.and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}
