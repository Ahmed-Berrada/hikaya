# Training the speech model on your voice

Hikaya's dictionary and rules fix most words it gets wrong, at once and without training. When a
word keeps coming out wrong anyway (your accent, a name, jargon), the speech model itself can be
fine-tuned on your voice, on your own computer. Nothing leaves it.

## 1. Collect samples

In Hikaya, **Learning → Train on your voice**, turn on **Keep the dictations I correct for
training**. From then on, each dictation you correct, in History or right where Hikaya typed it,
is kept: its recording and the corrected text go to the `hikaya-voice` folder in Hikaya's data
(on Windows `%APPDATA%\com.ahmedberrada.hikaya\hikaya-voice`). **Open the folder** shows it.

A few hundred corrected dictations make a difference. About one in ten is set aside and never
trained on, to measure the result fairly.

## 2. Measure

Standard Python, nothing to install:

```powershell
python train\voice\measure.py "$env:APPDATA\com.ahmedberrada.hikaya\hikaya-voice"
```

It prints the word error rate of the model you used, on the dictations you corrected (so on the
hard ones: the rate on everything you say is lower).

## 3. Fine-tune (RTX GPU)

Once, with [uv](https://docs.astral.sh/uv/) (`winget install astral-sh.uv`):

```powershell
uv venv --python 3.12 $HOME\.cache\hikaya-train\venv
$py = "$HOME\.cache\hikaya-train\venv\Scripts\python.exe"
uv pip install --python $py --index-url https://download.pytorch.org/whl/cu128 torch
uv pip install --python $py transformers peft soundfile safetensors gguf numpy sentencepiece
```

Then, from this repository:

```powershell
& $py train\voice\finetune_whisper.py "$env:APPDATA\com.ahmedberrada.hikaya\hikaya-voice" `
    --base openai/whisper-large-v3-turbo --out my-voice
```

It trains a LoRA adapter (a few minutes for a few hundred samples on an RTX 4070), merges it, and
converts the model with [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp)'s own
converter, fetched once at the version the app uses. The result is `my-voice\my-voice.gguf`.

`--base` is the Whisper model to start from; use the one you dictate with (`openai/whisper-small`,
`openai/whisper-large-v3-turbo`, …). Parakeet models are not covered yet.

## 4. Compare, then use it

```powershell
python train\voice\measure.py "$env:APPDATA\com.ahmedberrada.hikaya\hikaya-voice" `
    --model my-voice\my-voice.gguf --bin "<path to Hikaya's .exe>"
```

(The Start menu entry → Open file location shows where the `.exe` is.) It runs the new model on
the samples training never saw and prints its rate next to the model you used. If it is lower,
copy `my-voice.gguf` into `%APPDATA%\com.ahmedberrada.hikaya\models`, then choose **my-voice** in
Hikaya's **Models**.

## Checked

On 2026-12-06, the whole chain ran on Linux on the CPU with `openai/whisper-tiny` and 24
synthetic samples (Piper voices reading French and English sentences with "Hikaya", recorded as
heard "Rikaya"): training lowered the loss from 1.3 to 0.7, the converter wrote a 146 MB GGUF,
and Hikaya's own headless mode loaded it and transcribed the held-out sample with no error. That
shows the pipeline works; how much it helps on a real voice is what step 4 measures.
