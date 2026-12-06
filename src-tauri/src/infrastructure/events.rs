use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::application::ports::EventSink;
use crate::application::AppStatus;
use crate::config;
use crate::domain::DomainEvent;

#[derive(Clone, Serialize)]
struct CastPrompt {
    pending: bool,
}

/// Translates application events into Tauri events. It is intentionally
/// stateless: deciding whether a window should open belongs to the
/// presentation layer, which listens for [`config::CAST_PROMPT_EVENT`].
pub struct TauriEventSink {
    app: AppHandle,
}

impl TauriEventSink {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl EventSink for TauriEventSink {
    fn emit(&self, _event: &DomainEvent) {}

    fn emit_status(&self, status: &AppStatus) {
        let _ = self.app.emit(
            config::CAST_PROMPT_EVENT,
            CastPrompt {
                pending: status.device.session.is_pending(),
            },
        );
        let _ = self.app.emit(config::STATUS_EVENT, status);
    }
}
