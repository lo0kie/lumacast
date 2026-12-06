use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Deserialize;
use tauri::{AppHandle, Listener};

use crate::config;

use super::window::{close_cast_picker, show_cast_picker};

#[derive(Debug, Deserialize)]
struct CastPrompt {
    pending: bool,
}

/// Owns the standalone picker window's lifecycle. The application only
/// publishes "a cast is waiting"; this presenter applies the window policy and
/// deduplicates repeated prompts.
pub struct PickerPresenter {
    app: AppHandle,
    pending: AtomicBool,
}

impl PickerPresenter {
    pub fn new(app: AppHandle) -> Arc<Self> {
        Arc::new(Self {
            app,
            pending: AtomicBool::new(false),
        })
    }

    pub fn install(self: &Arc<Self>) {
        let presenter = self.clone();
        self.app.listen(
            config::CAST_PROMPT_EVENT,
            move |event| match serde_json::from_str::<CastPrompt>(event.payload()) {
                Ok(prompt) => presenter.apply(prompt.pending),
                Err(error) => tracing::warn!("invalid cast prompt event: {error}"),
            },
        );
    }

    fn apply(&self, pending: bool) {
        let was_pending = self.pending.swap(pending, Ordering::Relaxed);
        tracing::debug!("cast prompt pending: {was_pending} -> {pending}");
        if pending && !was_pending {
            show_cast_picker(&self.app);
        } else if !pending && was_pending {
            close_cast_picker(&self.app);
        }
    }
}
