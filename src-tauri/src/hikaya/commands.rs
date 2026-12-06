//! Tauri commands for the learning features. All names start with `hikaya_`
//! so they are easy to tell apart from Handy's in the generated bindings.

use super::store::{LearnedSubstitution, LearningStore, RuleProposal, StoredRule};
use super::sync_worker::{self, SyncStatus, SyncWorker};
use crate::managers::history::HistoryManager;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

type Store<'a> = State<'a, Arc<LearningStore>>;

fn text_error(err: anyhow::Error) -> String {
    format!("{err:#}")
}

#[tauri::command]
#[specta::specta]
pub fn hikaya_list_rules(store: Store<'_>) -> Result<Vec<StoredRule>, String> {
    store.list_rules().map_err(text_error)
}

#[tauri::command]
#[specta::specta]
pub fn hikaya_add_rule(
    store: Store<'_>,
    pattern: String,
    replacement: String,
) -> Result<StoredRule, String> {
    store
        .add_rule(&pattern, &replacement, "manual")
        .map_err(text_error)
}

#[tauri::command]
#[specta::specta]
pub fn hikaya_set_rule_enabled(store: Store<'_>, id: i64, enabled: bool) -> Result<(), String> {
    store.set_rule_enabled(id, enabled).map_err(text_error)
}

#[tauri::command]
#[specta::specta]
pub fn hikaya_delete_rule(store: Store<'_>, id: i64) -> Result<(), String> {
    store.delete_rule(id).map_err(text_error)
}

#[tauri::command]
#[specta::specta]
pub fn hikaya_list_proposals(store: Store<'_>) -> Result<Vec<RuleProposal>, String> {
    store.proposals().map_err(text_error)
}

#[tauri::command]
#[specta::specta]
pub fn hikaya_accept_proposal(
    store: Store<'_>,
    pattern: String,
    replacement: String,
) -> Result<StoredRule, String> {
    store
        .accept_proposal(&pattern, &replacement)
        .map_err(text_error)
}

#[tauri::command]
#[specta::specta]
pub fn hikaya_dismiss_proposal(
    store: Store<'_>,
    pattern: String,
    replacement: String,
) -> Result<(), String> {
    store
        .dismiss_proposal(&pattern, &replacement)
        .map_err(text_error)
}

/// Saves the user's corrected text for a history entry and learns from the
/// difference. Returns the word replacements that were recorded.
#[tauri::command]
#[specta::specta]
pub async fn hikaya_correct_history_entry(
    app: AppHandle,
    store: Store<'_>,
    history_manager: State<'_, Arc<HistoryManager>>,
    id: i64,
    corrected_text: String,
) -> Result<Vec<LearnedSubstitution>, String> {
    let corrected_text = corrected_text.trim().to_string();
    if corrected_text.is_empty() {
        return Err("the corrected text is empty".to_string());
    }
    let before = history_manager
        .hikaya_replace_entry_text(id, &corrected_text)
        .await
        .map_err(text_error)?;
    let learned = store
        .record_correction(Some(id), &before, &corrected_text)
        .map_err(text_error)?;
    if let Ok(Some(entry)) = history_manager.get_entry_by_id(id).await {
        sync_worker::on_dictation_corrected(&app, &entry, &corrected_text);
        let audio = history_manager.recordings_dir().join(&entry.file_name);
        super::voice::keep(&app, &audio, &before, &corrected_text, "history");
    }
    Ok(learned)
}

/// Where sync stands, for the Sync screen.
#[tauri::command]
#[specta::specta]
pub fn hikaya_hub_status(worker: State<'_, Arc<SyncWorker>>) -> SyncStatus {
    worker.status()
}

/// Connects this device to a hub with the hub's passphrase. A new hub is set
/// up with that passphrase; a locked one is unlocked.
#[tauri::command]
#[specta::specta]
pub async fn hikaya_hub_connect(
    app: AppHandle,
    url: String,
    device_name: String,
    passphrase: String,
) -> Result<SyncStatus, String> {
    sync_worker::connect(&app, &url, &device_name, &passphrase).await
}

/// Unlocks the connected hub after it restarted.
#[tauri::command]
#[specta::specta]
pub async fn hikaya_hub_unlock(app: AppHandle, passphrase: String) -> Result<SyncStatus, String> {
    sync_worker::unlock(&app, &passphrase).await
}

/// Syncs now instead of waiting for the next run.
#[tauri::command]
#[specta::specta]
pub async fn hikaya_hub_sync_now(worker: State<'_, Arc<SyncWorker>>) -> Result<SyncStatus, String> {
    Ok(worker.inner().clone().run().await)
}

/// Disconnects from the hub. Data already on the hub stays there.
#[tauri::command]
#[specta::specta]
pub fn hikaya_hub_disconnect(
    store: Store<'_>,
    worker: State<'_, Arc<SyncWorker>>,
) -> Result<SyncStatus, String> {
    store.clear_hub_config().map_err(text_error)?;
    Ok(worker.status())
}

/// The user's snippets, by cue.
#[tauri::command]
#[specta::specta]
pub fn hikaya_list_snippets(
    store: Store<'_>,
) -> Result<Vec<super::snippets::StoredSnippet>, String> {
    store.list_snippets().map_err(text_error)
}

/// Saves a snippet; a cue already in use gets the new text.
#[tauri::command]
#[specta::specta]
pub fn hikaya_save_snippet(
    store: Store<'_>,
    cue: String,
    text: String,
) -> Result<super::snippets::StoredSnippet, String> {
    store.save_snippet(&cue, &text).map_err(text_error)
}

/// Deletes a snippet, here and on the user's other devices.
#[tauri::command]
#[specta::specta]
pub fn hikaya_delete_snippet(store: Store<'_>, id: String) -> Result<(), String> {
    store.delete_snippet(&id).map_err(text_error)
}

/// Hikaya's own preferences.
#[tauri::command]
#[specta::specta]
pub fn hikaya_get_prefs(store: Store<'_>) -> super::store::Prefs {
    store.prefs()
}

/// Saves Hikaya's own preferences.
#[tauri::command]
#[specta::specta]
pub fn hikaya_set_prefs(store: Store<'_>, prefs: super::store::Prefs) -> Result<(), String> {
    store.set_prefs(prefs).map_err(text_error)
}

/// Usage numbers for the Learning screen.
#[tauri::command]
#[specta::specta]
pub fn hikaya_stats(store: Store<'_>) -> Result<super::stats::Stats, String> {
    let (today, week_start) = super::stats::local_week();
    store.stats(&today, &week_start).map_err(text_error)
}

/// Whether the AI on this computer is downloaded and running.
#[tauri::command]
#[specta::specta]
pub fn hikaya_local_ai_status() -> super::local_ai::LocalAiStatus {
    super::local_ai::status()
}

/// Downloads the AI on this computer (about 2.5 GB), then uses it for
/// cleanup unless another provider is already set up and on.
#[tauri::command]
#[specta::specta]
pub async fn hikaya_local_ai_install(app: AppHandle) -> Result<(), String> {
    let finished = super::local_ai::install(&app).await.map_err(text_error)?;
    if !finished {
        return Ok(());
    }
    let settings = crate::settings::get_settings(&app);
    if !settings.post_process_enabled {
        use_local_ai(&app);
    }
    Ok(())
}

/// Stops the download of the AI on this computer; the next one resumes.
#[tauri::command]
#[specta::specta]
pub fn hikaya_local_ai_cancel() {
    super::local_ai::cancel_install();
}

/// Makes the AI on this computer the one cleanup uses, with Hikaya's prompt.
#[tauri::command]
#[specta::specta]
pub fn hikaya_local_ai_use(app: AppHandle) -> Result<(), String> {
    if !super::local_ai::status().installed {
        return Err("the AI on this computer is not downloaded yet".into());
    }
    use_local_ai(&app);
    Ok(())
}

fn use_local_ai(app: &AppHandle) {
    let mut settings = crate::settings::get_settings(app);
    settings.post_process_enabled = true;
    settings.post_process_provider_id = super::local_ai::PROVIDER_ID.to_string();
    settings.post_process_models.insert(
        super::local_ai::PROVIDER_ID.to_string(),
        super::local_ai::MODEL.to_string(),
    );
    settings.post_process_selected_prompt_id = Some(super::cleanup::PROMPT_ID.to_string());
    crate::settings::write_settings(app, settings);
    for (setting, value) in [
        ("post_process_enabled", serde_json::json!(true)),
        (
            "post_process_provider_id",
            serde_json::json!(super::local_ai::PROVIDER_ID),
        ),
    ] {
        let _ = app.emit(
            "settings-changed",
            serde_json::json!({ "setting": setting, "value": value }),
        );
    }
    // Loads the model now, so the next dictation does not wait for it.
    std::thread::spawn(|| {
        if let Err(e) = super::local_ai::ensure_running() {
            log::warn!("The local AI did not start: {e:#}");
        }
    });
}

/// How many voice samples are kept, and where.
#[tauri::command]
#[specta::specta]
pub fn hikaya_voice_samples(app: AppHandle) -> Result<super::voice::VoiceSamples, String> {
    super::voice::summary(&app).map_err(text_error)
}

/// Opens the folder of voice samples.
#[tauri::command]
#[specta::specta]
pub fn hikaya_open_voice_folder(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = super::voice::folder(&app).map_err(text_error)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<String>)
        .map_err(|e| e.to_string())
}
