//! Hikaya-only features. Everything Hikaya adds to Handy's Rust code lives
//! here, so merges from upstream touch as little as possible.
//!
//! The logic itself is in the `hikaya-core` crate; this module only connects
//! it to the app: storage in the app data directory, the dictation pipeline
//! and the Tauri commands the UI calls.

pub mod cleanup;
pub mod command_mode;
pub mod commands;
pub mod download;
pub mod edits;
pub mod local_ai;
pub mod meeting;
pub mod problems;
pub mod snippets;
pub mod stage;
pub mod stats;
pub mod store;
pub mod sync;
pub mod sync_worker;
pub mod target;
pub mod voice;

use std::sync::{Arc, OnceLock};
use store::LearningStore;

/// The learning store, for code paths that only receive settings (such as
/// post-processing). Set once at startup.
static LEARNING_STORE: OnceLock<Arc<LearningStore>> = OnceLock::new();

/// The learning store, once the app has started.
pub fn learning_store() -> Option<&'static Arc<LearningStore>> {
    LEARNING_STORE.get()
}
use tauri::{AppHandle, Manager};

/// Whether a meeting is being recorded, for the tray.
pub fn meeting_in_progress(app: &AppHandle) -> bool {
    app.try_state::<Arc<meeting::manager::MeetingManager>>()
        .is_some_and(|meetings| meetings.active().is_some())
}

fn is_french(locale: &str) -> bool {
    locale.to_lowercase().starts_with("fr")
}

/// The tray line shown while a meeting records; clicking it stops it.
pub fn tray_meeting_label(locale: &str) -> &'static str {
    if is_french(locale) {
        "● Réunion en cours d'enregistrement — Arrêter"
    } else {
        "● Recording a meeting — Stop"
    }
}

/// Added to the tray tooltip while a meeting records.
pub fn tray_meeting_tooltip(locale: &str) -> &'static str {
    if is_french(locale) {
        "réunion en cours d'enregistrement"
    } else {
        "recording a meeting"
    }
}

/// Starts or stops a meeting, as `--toggle-meeting` asks.
pub fn toggle_meeting(app: &AppHandle) {
    let Some(meetings) = app.try_state::<Arc<meeting::manager::MeetingManager>>() else {
        return;
    };
    let result = if meetings.active().is_some() {
        meetings.stop().map(|_| ())
    } else {
        meetings.start("").map(|_| ())
    };
    if let Err(e) = result {
        log::error!("Could not toggle the meeting: {e:#}");
    }
}

/// Opens the learning database and registers it as Tauri state.
///
/// Fails soft: if the database cannot be opened, dictation still works. There
/// are then no rules, and the learning commands return errors.
pub fn init(app: &AppHandle) {
    if let Ok(dir) = crate::portable::app_data_dir(app) {
        local_ai::init(&dir);
        prewarm_local_ai(app);
    }
    let opened = crate::portable::app_data_dir(app)
        .map_err(anyhow::Error::from)
        .and_then(|dir| LearningStore::open(&dir.join("hikaya.db")));
    let store = opened.unwrap_or_else(|err| {
        log::error!("Hikaya learning store unavailable: {err:#}");
        LearningStore::unavailable()
    });
    let store = Arc::new(store);
    let _ = LEARNING_STORE.set(store.clone());
    app.manage(store.clone());
    let meetings = Arc::new(meeting::manager::MeetingManager::new(app, store.clone()));
    if let Err(e) = meetings.prune_audio() {
        log::warn!("Could not remove old meeting audio: {e:#}");
    }
    app.manage(meetings);
    sync_worker::start(app, store);
}

/// Starts the local AI in the background when it is the chosen provider, so
/// the first dictation does not wait for the model to load.
fn prewarm_local_ai(app: &AppHandle) {
    let settings = crate::settings::get_settings(app);
    if !settings.post_process_enabled
        || settings.post_process_provider_id != local_ai::PROVIDER_ID
        || !local_ai::status().installed
    {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("hikaya-local-ai".into())
        .spawn(|| {
            if let Err(e) = local_ai::ensure_running() {
                log::warn!("The local AI did not start: {e:#}");
            }
        });
    if let Err(e) = spawned {
        log::warn!("Could not start the local AI thread: {e}");
    }
}

/// Stops what Hikaya started. Called when the app quits.
pub fn shutdown() {
    local_ai::shutdown();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_meeting_text_follows_the_app_language() {
        assert_eq!(
            tray_meeting_label("fr"),
            "● Réunion en cours d'enregistrement — Arrêter"
        );
        assert_eq!(tray_meeting_label("fr-CA"), tray_meeting_label("fr"));
        assert_eq!(tray_meeting_label("en"), "● Recording a meeting — Stop");
        assert_eq!(tray_meeting_label("de"), tray_meeting_label("en"));
        assert_eq!(
            tray_meeting_tooltip("FR"),
            "réunion en cours d'enregistrement"
        );
    }
}

/// Renames what an existing install saved under the old name: the built-in
/// provider's label (users can't edit it) and the cleanup prompt's name, but
/// only while that name is still the untouched old default. Ids stay, so the
/// selection and everything keyed on them keep working. Returns whether
/// anything changed.
pub fn rename_saved_defaults(settings: &mut crate::settings::AppSettings) -> bool {
    const OLD_PROMPT_NAME: &str = "Hikaya Cleanup (English + French)";
    let mut changed = false;
    let label = local_ai::provider().label;
    if let Some(provider) = settings
        .post_process_providers
        .iter_mut()
        .find(|p| p.id == local_ai::PROVIDER_ID && p.label != label)
    {
        provider.label = label;
        changed = true;
    }
    if let Some(prompt) = settings
        .post_process_prompts
        .iter_mut()
        .find(|p| p.id == cleanup::PROMPT_ID && p.name == OLD_PROMPT_NAME)
    {
        prompt.name = cleanup::default_prompt().name;
        changed = true;
    }
    changed
}

#[cfg(test)]
mod rename_tests {
    use super::*;

    #[test]
    fn old_names_are_renamed_and_edited_ones_kept() {
        let mut settings = crate::settings::get_default_settings();
        for p in settings.post_process_providers.iter_mut() {
            if p.id == local_ai::PROVIDER_ID {
                p.label = "On this computer (Hikaya)".into();
            }
        }
        for p in settings.post_process_prompts.iter_mut() {
            if p.id == cleanup::PROMPT_ID {
                p.name = "Hikaya Cleanup (English + French)".into();
            }
        }
        assert!(rename_saved_defaults(&mut settings));
        assert!(!rename_saved_defaults(&mut settings));

        for p in settings.post_process_prompts.iter_mut() {
            if p.id == cleanup::PROMPT_ID {
                p.name = "My cleanup".into();
            }
        }
        assert!(!rename_saved_defaults(&mut settings));
    }
}
