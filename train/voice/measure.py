#!/usr/bin/env python3
"""How well the speech model understands you, from the dictations you corrected.

Hikaya keeps each dictation you correct when "Keep the dictations I correct
for training" is on (Learning). Each sample holds what the model heard and
what you meant, so the word error rate of the model you used is known at
once, without running anything:

    python train/voice/measure.py "%APPDATA%/com.ahmedberrada.hikaya/hikaya-voice"

To compare another model (such as one fine-tuned on these samples), it is
run on the held-out samples, which training never sees:

    python train/voice/measure.py <folder> --model my-voice.gguf --bin <path to hikaya.exe>

These samples are dictations you corrected, so they are the hard ones: the
rate is higher than on everything you dictate. What matters is how much a
candidate lowers it on the held-out samples.
"""

import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]


def _wer_module():
    """The scoring of eval/wer, so both measure words the same way."""
    spec = importlib.util.spec_from_file_location("hikaya_wer", ROOT / "eval/wer/run.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


WER = _wer_module()


def load(folder):
    """The samples, newest line per recording, in the order first seen."""
    folder = pathlib.Path(folder)
    newest = {}
    with open(folder / "samples.jsonl", encoding="utf-8") as lines:
        for line in lines:
            line = line.strip()
            if not line:
                continue
            sample = json.loads(line)
            if (folder / sample["audio"]).is_file():
                newest[sample["audio"]] = sample
    return [dict(s, path=folder / s["audio"]) for s in newest.values()]


def held_out(sample):
    """About one sample in ten, always the same ones, is kept out of training."""
    return int(hashlib.sha1(sample["audio"].encode()).hexdigest(), 16) % 10 == 0


def rate(pairs):
    total_errors = total_words = 0
    for reference, hypothesis in pairs:
        e, n = WER.errors(reference, hypothesis)
        total_errors += e
        total_words += n
    return (total_errors / total_words if total_words else float("nan")), total_words


def run_model(model, samples, binary):
    """Transcribes each sample with the app's headless mode and `model`
    (a .gguf file); returns the texts, None where it failed."""
    model = pathlib.Path(model).resolve()
    env = dict(os.environ)
    texts = []
    with tempfile.TemporaryDirectory(prefix="hikaya-voice-") as tmp:
        data = pathlib.Path(tmp) / "xdg/com.ahmedberrada.hikaya"
        (data / "models").mkdir(parents=True)
        shutil.copy(model, data / "models" / model.name)
        (data / "settings_store.json").write_text(
            json.dumps({"settings": {"selected_language": "auto", "spoken_languages": ["en", "fr"]}})
        )
        env["XDG_DATA_HOME"] = env["APPDATA"] = str(pathlib.Path(tmp) / "xdg")
        for sample in samples:
            run = subprocess.run(
                [str(binary), "-f", str(sample["path"]), "--model", model.stem, "--json"],
                env=env, capture_output=True, text=True, timeout=600,
            )
            line = next((l for l in run.stdout.splitlines() if l.startswith("{")), None)
            texts.append(json.loads(line)["text"] if run.returncode == 0 and line else None)
    return texts


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("folder", type=pathlib.Path, help="the hikaya-voice folder")
    parser.add_argument("--model", type=pathlib.Path, help="a .gguf to run on the held-out samples")
    parser.add_argument("--bin", type=pathlib.Path, default=ROOT / "src-tauri/target/debug/handy",
                        help="the Hikaya app (hikaya.exe on Windows)")
    parser.add_argument("--json", type=pathlib.Path, help="also write the results here")
    args = parser.parse_args()

    samples = load(args.folder)
    if not samples:
        sys.exit("No samples yet: turn on keeping corrected dictations in Learning, then correct some.")
    test = [s for s in samples if held_out(s)]
    results = {"samples": len(samples), "held_out": len(test)}

    wer_all, words = rate((s["text"], s["heard"]) for s in samples)
    wer_test, _ = rate((s["text"], s["heard"]) for s in test)
    results["heard_wer"] = round(wer_all, 4)
    results["heard_wer_held_out"] = round(wer_test, 4)
    print(f"{len(samples)} samples ({words} words), {len(test)} held out")
    print(f"The model you used: {wer_all:.1%} word error rate ({wer_test:.1%} on the held-out samples)")

    if args.model:
        if not test:
            sys.exit("No held-out samples yet; correct more dictations first.")
        texts = run_model(args.model, test, args.bin)
        ok = [(s["text"], t) for s, t in zip(test, texts) if t is not None]
        failed = len(texts) - len(ok)
        wer_model, _ = rate(ok)
        before, _ = rate((s["text"], s["heard"]) for s, t in zip(test, texts) if t is not None)
        results.update(model=args.model.name, model_wer_held_out=round(wer_model, 4),
                       heard_wer_same_samples=round(before, 4), failures=failed)
        print(f"{args.model.name}: {wer_model:.1%} on the held-out samples, against {before:.1%} "
              f"for the model you used{f' ({failed} failed)' if failed else ''}")
    if args.json:
        args.json.write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main()
