//! Shared plumbing for the player adapters.
//!
//! Every adapter owns exactly one long-lived child process, so the same
//! lifecycle code used to be copied into all four of them: spawn with hidden
//! stdio and a hidden console window, map a missing executable to
//! [`PlayerError::NotFound`], read a protocol line with a timeout, and make
//! sure the process is terminated when the owning state is dropped. This
//! module keeps that code in one place.

use std::future::Future;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::{Child, Command};
use tokio::sync::{Mutex, MutexGuard};
use tokio::time::Instant;

use crate::error::PlayerError;
use crate::platform;

/// Owns an optional child process and terminates it on drop.
///
/// The adapters keep this guard inside their state struct, so dropping the
/// state (or replacing it during a reload) kills the process exactly once.
#[derive(Default)]
pub(super) struct ChildGuard {
    child: Option<Child>,
}

impl ChildGuard {
    pub(super) fn new(child: Child) -> Self {
        Self { child: Some(child) }
    }

    /// Stores a freshly spawned child, replacing whatever was attached.
    pub(super) fn adopt(&mut self, child: Child) {
        self.child = Some(child);
    }

    /// Detaches the child from the guard.
    pub(super) fn take(&mut self) -> Option<Child> {
        self.child.take()
    }

    /// Terminates the process, if any, and forgets it.
    pub(super) fn kill(&mut self) {
        if let Some(mut child) = self.take() {
            let _ = child.start_kill();
            let _ = child.try_wait();
        }
    }

    /// Drops the handle without signalling the process. Used for children that
    /// already exited, or whose control channel is gone: the adapter only
    /// needs to forget them so the next action starts a fresh process.
    pub(super) fn forget(&mut self) {
        self.child = None;
    }

    pub(super) fn is_none(&self) -> bool {
        self.child.is_none()
    }

    /// Whether a live process is still attached.
    pub(super) fn is_running(&mut self) -> bool {
        self.child
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    /// Whether the process is gone: never started, already exited, or no
    /// longer waitable.
    pub(super) fn has_stopped(&mut self) -> bool {
        self.child
            .as_mut()
            .is_none_or(|child| !matches!(child.try_wait(), Ok(None)))
    }

    /// Forgets a child that already exited, so the next explicit action starts
    /// a fresh process instead of waiting on a dead control channel.
    pub(super) fn reap_exited(&mut self) {
        let exited = self
            .child
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(Some(_))));
        if exited {
            self.forget();
        }
    }

    pub(super) fn pid(&self) -> Option<u32> {
        self.child.as_ref().and_then(Child::id)
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Builds a player command with hidden stdio and, on Windows, no console
/// window.
pub(super) fn player_command(program: impl AsRef<Path>) -> Command {
    let mut command = Command::new(program.as_ref());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    platform::configure_tokio_command(&mut command);
    command
}

/// Spawns a prepared command, mapping a missing executable to
/// [`PlayerError::NotFound`].
pub(super) fn spawn_mapped(
    mut command: Command,
    program: impl AsRef<Path>,
) -> Result<Child, PlayerError> {
    command.spawn().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            PlayerError::not_found(program)
        } else {
            PlayerError::Io(error.to_string())
        }
    })
}

/// Spawns `program` with `args`, hidden stdio and no console window.
pub(super) fn spawn_player<I, S>(program: impl AsRef<Path>, args: I) -> Result<Child, PlayerError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut command = player_command(&program);
    command.args(args);
    spawn_mapped(command, program)
}

/// The outcome of one timeout-bounded protocol read.
pub(super) enum ReadOutcome<T> {
    /// A complete line or message arrived.
    Line(T),
    /// The stream reached end of file; the process is gone.
    Closed,
    /// The deadline passed before anything arrived.
    Timeout,
}

/// Deadline used by the protocol helpers.
pub(super) fn deadline_in(secs: u64) -> Instant {
    Instant::now() + Duration::from_secs(secs)
}

/// Reads one protocol line, mapping end-of-file and timeout into
/// [`ReadOutcome`].
///
/// `read` must resolve to `Ok(None)` at end of stream; I/O failures become
/// [`PlayerError::Io`].
pub(super) async fn read_line_with_timeout<F, T>(
    deadline: Instant,
    read: F,
) -> Result<ReadOutcome<T>, PlayerError>
where
    F: Future<Output = std::io::Result<Option<T>>>,
{
    match tokio::time::timeout_at(deadline, read).await {
        Err(_) => Ok(ReadOutcome::Timeout),
        Ok(Err(error)) => Err(PlayerError::Io(error.to_string())),
        Ok(Ok(None)) => Ok(ReadOutcome::Closed),
        Ok(Ok(Some(line))) => Ok(ReadOutcome::Line(line)),
    }
}

/// Acquires an adapter lock.
///
/// All adapters use [`tokio::sync::Mutex`], which cannot be poisoned by a
/// panicking holder, so this is the single place where adapter state is
/// locked. Lock order inside an adapter is unchanged: state first, then a
/// serialization lock, never the other way around.
pub(super) async fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().await
}

/// Small constructors for the player error variants the adapters raise most
/// often. They reuse the existing wire-visible codes; no variant is added.
impl PlayerError {
    pub(super) fn not_found(path: impl AsRef<Path>) -> Self {
        Self::NotFound(path.as_ref().display().to_string())
    }

    pub(super) fn not_running() -> Self {
        Self::NotRunning
    }

    pub(super) fn ipc_timeout() -> Self {
        Self::IpcTimeout
    }
}
