# Cleanup prompt regression test

Checks that AI cleanup of a dictation never translates mixed English/French text, answers a
question, or obeys an instruction inside the transcript (issue #6).

```bash
python3 eval/cleanup/run.py                          # Hikaya's prompt, local Ollama, qwen3:4b-instruct
python3 eval/cleanup/run.py --model <model> --base-url http://127.0.0.1:11434/v1
python3 eval/cleanup/run.py --prompt some-other-prompt.txt
```

It needs only Python 3 and an OpenAI-compatible endpoint. Each case in `cases.json` lists phrases
that must survive (`keep`) and phrases that must not appear (`drop`). The script sends the raw
transcript, as the app does for a custom provider. It does **not** run Hikaya's own steps around
the model:

- before the model, fillers are already removed in code (`hikaya-core::fillers`);
- after the model, a cleanup that brought in too many new words is rejected and the text is
  pasted as spoken (`hikaya-core::faithful`).

So a `FAIL` here means "the model got it wrong", not "the user got wrong text".

## Results so far

`--guard` also runs the app's faithfulness check (`hikaya-core::faithful`, through
`cargo run --example faithful`). It reports what the user gets: a cleanup the check rejects is
pasted as spoken, so a rejected failure costs the cleanup, not the text.

Measured on 2026-11-29 with `qwen3:4b-instruct` (Q4, CPU), temperature 0, on the 20 cases then in
the set and 5 more written afterwards to check the change on text it was not tuned on:

| Prompt                                                 | 20 cases | 5 new cases | Pasted as spoken |
| ------------------------------------------------------ | -------- | ----------- | ---------------- |
| v5: instructions first, transcript last, EN→FR example | 19 / 20  | 5 / 5       | 0 of 25          |
| v4: transcript first (`cleanup_prompt.v4.txt`)         | 14 / 20  | 3 / 5       | 8 of 25          |

v4's failures were all translations of one half of a mixed sentence, or of a short English
sentence into French; the guard caught every one. v5's one failure (`vocab-person-name`) leaves
"a med" as spoken; no wrong text reached the user with either prompt.

Other models with prompt v5, on the same 25 cases (2026-11-30, CPU, temperature 0), to choose
what to recommend for a laptop GPU:

| Model                 | Passed  | Wrong text kept by the guard | Pasted as spoken |
| --------------------- | ------- | ---------------------------- | ---------------- |
| `qwen3:4b-instruct`   | 24 / 25 | 0                            | 0                |
| `qwen2.5:7b-instruct` | 21 / 25 | 2                            | 2                |
| `gemma3:4b`           | 20 / 25 | 2                            | 3                |

The larger or different models translated or dropped a mixed sentence's joining word ("and the
invoice" became "et l'invoice"), and one kept an "euh". `qwen3:4b-instruct` stays the
recommendation.

Earlier, on the first 12 cases:

Measured on 2026-11-16 with `qwen3:4b-instruct` (Q4, CPU, Ollama 0.40.16), temperature 0.

| Prompt                                            | Original 12 | Vocabulary 3 |
| ------------------------------------------------- | ----------- | ------------ |
| Hikaya, with the vocabulary as a separate section | 7 / 12      | 2 / 3        |
| Hikaya, with the vocabulary as a numbered rule    | 6 / 12      | 2 / 3        |
| Hikaya, before the vocabulary                     | 7 / 12      | not run      |
| Handy's default prompt                            | 6 / 12      | not run      |
| A shorter "copy the transcript" variant           | 6 / 12      | not run      |

The vocabulary (custom words plus rule replacements) fixes spellings such as "git hub" →
"GitHub" and "clod code" → "Claude Code" without forcing them into unrelated sentences. As a
numbered rule it made the model drop words from a plain English sentence, so it is a separate
section. Names the model still misses ("a med" → "Ahmed") are what replacement rules are for;
those run before the model.

A 4B model translates one half of a mixed sentence about half the time, whatever the wording.
Every translated or rewritten output from these runs is in the unit tests of
`crates/hikaya-core/src/faithful.rs`, and the check rejects all of them. Larger models on a GPU
have not been measured yet.
