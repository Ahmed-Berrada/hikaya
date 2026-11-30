# Speaker diarization

Measures how well a diarization pipeline tells speakers apart, for
[ADR 0005](../../docs/adr/0005-telling-speakers-apart.md). Uses meetings of the AMI corpus (CC BY
4.0) and the word-aligned references published by pyannote; both are downloaded to
`~/.cache/hikaya-eval/diarization`, never into the repository.

```bash
uv run --python 3.12 --with sherpa-onnx --with soundfile --with numpy --with pyannote.metrics \
  python eval/diarization/run.py --meetings ES2004a IS1009a --thresholds 0.9 1.0
```

`run.py` measures sherpa-onnx. `speakrs/` is a small program that runs the pyannote community-1
pipeline natively (no Python, no ONNX Runtime) and prints RTTM; `score.py` scores it:

```bash
cd eval/diarization/speakrs
cargo run --release -- ~/.cache/hikaya-eval/diarization/ES2004a.wav ES2004a > ES2004a.rttm
# On the laptop's RTX 4070 (needs the NVIDIA driver; CUDA libraries load at run time):
cargo run --release --no-default-features --features cuda -- ES2004a.wav ES2004a > ES2004a.rttm
cd ../../.. && uv run --python 3.12 --with pyannote.metrics python eval/diarization/score.py \
  ~/.cache/hikaya-eval/diarization/ES2004a.rttm eval/diarization/speakrs/ES2004a.rttm
```

The audio is fetched by `run.py` on its first run. Results are recorded in the ADR.

## Recognizing a voice from one meeting to the next

`speakrs/src/bin/voiceprint.rs` averages WeSpeaker embeddings (the model the app already
downloads) of each speaker's turns into one voiceprint per meeting, then checks whether the same
person is closest in the other meetings. AMI's ES2004a–d have the same four people, and the
references name them the same way in each; IS1009a has four others, as strangers.

```bash
cd eval/diarization/speakrs
cargo run --release --bin voiceprint -- <speakrs models dir> ~/.cache/hikaya-eval/diarization \
  ES2004a ES2004b ES2004c ES2004d IS1009a
```

Results on 2026-11-30 (CPU), voiceprints of ES2004b–d and IS1009a matched against ES2004a's:

| Turns used                                    | Same person | Strangers' best | Right person first |
| --------------------------------------------- | ----------- | --------------- | ------------------ |
| Reference turns, whole meetings               | 0.81–0.94   | 0.46–0.69       | 12 / 12            |
| speakrs's own turns, first 10 minutes of each | 0.51–0.90   | 0.20–0.70       | 10 / 12            |

With speakrs's turns, naming a voice only when its best score is at least 0.75 and at least 0.10
above the next gave 5 names, all right, named no stranger, and left 7 voices unnamed (mostly ones
with little speech). The threshold was chosen on these same 16 voices, so it needs checking on
other meetings before it is trusted.
