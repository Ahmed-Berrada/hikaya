# Hikaya roadmap

Hikaya (حكاية, Darija for "a story, a telling") is a local-first voice tool built on
[Handy](https://github.com/cjpais/Handy). The app is now called **Psst**; the project, the
repository, the crates and the app identifier keep the name Hikaya. It has three jobs:

1. **Dictate anywhere.** Press a hotkey, speak, and the text is typed into the focused app.
2. **Learn from you.** Your corrections, names and jargon improve later transcriptions.
3. **Keep meeting notes.** Record your mic and system audio, then store a **raw transcript**
   and a **summary** (TL;DR, decisions, action items).

Everything (audio, transcripts, learned data) stays on hardware you own. Nothing goes to a cloud service.

Languages: English, French, and mixed EN/FR (code-switching). LLM work (cleanup and summaries) runs
locally through [Ollama](https://ollama.com).

## Contributing

Development and automated tests run on Linux; Windows installers are built by CI for each release
(see [ADR 0002](../adr/0002-linux-dev-and-hub-archive.md)). To build on Windows yourself, see
[DEV_SETUP_WINDOWS.md](DEV_SETUP_WINDOWS.md).

## Platforms

| Platform    | Status                                                              |
| ----------- | ------------------------------------------------------------------- |
| Windows x64 | Main target. Every release is checked by hand on it.                |
| Linux x64   | Built and tested automatically; used for development.               |
| iPhone      | Nice to have: a web app served by the hub (v0.5), not a native app. |
| macOS       | Not supported. Builds were removed.                                 |
| Windows ARM | Not supported for now (#15).                                        |

## Working method

Ship a small version, use it daily, then fix what hurts. Each phase ends with a tagged release.

## Device roles (see ADRs [0001](../adr/0001-device-topology.md) and [0002](../adr/0002-linux-dev-and-hub-archive.md))

| Device                    | Role                                                                                                                 |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| Desktop/laptop with a GPU | Main client. Dictation, live transcription and summaries run on the local GPU. Keeps a local copy and works offline. |
| Self-hosted hub           | Always-on home server: the complete, encrypted archive, sync between devices, and background jobs as a fallback.     |
| Phone                     | Capture only: a web app over a private network for in-person meetings and voice notes.                               |

## Phases

Status as of 2026-11-30: v0.1–v0.4, phone recording (v0.5), Flow-grade dictation (v0.6) and the
built-in local AI with styles and learning from edits (v0.7) are built and tested on Linux, with
telling speakers apart as a beta; 0.10.1 is the build waiting for the first Windows test. The hub runs on
the owner's home server. Model accuracy is measured in [BASELINE.md](BASELINE.md).

### v0.1: Dictation baseline (done)

- Upstream Handy, rebranded, with EN/FR defaults and Ollama post-processing presets.
- Windows build from CI. Daily use, with issues filed for anything that gets in the way.

### v0.2: Learning loop (done)

- Personal dictionary that biases the STT prompt and the LLM cleanup.
- Correction mining: edit a past dictation, a word-level diff is stored, and a substitution seen
  2 or more times is proposed as a replacement rule.
- Recent corrections become few-shot examples for cleanup. Stats page (WPM, top corrections).

Done: correction mining, rule proposals, replacement rules, EN+FR filler removal, the mixed-language
cleanup prompt with a guard against translation, the user's vocabulary (custom words and rule
replacements) in that prompt, and the stats panel. Left: aliases for the custom-words dictionary.

### v0.3: Hub, vault and sync (done, in 0.2.0)

- Rust (axum) service in Docker, reachable only over a private network (e.g. Tailscale), with
  per-device tokens.
- Encrypted store (SQLCipher and `age`). The hub stays locked after a restart until the passphrase
  is entered; clients queue their data meanwhile.
- Sync for dictations, dictionary and rules from a client-side outbox. Web viewer with search.
- Encrypted backups, with a tested restore.

Done: vault and locked state, device tokens, sync of dictations, rules, corrections and the
custom-words dictionary, search, web viewer, encrypted snapshots in the nightly backup, Docker
deployment on the home server. Audio: meetings sync as text only; phone recordings wait on the
hub as rows of the encrypted database (ADR 0004) and are deleted once transcribed, so `age` is
not needed.

### v0.4: Meetings (done, pending the Windows check)

- Mic and system loopback recorded as separate tracks (you vs. others), written to disk continuously
  so a crash doesn't lose the recording.
- Live chunked transcription, then a final higher-quality pass with diarization.
- **Raw transcript** with timestamps and speakers, plus a **summary** (map-reduce via Ollama) made
  on the GPU client, with the hub as fallback.
- Export to Markdown, TXT and SRT. Audio retention settings. Recording indicator and consent reminder.

Done: two tracks (WASAPI loopback on Windows, PipeWire monitor on Linux), crash-safe segments,
transcription while recording, echo removal, summaries with the configured provider, Markdown and
SRT export, consent reminder (ADR 0003), sync to the hub as text, audio retention, and a tray line
with Stop. Speakers beyond You/Others: a beta, off by default (ADR 0005), to time on the laptop,
for calls and phone recordings, with voice names synced to the hub. Left: the Windows hand check.

### v0.5: Phone capture (recording done)

- Done: the hub's web viewer works on the iPhone (search, unlock, add to home screen).
- Done: recording on the phone (ADR 0004). The viewer's Record tab uploads chunks while it
  records; the hub keeps them encrypted; the desktop app transcribes them on its next sync as
  **Room** lines, summarizes, and the hub then deletes the audio. Tested end to end on Linux
  (`scripts/hikaya/e2e-phone.sh`); still to check on a real iPhone.
- iOS Shortcut: record, send to the hub, copy the result to the clipboard.

### v0.6: Dictation that keeps up with Wispr Flow (done, in 0.5.0)

What still separates Hikaya's dictation from the best cloud tools, all done locally:

- **Voice commands** in English and French: "new line" / "à la ligne", "new paragraph" /
  "nouveau paragraphe", "delete that" / "supprime ça". Done; checked against real speech-to-text
  with `eval/commands/`.
- **The app you dictate into**: noted when a dictation starts (Windows; `crates/hikaya-foreground`),
  so rules scoped to an app apply and the cleanup matches the place: casual in a chat, lowercase
  commands in a terminal, code words kept in an editor. Email and documents keep the default
  cleanup: a line asking for "complete sentences" made the small model translate. Done; to try on
  Windows.
- **Command mode**: select text, hold the command shortcut (Win+Alt+Space by default) and say
  what to do ("make it shorter", "traduis en anglais"); the selection is replaced by the result,
  with the AI model chosen in Post Processing. A result in another language than the text, when no
  translation was asked, is refused. Done; checked with `eval/command/`, to try on Windows.
- **Snippets**: a short spoken cue ("my address", "mon lien calendly") types a saved text, line
  breaks included, synced to the other computers through the hub. Done.

### v0.7: Ready to use, all on this computer (done, in 0.7.0)

- **AI on this computer** (ADR 0006): one download from the main window fetches llama.cpp's server
  and Qwen3-4B-Instruct (2.5 GB, checked by SHA-256); cleanup, command mode and summaries then run
  on the PC's GPU with no Ollama, account or network. Done; the real download is untested here.
- **Styles**: Formal, Casual or Very casual for personal messages, work messages, email and
  everything else, applied in code after the cleanup. Done; to try on Windows.
- **Learning from edits** (Windows): a word the user corrects where Hikaya typed is learned like a
  History correction; the field is read once with UI Automation, never a password field. Done in
  0.8.0; which apps expose their text is to see on Windows.
- Not planned: Wispr Flow's whisper mode for truly whispered speech, which needs models trained
  for it.

## Evaluation data

Accuracy is measured with word error rate (WER) on openly licensed corpora (Mozilla Common Voice,
FLEURS, VoxPopuli; EN and FR) plus the user's own recordings, which are never committed. We don't
train on scraped video platforms; their terms forbid it. Personalization comes from the learning
loop. Fine-tuning is only considered if the benchmarks show a gap.

Fine-tuning on the user's voice is built (ADR 0007): Hikaya can keep the dictations the user
corrects (Learning → Train on your voice, off by default), `train/voice/measure.py` measures the
model on them, and `train/voice/finetune_whisper.py` trains a LoRA adapter on the PC's GPU and
converts the result to a GGUF loaded like any other model. Nothing about training ships in the
app.
