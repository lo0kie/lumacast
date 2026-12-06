//! Event dispatch: builds payloads, queues them per plugin and runs the

//! plugin process, recording each run.

use super::*;

use tokio::io::AsyncReadExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EventPayload<'a> {
    api_version: u32,
    event: &'a str,
    timestamp: String,
    session: &'a MediaSession,
    volume: u8,
    muted: bool,
    device_running: bool,
}

impl PluginManager {
    /// Fire-and-forget dispatch. The event sink is synchronous, so the actual
    /// process work happens on the async runtime.
    pub(super) fn dispatch(
        self: &Arc<Self>,
        kind: PluginEventKind,
        session: &MediaSession,
        volume: u8,
        muted: bool,
        device_running: bool,
    ) {
        let payload = EventPayload {
            api_version: config::PLUGIN_API_VERSION,
            event: kind.as_str(),
            timestamp: OffsetDateTime::now_utc()
                .format(&Rfc3339)
                .unwrap_or_default(),
            session,
            volume,
            muted,
            device_running,
        };
        let payload = match serde_json::to_string(&payload) {
            Ok(payload) => payload,
            Err(error) => {
                warn!("unable to serialize plugin event: {error}");
                return;
            }
        };

        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            manager.dispatch_serialized(kind, payload).await;
        });
    }
}

impl PluginManager {
    pub(super) async fn dispatch_serialized(
        self: Arc<Self>,
        kind: PluginEventKind,
        payload: String,
    ) {
        let targets: Vec<(String, PluginRuntime)> = {
            let plugins = self.plugins.read().await;
            let state = self.state.read().await;
            plugins
                .iter()
                .filter(|(id, plugin)| {
                    state.is_enabled(id)
                        && plugin
                            .runtime
                            .as_ref()
                            .is_some_and(|runtime| runtime.events.contains(&kind))
                })
                .filter_map(|(id, plugin)| {
                    plugin.runtime.clone().map(|runtime| (id.clone(), runtime))
                })
                .collect()
        };

        for (id, runtime) in targets {
            self.enqueue(id, runtime, payload.clone(), kind.as_str().to_string());
        }
    }
}

impl PluginManager {
    /// Adds one event to a plugin's queue and starts its worker if idle.
    /// Running `PLUGIN_MAX_PENDING` deep drops the event instead of growing
    /// the queue without bound.
    pub(super) fn enqueue(
        self: &Arc<Self>,
        id: String,
        runtime: PluginRuntime,
        payload: String,
        event: String,
    ) {
        let start = {
            let mut queues = self
                .queues
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let entry = queues.entry(id.clone()).or_default();
            if !push_pending(entry, runtime, payload, event) {
                debug!("plugin event dropped for {id}: queue is full");
                return;
            }
            if entry.running {
                false
            } else {
                entry.running = true;
                true
            }
        };
        if start {
            let manager = self.clone();
            tauri::async_runtime::spawn(async move {
                manager.drain_queue(&id).await;
            });
        }
    }
}

impl PluginManager {
    /// Drains one plugin's FIFO. Only one worker exists per plugin, so runs
    /// keep their order; different plugins still run in parallel, capped by
    /// the global semaphore.
    pub(super) async fn drain_queue(self: Arc<Self>, id: &str) {
        loop {
            let next = {
                let mut queues = self
                    .queues
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                match queues.get_mut(id) {
                    Some(entry) => match entry.queue.pop_front() {
                        Some(item) => Some(item),
                        None => {
                            // Remove the entry under the same lock that saw it
                            // empty, so an enqueue cannot attach to a queue
                            // that is about to disappear.
                            queues.remove(id);
                            None
                        }
                    },
                    None => None,
                }
            };
            let Some(PendingEvent {
                runtime,
                payload,
                event,
            }) = next
            else {
                break;
            };
            // Disabling clears the queue, but an event may already be in
            // flight. Re-check so nothing starts after the user switched off.
            if !self.state.read().await.is_enabled(id) {
                debug!("plugin {id} event skipped: plugin disabled");
                continue;
            }
            let lock = self.run_lock(id);
            let _run = lock.lock().await;
            let Ok(_permit) = self.permits.acquire().await else {
                break;
            };
            let outcome = execute(&runtime, &payload).await;
            self.record_run(id, &event, outcome).await;
        }
    }
}

impl PluginManager {
    /// Stores the last run and its output on the plugin. A failed run must not
    /// disable the plugin: only an invalid manifest does that.
    pub(super) async fn record_run(&self, id: &str, event: &str, outcome: RunOutcome) {
        if let Some(error) = &outcome.error {
            warn!("plugin {id} failed ({event}): {error}");
        } else {
            debug!(
                "plugin {id} handled {event} in {} ms",
                outcome.duration.as_millis()
            );
        }
        let run = PluginRunInfo {
            at: OffsetDateTime::now_utc()
                .format(&Rfc3339)
                .unwrap_or_default(),
            event: event.to_string(),
            duration_ms: outcome.duration.as_millis() as u64,
            ok: outcome.ok,
            exit_code: outcome.exit_code,
            timed_out: outcome.timed_out,
            error: outcome.error.clone(),
            stdout: outcome.stdout,
            stderr: outcome.stderr,
        };
        let mut plugins = self.plugins.write().await;
        if let Some(plugin) = plugins.get_mut(id) {
            if plugin.runtime.is_some() {
                plugin.info.last_run_error = outcome.error;
                plugin.info.last_run = Some(run);
            }
        }
    }
}

impl PluginManager {
    pub(super) fn run_lock(&self, id: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut locks = self
            .run_locks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        locks
            .entry(id.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }
}

impl PluginManager {
    /// Drops everything waiting for a plugin; a process already running is
    /// allowed to finish.
    pub(super) fn clear_pending(&self, id: &str) {
        let mut queues = self
            .queues
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(entry) = queues.get_mut(id) {
            entry.queue.clear();
        }
    }
}

impl PluginManager {
    /// Runs a plugin once and stores the result in `last_run`.
    ///
    /// Event plugins receive a synthetic `playback.started` payload. Player
    /// plugins start their `plugin`-transport process for a single `snapshot`
    /// handshake; a well-formed response proves the protocol loop works
    /// without casting anything. Players driven through built-in transports
    /// have no protocol process to handshake with.
    pub(super) async fn test(&self, id: &str) -> Result<PluginInfo, String> {
        let runtime = {
            let plugins = self.plugins.read().await;
            let plugin = plugins.get(id).ok_or_else(|| missing_plugin(id))?;
            plugin
                .runtime
                .clone()
                .ok_or_else(|| "插件清单无效，无法测试".to_string())?
        };
        if !self.state.read().await.is_enabled(id) {
            return Err("请先启用插件再运行测试".to_string());
        }

        let (event, outcome) = if runtime.events.is_empty() {
            let player = runtime
                .players
                .iter()
                .find(|player| {
                    player.transport == PlayerTransport::Plugin && player.entry.is_some()
                })
                .cloned()
                .ok_or_else(|| "该插件的播放器没有可测试的协议进程".to_string())?;
            let entry = player.entry.clone().unwrap_or_default();
            let (handshake, duration) = {
                let lock = self.run_lock(id);
                let _run = lock.lock().await;
                let _permit = self
                    .permits
                    .acquire()
                    .await
                    .map_err(|_| "插件执行器已关闭".to_string())?;
                let started = Instant::now();
                let process = PluginPlayerProcess::new(
                    &entry,
                    player.args.clone(),
                    player.capabilities.clone(),
                );
                let handshake = process.handshake().await;
                // Dropping the adapter kills the test process.
                drop(process);
                (handshake, started.elapsed())
            };
            (
                "snapshot",
                player_outcome(&player.name, handshake, duration),
            )
        } else {
            let kind = PluginEventKind::ALL
                .into_iter()
                .find(|kind| runtime.events.contains(kind))
                .ok_or_else(|| "插件没有可测试的事件".to_string())?;
            let session = MediaSession::default();
            let payload = EventPayload {
                api_version: config::PLUGIN_API_VERSION,
                event: kind.as_str(),
                timestamp: OffsetDateTime::now_utc()
                    .format(&Rfc3339)
                    .unwrap_or_default(),
                session: &session,
                volume: config::DEFAULT_VOLUME,
                muted: false,
                device_running: false,
            };
            let payload = serde_json::to_string(&payload)
                .map_err(|error| format!("无法序列化测试事件：{error}"))?;

            let outcome = {
                let lock = self.run_lock(id);
                let _run = lock.lock().await;
                let _permit = self
                    .permits
                    .acquire()
                    .await
                    .map_err(|_| "插件执行器已关闭".to_string())?;
                execute(&runtime, &payload).await
            };
            ("test", outcome)
        };

        self.record_run(id, event, outcome).await;
        self.list()
            .await
            .into_iter()
            .find(|info| info.id == id)
            .ok_or_else(|| missing_plugin(id))
    }
}

async fn execute(runtime: &PluginRuntime, payload: &str) -> RunOutcome {
    let started = Instant::now();
    let mut command = crate::platform::plugin_command(&runtime.entry);
    command
        .current_dir(&runtime.directory)
        .args(&runtime.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return RunOutcome {
                ok: false,
                duration: started.elapsed(),
                exit_code: None,
                timed_out: false,
                error: Some(format!("无法启动插件：{error}")),
                stdout: String::new(),
                stderr: String::new(),
            }
        }
    };

    let write_error = async {
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(payload.as_bytes())
                .await
                .map_err(|error| format!("无法写入插件输入：{error}"))?;
            stdin
                .shutdown()
                .await
                .map_err(|error| format!("无法关闭插件输入：{error}"))?;
        }
        Ok::<(), String>(())
    }
    .await;
    if let Err(error) = write_error {
        let _ = child.kill().await;
        return RunOutcome {
            ok: false,
            duration: started.elapsed(),
            exit_code: None,
            timed_out: false,
            error: Some(error),
            stdout: String::new(),
            stderr: String::new(),
        };
    }

    let mut stdout = BoundedTail::new();
    let mut stderr = BoundedTail::new();
    let drained = async {
        tokio::try_join!(
            stdout.drain(child.stdout.take()),
            stderr.drain(child.stderr.take())
        )?;
        child.wait().await
    };

    match tokio::time::timeout(runtime.timeout, drained).await {
        Ok(Ok(status)) => {
            let stdout = stdout.finish();
            let stderr = stderr.finish();
            if status.success() {
                RunOutcome {
                    ok: true,
                    duration: started.elapsed(),
                    exit_code: status.code(),
                    timed_out: false,
                    error: None,
                    stdout,
                    stderr,
                }
            } else {
                let code = status
                    .code()
                    .map_or_else(|| "unknown".to_string(), |code| code.to_string());
                RunOutcome {
                    ok: false,
                    duration: started.elapsed(),
                    exit_code: status.code(),
                    timed_out: false,
                    error: Some(format!("插件退出码 {code}")),
                    stdout,
                    stderr,
                }
            }
        }
        Ok(Err(error)) => RunOutcome {
            ok: false,
            duration: started.elapsed(),
            exit_code: None,
            timed_out: false,
            error: Some(format!("等待插件退出失败：{error}")),
            stdout: String::new(),
            stderr: String::new(),
        },
        Err(_) => RunOutcome {
            ok: false,
            duration: started.elapsed(),
            exit_code: None,
            timed_out: true,
            error: Some(format!(
                "插件执行超时（{} ms）",
                runtime.timeout.as_millis()
            )),
            stdout: String::new(),
            stderr: String::new(),
        },
    }
}

/// Streams a child's output into a fixed-size tail buffer, so a runaway plugin
/// cannot grow memory without bound before the timeout fires.
#[derive(Default)]
struct BoundedTail {
    bytes: std::io::Cursor<Vec<u8>>,
    truncated: bool,
}

impl BoundedTail {
    fn new() -> Self {
        Self {
            bytes: std::io::Cursor::new(Vec::with_capacity(config::PLUGIN_MAX_LOG_BYTES)),
            truncated: false,
        }
    }

    async fn drain<R: AsyncReadExt + Unpin>(&mut self, stream: Option<R>) -> std::io::Result<()> {
        let Some(mut stream) = stream else {
            return Ok(());
        };
        let mut chunk = [0u8; 4096];
        loop {
            let size = stream.read(&mut chunk).await?;
            if size == 0 {
                return Ok(());
            }
            let mut bytes = std::mem::take(self.bytes.get_mut());
            bytes.extend_from_slice(&chunk[..size]);
            if bytes.len() > config::PLUGIN_MAX_LOG_BYTES {
                let start = bytes.len() - config::PLUGIN_MAX_LOG_BYTES;
                bytes.drain(..start);
                self.truncated = true;
            }
            *self.bytes.get_mut() = bytes;
        }
    }

    fn finish(&self) -> String {
        let bytes = self.bytes.get_ref();
        let text = String::from_utf8_lossy(bytes);
        if self.truncated {
            format!(
                "…（已截断，仅保留最后 {} 字节）\n{text}",
                config::PLUGIN_MAX_LOG_BYTES
            )
        } else {
            text.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::plugins::test_support::*;

    #[test]
    fn event_payload_is_camel_case() {
        let session = MediaSession::default();
        let payload = EventPayload {
            api_version: 1,
            event: "playback.started",
            timestamp: "2026-01-01T00:00:00Z".to_string(),
            session: &session,
            volume: 80,
            muted: false,
            device_running: true,
        };
        let json = serde_json::to_value(payload).unwrap();
        assert_eq!(json["apiVersion"], 1);
        assert_eq!(json["deviceRunning"], true);
        assert_eq!(json["session"]["positionSecs"], 0.0);
    }

    #[tokio::test]
    async fn a_failed_run_does_not_block_disabling_the_plugin() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);
        let draft = PluginDraft {
            existing_id: None,
            id: "lookie.failing".to_string(),
            name: "Failing".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            entry: String::new(),
            args: Vec::new(),
            events: vec!["playback.started".to_string()],
            players: Vec::new(),
            api_version: None,
            timeout_ms: None,
        };
        manager.save(draft).await.unwrap();
        manager.trust("lookie.failing").await.unwrap();
        manager.set_enabled("lookie.failing", true).await.unwrap();

        manager
            .record_run(
                "lookie.failing",
                "test",
                RunOutcome {
                    ok: false,
                    duration: Duration::ZERO,
                    exit_code: Some(1),
                    timed_out: false,
                    error: Some("插件退出码 1".to_string()),
                    stdout: String::new(),
                    stderr: String::new(),
                },
            )
            .await;
        let info = manager
            .list()
            .await
            .into_iter()
            .find(|info| info.id == "lookie.failing")
            .unwrap();
        assert!(info.enabled);
        assert!(info.validation_error.is_none());
        assert_eq!(info.last_run_error.as_deref(), Some("插件退出码 1"));

        // A runtime failure must not lock the switch; the user can still turn
        // the plugin off.
        manager.set_enabled("lookie.failing", false).await.unwrap();
        assert!(
            !manager
                .list()
                .await
                .into_iter()
                .find(|info| info.id == "lookie.failing")
                .unwrap()
                .enabled
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(target_os = "windows")]
    #[tokio::test]
    async fn a_player_plugin_can_handshake_without_casting() {
        let root = std::env::temp_dir().join(format!("lumacast-plugins-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let manager = test_manager(&root);
        let draft = PluginDraft {
            existing_id: None,
            id: "lookie.handshake".to_string(),
            name: "Handshake".to_string(),
            version: "1.0.0".to_string(),
            description: String::new(),
            entry: String::new(),
            args: Vec::new(),
            events: Vec::new(),
            players: vec![PluginPlayerDraft {
                id: "proto".to_string(),
                name: "Proto".to_string(),
                transport: ManifestTransport::Plugin,
                entry: String::new(),
                executable: String::new(),
                args: Vec::new(),
                proxy: false,
                capabilities: None,
            }],
            api_version: None,
            timeout_ms: None,
        };
        manager.save(draft).await.unwrap();
        // The starter script only has comments; replace it with a process that
        // answers one snapshot request before trust is granted.
        manager
                .write_file(
                    "lookie.handshake",
                    "proto.ps1",
                    "$line = [Console]::In.ReadLine()\n\
                     $request = $line | ConvertFrom-Json\n\
                     @{ id = $request.id; ok = $true; snapshot = @{ state = 'stopped'; positionSecs = 0 } } | ConvertTo-Json -Compress\n",
                )
                .await
                .unwrap();
        manager.trust("lookie.handshake").await.unwrap();
        manager.set_enabled("lookie.handshake", true).await.unwrap();

        let info = manager.test("lookie.handshake").await.unwrap();
        let run = info.last_run.expect("handshake recorded");
        assert!(run.ok, "{run:?}");
        assert_eq!(run.event, "snapshot");
        assert!(run.stdout.contains("Proto:"));
        assert!(run.stdout.contains("\"ok\":true"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn queue_drops_events_beyond_the_pending_limit() {
        let runtime = PluginRuntime {
            directory: PathBuf::from("."),
            entry: PathBuf::from("main.ps1"),
            args: Vec::new(),
            events: HashSet::new(),
            players: Vec::new(),
            timeout: Duration::from_secs(1),
        };
        let mut entry = PendingEvents::default();
        for index in 0..config::PLUGIN_MAX_PENDING {
            assert!(push_pending(
                &mut entry,
                runtime.clone(),
                format!("{index}"),
                "test".to_string()
            ));
        }
        assert!(!push_pending(
            &mut entry,
            runtime,
            "overflow".to_string(),
            "test".to_string()
        ));
        assert_eq!(entry.queue.len(), config::PLUGIN_MAX_PENDING);
    }

    #[test]
    fn long_output_keeps_the_tail_and_marks_the_cut() {
        let mut tail = BoundedTail::new();
        *tail.bytes.get_mut() = vec![b'a'; config::PLUGIN_MAX_LOG_BYTES + 10];
        tail.truncated = true;
        let text = tail.finish();
        assert!(text.starts_with("…（已截断"));
        assert!(text.ends_with(&"a".repeat(config::PLUGIN_MAX_LOG_BYTES)));

        let mut short = BoundedTail::new();
        *short.bytes.get_mut() = b"short".to_vec();
        assert_eq!(short.finish().as_str(), "short");
    }

    #[cfg(target_os = "windows")]
    #[tokio::test]
    async fn runs_external_plugin_and_pipes_stdin() {
        let directory =
            std::env::temp_dir().join(format!("lumacast-plugin-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let script = directory.join("run.ps1");
        fs::write(
                &script,
                "$payload = [Console]::In.ReadToEnd(); Set-Content -LiteralPath (Join-Path $PSScriptRoot 'out.json') -Value $payload -Encoding UTF8",
            )
            .unwrap();

        let runtime = PluginRuntime {
            directory: directory.clone(),
            entry: script,
            args: Vec::new(),
            events: HashSet::new(),
            players: Vec::new(),
            timeout: Duration::from_secs(15),
        };

        let outcome = execute(&runtime, "{\"event\":\"playback.started\"}").await;
        assert!(outcome.ok, "{:?}", outcome.error);
        let output = fs::read_to_string(directory.join("out.json")).unwrap();
        assert!(output.contains("playback.started"));

        let _ = fs::remove_dir_all(&directory);
    }
}
