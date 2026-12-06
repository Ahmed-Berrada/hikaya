//! Samples of the user's voice, to fine-tune the speech model on it later
//! (`train/voice/`). Off by default.
//!
//! History keeps only a few recordings, so nothing would build up on its
//! own. When the user corrects a dictation, in History or where Hikaya typed
//! it, and keeping samples is on, the recording is copied to
//! `<app data>/hikaya-voice/samples/` and the corrected words are added to
//! `samples.jsonl`. Nothing here is synced or sent anywhere.

use super::store::LearningStore;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

const DIR: &str = "hikaya-voice";
const LIST: &str = "samples.jsonl";

/// One line of `samples.jsonl`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    /// The recording, relative to the samples folder.
    pub audio: String,
    /// What was said, as the user corrected it.
    pub text: String,
    /// What the speech model heard.
    pub heard: String,
    /// `history` or `edit`.
    pub source: String,
    /// Unix seconds.
    pub created_at: i64,
}

/// What the Learning screen shows.
#[derive(Clone, Debug, Serialize, Type)]
pub struct VoiceSamples {
    /// Recordings kept so far.
    pub count: u32,
    /// The folder they are in.
    pub folder: String,
}

/// The last dictation saved to History: its recording and what the model
/// heard, for an edit made where it was typed.
static LAST_SAVED: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);

/// Notes a dictation as it is saved to History.
pub fn note_saved(audio: PathBuf, heard: &str) {
    if let Ok(mut last) = LAST_SAVED.lock() {
        *last = Some((audio, heard.to_string()));
    }
}

/// The last dictation saved, if any.
pub fn last_saved() -> Option<(PathBuf, String)> {
    LAST_SAVED.lock().ok().and_then(|last| last.clone())
}

pub fn folder(app: &AppHandle) -> Result<PathBuf> {
    Ok(crate::portable::app_data_dir(app)?.join(DIR))
}

fn keeping(app: &AppHandle) -> bool {
    app.try_state::<Arc<LearningStore>>()
        .is_some_and(|store| store.prefs().keep_voice_samples)
}

/// Keeps a corrected dictation, if keeping samples is on. A failure is only
/// logged: the correction itself already worked.
pub fn keep(app: &AppHandle, audio: &Path, heard: &str, text: &str, source: &str) {
    if !keeping(app) {
        return;
    }
    match folder(app).and_then(|dir| save(&dir, audio, heard, text, source)) {
        Ok(()) => log::info!("Kept a voice sample ({source})"),
        Err(e) => log::warn!("Could not keep a voice sample: {e:#}"),
    }
}

/// Copies `audio` into `dir/samples` and appends its line. A recording
/// corrected again gets a new line; the newest line for a file wins.
fn save(dir: &Path, audio: &Path, heard: &str, text: &str, source: &str) -> Result<()> {
    let text = text.trim();
    if text.is_empty() || !audio.is_file() {
        return Ok(());
    }
    let name = audio
        .file_name()
        .context("the recording has no file name")?
        .to_string_lossy()
        .to_string();
    let samples = dir.join("samples");
    std::fs::create_dir_all(&samples).with_context(|| format!("creating {}", samples.display()))?;
    let copy = samples.join(&name);
    if !copy.exists() {
        std::fs::copy(audio, &copy).with_context(|| format!("copying {}", audio.display()))?;
    }
    let line = serde_json::to_string(&Sample {
        audio: format!("samples/{name}"),
        text: text.to_string(),
        heard: heard.trim().to_string(),
        source: source.to_string(),
        created_at: chrono::Utc::now().timestamp(),
    })?;
    let mut list = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(LIST))?;
    writeln!(list, "{line}")?;
    Ok(())
}

/// How many recordings are kept, and where.
pub fn summary(app: &AppHandle) -> Result<VoiceSamples> {
    let dir = folder(app)?;
    Ok(VoiceSamples {
        count: count(&dir),
        folder: dir.to_string_lossy().to_string(),
    })
}

fn count(dir: &Path) -> u32 {
    std::fs::read_dir(dir.join("samples"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "wav"))
                .count() as u32
        })
        .unwrap_or(0)
}

/// What the model heard, with the words the user replaced where Hikaya
/// typed it: the corrected text for the recording. `None` when a replaced
/// word is not in what was heard (the AI cleanup changed it), since the
/// recording's text would then be guesswork.
pub fn correct_heard(heard: &str, typed: &str, corrected: &str) -> Option<String> {
    let substitutions = hikaya_core::corrections::extract_substitutions(typed, corrected);
    if substitutions.is_empty() {
        return None;
    }
    let mut text = heard.to_string();
    for substitution in &substitutions {
        let rule = hikaya_core::rules::Rule::new(&substitution.from, &substitution.to);
        let fixed = hikaya_core::rules::apply_rules(&text, std::slice::from_ref(&rule), None);
        if fixed == text {
            return None;
        }
        text = fixed;
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corrected_recording_is_copied_and_listed() {
        let dir = tempfile::tempdir().expect("dir");
        let audio = dir.path().join("handy-1.wav");
        std::fs::write(&audio, b"RIFF").expect("wav");
        let out = dir.path().join("voice");
        save(
            &out,
            &audio,
            "send it to a med",
            "Send it to Ahmed",
            "history",
        )
        .expect("save");
        save(
            &out,
            &audio,
            "send it to a med",
            "Send it to Ahmed.",
            "history",
        )
        .expect("again");
        assert_eq!(count(&out), 1, "one recording, corrected twice");
        let lines: Vec<Sample> = std::fs::read_to_string(out.join(LIST))
            .expect("list")
            .lines()
            .map(|l| serde_json::from_str(l).expect("json"))
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].audio, "samples/handy-1.wav");
        assert_eq!(lines[1].text, "Send it to Ahmed.");
        assert_eq!(lines[1].heard, "send it to a med");
        assert!(out.join("samples/handy-1.wav").exists());
    }

    #[test]
    fn nothing_is_kept_without_text_or_audio() {
        let dir = tempfile::tempdir().expect("dir");
        let out = dir.path().join("voice");
        save(&out, &dir.path().join("missing.wav"), "a", "b", "edit").expect("no audio");
        let audio = dir.path().join("x.wav");
        std::fs::write(&audio, b"RIFF").expect("wav");
        save(&out, &audio, "a", "   ", "edit").expect("no text");
        assert_eq!(count(&out), 0);
    }

    #[test]
    fn an_edit_where_typed_corrects_what_was_heard() {
        assert_eq!(
            correct_heard(
                "send the notes to a med before noon",
                "Send the notes to a med before noon.",
                "Send the notes to Ahmed before noon",
            )
            .as_deref(),
            Some("send the notes to Ahmed before noon")
        );
        // The cleanup rewrote the words the user fixed: no sample.
        assert_eq!(
            correct_heard(
                "uh send it to a med",
                "Send it to Amed.",
                "Send it to Ahmed."
            ),
            None
        );
    }
}
