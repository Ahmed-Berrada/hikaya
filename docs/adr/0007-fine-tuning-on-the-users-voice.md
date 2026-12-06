# 0007: Fine-tuning the speech model on the user's voice

- Status: accepted (2026-12-06)
- Deciders: Ahmed BERRADA

## Context

The owner asked whether Hikaya can be trained on what they say. Hikaya already adapts without
training: custom words, replacement rules learned from corrections (in History, and where Hikaya
typed, #86), and a cleanup prompt that knows the user's vocabulary. Those fix most names
and terms at once. A voice, an accent or a word the model never hears right is beyond them.

History keeps only a few recordings by default, so no training data builds up on its own.

## Decision

- **Collect, opt-in:** a Learning switch (off by default) keeps each dictation the user corrects,
  its recording and corrected text, in `<app data>/hikaya-voice/`. Corrections are the useful
  examples: the user's voice with a verified text. Nothing is synced to the hub.
- **Measure first:** `train/voice/measure.py` gives the error rate at once from what the model
  heard against what the user meant, and compares a candidate model on held-out samples (one in
  ten, chosen by a hash of the file name, never trained on).
- **Train on the user's GPU:** `train/voice/finetune_whisper.py` trains a LoRA adapter on a
  Whisper model, merges it and converts it with transcribe.cpp's own converter, at the version the
  app embeds, to a GGUF the app loads as a custom model. No change to the app's engine.
- **Not covered yet:** Parakeet (NeMo training and its converter). Whisper is what the owner uses.

## Consequences

- Fine-tuning is a deliberate step the user runs and checks, not something the app does in the
  background; a model that does not lower the measured rate is simply not used.
- Samples are personal recordings: they stay in the app data folder, outside the repository and
  the hub, and the panel says so.
- The scripts depend on Python and PyTorch, kept out of the app.
