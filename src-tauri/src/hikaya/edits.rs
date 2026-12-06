//! Learning from what the user corrects where Hikaya typed (Windows).
//!
//! After a dictation is pasted, Hikaya looks once at the field it typed into:
//! 30 seconds later, or when the next dictation starts, whichever comes
//! first, and only if the same app still has the keyboard. If some words of
//! the dictation were changed, the pair is recorded like a correction made in
//! History, and a fix made twice becomes a suggested rule. The field's text
//! is read on this computer and dropped at once; password fields are never
//! read (`hikaya_foreground::focused_text`).

use super::store::LearningStore;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// How long after the paste the field is read.
const LOOK_AFTER: Duration = Duration::from_secs(30);

/// A dictation to follow, taken before the paste.
pub struct Pending {
    typed: String,
    app: String,
    /// The dictation's recording and what the model heard, for a voice
    /// sample.
    recorded: Option<(std::path::PathBuf, String)>,
}

impl Pending {
    /// Notes the text about to be typed and the app it goes to; `None`
    /// when the app is unknown.
    pub fn new(typed: &str) -> Option<Self> {
        let target = super::target::current()?;
        Some(Self {
            typed: typed.to_string(),
            app: target.app,
            recorded: super::voice::last_saved(),
        })
    }
}

static WATCHED: Mutex<Option<(u64, Pending)>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Starts following a pasted dictation, if learning from edits is on.
pub fn watch(app: &AppHandle, pending: Pending) {
    let on = app
        .try_state::<Arc<LearningStore>>()
        .is_some_and(|store| store.prefs().learn_from_edits);
    if !on || pending.typed.split_whitespace().count() < 2 {
        return;
    }
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut watched) = WATCHED.lock() {
        *watched = Some((generation, pending));
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("hikaya-edits".into())
        .spawn(move || {
            std::thread::sleep(LOOK_AFTER);
            look(&app, Some(generation));
        });
    if let Err(e) = spawned {
        log::debug!("Could not follow the dictation for edits: {e}");
    }
}

/// Looks now, before a new dictation starts and focus moves on.
pub fn look_now(app: &AppHandle) {
    look(app, None);
}

/// Reads the field once for the dictation being followed. With
/// `generation`, only if that dictation is still the one followed.
fn look(app: &AppHandle, generation: Option<u64>) {
    let pending = {
        let Ok(mut watched) = WATCHED.lock() else {
            return;
        };
        match watched.as_ref() {
            Some((current, _)) if generation.is_none_or(|g| g == *current) => {
                watched.take().map(|(_, pending)| pending)
            }
            _ => None,
        }
    };
    let Some(pending) = pending else {
        return;
    };
    // Only the app it was typed into: elsewhere the field is something else.
    let same_app = hikaya_foreground::foreground()
        .map(|foreground| hikaya_core::context::understand(&foreground))
        .is_some_and(|target| target.app == pending.app);
    if !same_app {
        return;
    }
    let Some(field) = hikaya_foreground::focused_text() else {
        return;
    };
    let Some(corrected) = hikaya_core::edits::corrected_span(&pending.typed, &field) else {
        return;
    };
    drop(field);
    if let Some((audio, heard)) = &pending.recorded {
        if let Some(text) = super::voice::correct_heard(heard, &pending.typed, &corrected) {
            super::voice::keep(app, audio, heard, &text, "edit");
        }
    }
    let Some(store) = app.try_state::<Arc<LearningStore>>() else {
        return;
    };
    match store.record_correction(None, &pending.typed, &corrected) {
        Ok(learned) if !learned.is_empty() => {
            log::info!(
                "Learned {} correction(s) made in {}",
                learned.len(),
                pending.app
            );
        }
        Ok(_) => {}
        Err(e) => log::warn!(
            "Could not record a correction made in {}: {e:#}",
            pending.app
        ),
    }
}
