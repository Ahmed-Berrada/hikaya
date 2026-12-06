#!/usr/bin/env python3
"""Fine-tune a Whisper model on your voice, then convert it for Hikaya.

Trains a LoRA adapter on the dictations you corrected (see measure.py), merges
it into the model, and converts the result to the GGUF file Hikaya's speech
engine (transcribe.cpp) loads. Drop that file into Hikaya's `models` folder
and pick it in Models. Everything runs on your computer; with an RTX 40-series
GPU it takes minutes for a few hundred samples.

    python train/voice/finetune_whisper.py <hikaya-voice folder> --out my-voice

Then compare it with the model you use, on samples training never saw:

    python train/voice/measure.py <hikaya-voice folder> --model my-voice/my-voice.gguf --bin <hikaya.exe>

Dependencies: torch, transformers, peft, soundfile, safetensors, gguf (see
README.md for a one-line uv command).
"""

from __future__ import annotations

import argparse
import json
import pathlib
import random
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from measure import held_out, load  # noqa: E402

# transcribe.cpp at the version the app embeds (src-tauri/Cargo.toml), for
# its converter.
TRANSCRIBE_CPP = "https://github.com/handy-computer/transcribe.cpp"
TRANSCRIBE_CPP_TAG = "v0.5.0"

FRENCH = set("le la les des du une est et que qui pour pas dans sur avec on je tu nous vous il elle "
             "ce ça mais ou donc aussi très c'est j'ai qu'on au aux en se ne mon ton".split())
ENGLISH = set("the and is are to of that you it we for not with this have be was they what so but "
              "on in i my your can will do it's i'm there about just if".split())


def language(text: str) -> str:
    """French or English, from the most common words (as hikaya-core does)."""
    words = text.lower().replace("’", "'").split()
    french = sum(w in FRENCH for w in words)
    english = sum(w in ENGLISH for w in words)
    return "fr" if french >= english else "en"


def converter(cache: pathlib.Path) -> pathlib.Path:
    """transcribe.cpp's convert-whisper.py, fetched once at the pinned tag."""
    repo = cache / f"transcribe.cpp-{TRANSCRIBE_CPP_TAG}"
    if not (repo / "scripts/convert-whisper.py").exists():
        subprocess.run(["git", "clone", "--depth", "1", "--branch", TRANSCRIBE_CPP_TAG,
                        TRANSCRIBE_CPP, str(repo)], check=True)
    return repo / "scripts/convert-whisper.py"


# Files fine-tuning does not change, copied as the base model has them: the
# converter reads these names, which newer transformers no longer write.
UNCHANGED = ["preprocessor_config.json", "tokenizer.json", "tokenizer_config.json",
             "vocab.json", "merges.txt", "added_tokens.json", "special_tokens_map.json",
             "normalizer.json"]


def copy_unchanged_files(base: str, out: pathlib.Path) -> None:
    import shutil

    folder = pathlib.Path(base)
    if not folder.is_dir():
        from huggingface_hub import snapshot_download

        folder = pathlib.Path(snapshot_download(base, allow_patterns=UNCHANGED))
    for name in UNCHANGED:
        if (folder / name).exists():
            shutil.copy(folder / name, out / name)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("folder", type=pathlib.Path, help="the hikaya-voice folder")
    parser.add_argument("--base", default="openai/whisper-large-v3-turbo",
                        help="the Whisper model to start from (a Hugging Face id or folder)")
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("my-voice"))
    parser.add_argument("--epochs", type=int, default=3)
    parser.add_argument("--batch", type=int, default=8)
    parser.add_argument("--lr", type=float, default=1e-4)
    parser.add_argument("--rank", type=int, default=32, help="LoRA rank")
    parser.add_argument("--max-steps", type=int, default=0, help="stop early (for a quick check)")
    parser.add_argument("--cache", type=pathlib.Path,
                        default=pathlib.Path.home() / ".cache" / "hikaya-train")
    args = parser.parse_args()

    import soundfile as sf
    import torch
    from peft import LoraConfig, get_peft_model
    from transformers import WhisperForConditionalGeneration, WhisperProcessor

    samples = [s for s in load(args.folder) if not held_out(s)]
    if len(samples) < 2:
        sys.exit("Too few samples to train on yet; correct more dictations first.")
    device = "cuda" if torch.cuda.is_available() else "cpu"
    print(f"Training on {len(samples)} samples ({device})", flush=True)

    processor = WhisperProcessor.from_pretrained(args.base)
    model = WhisperForConditionalGeneration.from_pretrained(args.base, torch_dtype=torch.float32)
    model.config.forced_decoder_ids = None
    model = get_peft_model(model, LoraConfig(
        r=args.rank, lora_alpha=2 * args.rank, lora_dropout=0.05,
        target_modules=["q_proj", "k_proj", "v_proj", "out_proj"],
    ))
    model.print_trainable_parameters()
    model.to(device)

    def batch_of(items: list[dict]) -> dict:
        audio = []
        for item in items:
            wave, rate = sf.read(item["path"], dtype="float32")
            if wave.ndim > 1:
                wave = wave.mean(axis=1)
            if rate != 16000:
                sys.exit(f"{item['path']} is not 16 kHz")
            audio.append(wave)
        features = processor.feature_extractor(audio, sampling_rate=16000,
                                               return_tensors="pt").input_features
        labels = []
        for item in items:
            processor.tokenizer.set_prefix_tokens(language=language(item["text"]), task="transcribe")
            labels.append(processor.tokenizer(item["text"]).input_ids)
        longest = max(len(l) for l in labels)
        padded = torch.full((len(labels), longest), -100, dtype=torch.long)
        for i, ids in enumerate(labels):
            padded[i, : len(ids)] = torch.tensor(ids)
        # The model adds the start token itself when it shifts the labels.
        if (padded[:, 0] == model.config.decoder_start_token_id).all():
            padded = padded[:, 1:]
        return {"input_features": features.to(device), "labels": padded.to(device)}

    optimizer = torch.optim.AdamW([p for p in model.parameters() if p.requires_grad], lr=args.lr)
    scaler = torch.amp.GradScaler(enabled=device == "cuda")
    step = 0
    model.train()
    for epoch in range(args.epochs):
        random.Random(epoch).shuffle(samples)
        for start in range(0, len(samples), args.batch):
            with torch.autocast(device_type=device, enabled=device == "cuda"):
                loss = model(**batch_of(samples[start : start + args.batch])).loss
            scaler.scale(loss).backward()
            scaler.step(optimizer)
            scaler.update()
            optimizer.zero_grad()
            step += 1
            print(f"epoch {epoch + 1} step {step} loss {loss.item():.3f}", flush=True)
            if args.max_steps and step >= args.max_steps:
                break
        if args.max_steps and step >= args.max_steps:
            break

    merged = model.merge_and_unload()
    hf_dir = args.out / "hf"
    # One safetensors file, as the converter expects.
    merged.save_pretrained(hf_dir, safe_serialization=True, max_shard_size="100GB")
    copy_unchanged_files(args.base, hf_dir)
    (args.out / "training.json").write_text(json.dumps({
        "base": args.base, "samples": len(samples), "epochs": args.epochs, "steps": step,
        "rank": args.rank, "lr": args.lr,
    }, indent=2) + "\n")

    gguf = args.out / f"{args.out.name}.gguf"
    script = converter(args.cache)
    # The architecture is the base model's (whisper-large-v3-turbo, ...).
    variant = args.base.rstrip("/").split("/")[-1].lower()
    subprocess.run([sys.executable, str(script), str(hf_dir), str(gguf), "--variant", variant],
                   check=True, cwd=script.parent)
    print(f"\nDone: {gguf}\nCopy it into Hikaya's models folder, then choose it in Models.")


if __name__ == "__main__":
    main()
