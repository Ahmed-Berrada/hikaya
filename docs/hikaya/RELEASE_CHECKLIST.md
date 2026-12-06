# Release checklist

Automated tests cover the logic and the screens. They cannot press a real hotkey on Windows, hear a
real microphone there, or type into another app. This list is the manual part. It takes about ten
minutes on the Windows machine. Anything that fails becomes an issue before the release is published.

## Before building

- [ ] `main` is green: Rust tests, `hikaya crates`, code quality, Playwright.
- [ ] `scripts/hikaya/e2e-linux.sh` passes on the Linux machine (real audio through the real app).
- [ ] The version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json` is the one being released.

## Install (Windows)

- [ ] Download the `-setup.exe` from the draft release and run it. SmartScreen warns because the
      installer is not code-signed: **More info → Run anyway**.
- [ ] The app is called Hikaya in the Start menu, the window title and the tray.
- [ ] If Handy is also installed, both start and neither shows the other's history or settings.

## First run

- [ ] Onboarding completes: microphone chosen, English and French picked, a model downloaded.
- [ ] Settings → Advanced: the acceleration setting offers the NVIDIA GPU.
- [ ] The main window offers "AI on this computer". Download the AI: the bar moves, about
      2.5 GB, and it ends with "In use for cleanup…". Time it: \_\_\_ min.

## Dictation

Open Notepad and use the transcribe shortcut.

- [ ] An English sentence is typed where the cursor is.
- [ ] A French sentence is typed, in French.
- [ ] A sentence that starts in French and ends in English keeps both languages.
- [ ] "Euh" and "um" said on purpose do not appear.
- [ ] The text also lands in Slack or a browser field, not only Notepad.
- [ ] Time from releasing the key to seeing text, for about ten seconds of speech: \_\_\_ s.
- [ ] With **Whisper Large v3 Turbo** on the GPU: a sentence comes out as words, not a run of
      random tokens in several alphabets. On an Intel iGPU with the Mesa Vulkan driver it does
      (2026-11-28, with transcribe-cpp 0.4.2 and 0.5.0; the CPU is fine). If the NVIDIA GPU does it
      too, switch acceleration to CPU and open an issue.
- [ ] Voice commands: "Hi Sarah, new line, thanks" types two lines; "I'll call you Monday. Delete
      that. I'll call you Tuesday." types only the last sentence; "À la ligne" and "supprime ça" do
      the same in French. "I added a new line of code" stays as words.
- [ ] With the AI cleanup on, dictate "ok sounds good see you tomorrow" into Slack (or Teams): no
      final period. Dictate "git status" into Windows Terminal: it stays lowercase. Learning →
      "Adapt to the app" off: both come out as in Notepad.
- [ ] Command mode: in Notepad, select a long sentence, hold Win+Alt+Space, say "make it shorter":
      the selection is replaced by a shorter one. Select a French sentence and say "translate to
      English": it is replaced in English. With nothing selected, the footer says "No Text
      Selected" and nothing is typed. The clipboard holds what it held before.
- [ ] Snippets: Learning → Snippets, save "my address" with two lines. Dictate "send it to my
      address" into Notepad: both lines are typed. It appears on the hub's other computers after
      a sync.
- [ ] Speakers (beta): Meetings → turn on "Tell speakers apart". Record a call with two or more
      other people for ten minutes and stop. The first time, about 32 MB downloads. Time how long
      until the transcript shows Speaker 1, Speaker 2: \_\_\_ min. Name one: the summary uses it.
      In the log (About → Log Directory), the line "Speakers told apart with Cuda in … s" means
      the GPU was used: \_\_\_ s. "…using the processor" instead: copy the reason into an issue.

## Learning

- [ ] History → pencil: fix a wrong word and save. A line says what was noted.
- [ ] Make the same fix on a second dictation. Learning shows it under "Suggested rules".
- [ ] Accept it. Say the word again: it now comes out right.
- [ ] Add a rule by hand, dictate the pattern, see the replacement. Switch the rule off, dictate again, see the original.

- [ ] Learn from your edits: dictate "send the notes to a med" into Notepad, change "a med" to
      "Ahmed" and wait 30 s (or start the next dictation). Do it twice: Learning suggests
      "a med → Ahmed". Try the same in Outlook \_\_\_, Word \_\_\_, Slack \_\_\_, Teams \_\_\_,
      a browser text box \_\_\_ (works / not).

- [ ] Learning → Train on your voice: turn on keeping. Correct a dictation in History: the count
      goes up by one and Open the folder shows its `.wav`. Then run
      `python train\voice\measure.py "$env:APPDATA\com.ahmedberrada.hikaya\hikaya-voice"`.

## Meetings

- [ ] Meetings → Start recording. Play a YouTube talk through the speakers and speak into the
      microphone (headphones off). "Other people: …" shows the speakers, not "Only your microphone".
- [ ] After about 30 s, lines appear under **Others** (the talk) and **You** (your voice), each in
      its language.
- [ ] Stop. The meeting turns "Done" within a minute; its audio is in the app data folder under
      `meetings/<id>/`.
- [ ] Summarize (needs Ollama): TL;DR, decisions and action items in the meeting's language.
- [ ] Save as Markdown and as SRT; open both files.
- [ ] Dictate while a meeting records: dictation still works, and the meeting goes on.

## Recording on the iPhone (only with the hub)

- [ ] On the iPhone, open the hub page → Record. Allow the microphone, record a minute of talk in
      French and English, Stop. "Everything is uploaded." then "Waiting for your computer".
- [ ] On the laptop, with Hikaya running and connected: within five minutes (or after Sync now) the
      recording shows "Transcribed" on the phone, and the meeting is in Meetings on both, with
      **Room** lines and a summary if Ollama runs.
- [ ] With "Tell speakers apart" on, record two people talking on the phone for two minutes: the
      meeting shows Speaker 1 and Speaker 2 instead of Room. Name one on the laptop, sync: the
      hub page shows the name.
- [ ] Lock the iPhone screen during a recording, unlock it: the recording shows "Interrupted" or
      continues; "Send what was saved" turns what was uploaded into a meeting.

## Sync with the hub (only if Tailscale is running on this machine)

- [ ] Sync → address `https://<hub>.<tailnet>.ts.net`, a device name, the hub passphrase → Connect.
      The status turns to "Up to date" and the existing history is sent.
- [ ] Dictate something; within a few seconds "Nothing waiting to be sent" again.
- [ ] Add a rule here; it appears on another connected device after its next sync.
- [ ] Turn Wi-Fi off, dictate: "Hub unreachable" and a waiting count. Turn it back on: sent.
- [ ] After the hub machine reboots: "Hub locked"; unlock from this screen.

## AI cleanup (the AI on this computer)

- [ ] With the AI downloaded, dictate "euh j'ai poussé le fix sur main and then we ship friday":
      it comes out cleaned, half French and half English, nothing translated. First dictation
      after a start: \_\_\_ s (the model loads); the next ones: \_\_\_ s.
- [ ] Task Manager → GPU: `llama-server.exe` uses the NVIDIA GPU. Quit Hikaya from the tray:
      `llama-server.exe` is gone.
- [ ] Select a paragraph, hold Win+Alt+Space, say "make it shorter": it is replaced.
- [ ] Learning → Adapt to the app: set Personal messages to Very casual. Dictate "Sounds good, see
      you tomorrow." into WhatsApp: "sounds good, see you tomorrow". Into Notepad (Everything
      else, Formal) it keeps its capital and period.
- [ ] Ollama instead (optional): Post Processing → provider Custom (`http://localhost:11434/v1`)
      still works.

## Update and uninstall

- [ ] "Check for updates" answers without an error.
- [ ] Uninstall removes the app; reinstalling keeps history and rules.

## Publish

- [ ] Every box above is ticked, or has an issue linked next to it.
- [ ] Publish the draft release.
