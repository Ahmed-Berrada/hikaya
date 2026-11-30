# 0006: A built-in local AI for cleanup, command mode and summaries

- Status: accepted (2026-11-30)
- Deciders: Ahmed BERRADA

## Context

Hikaya's AI cleanup, command mode and meeting summaries call an OpenAI-compatible endpoint. Until
now that meant installing Ollama, pulling a model and filling in the Post Processing settings by
hand, and cleanup was off by default. Wispr Flow, which Hikaya replaces, cleans up dictation as
soon as it is installed. The owner wants the same, with everything staying on the computer.

## Options

| Option                                                      | For                                                       | Against                                                                                    |
| ----------------------------------------------------------- | --------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| Keep Ollama as a separate install                           | Nothing to build                                          | Two apps to install and configure; not ready to use                                        |
| Link llama.cpp into the app (`llama-cpp-2`)                 | One process                                               | A second copy of `ggml` beside whisper.cpp's (symbol clashes); longer, GPU-specific builds |
| Run llama.cpp's own `llama-server`, downloaded on first use | Official builds per platform; OpenAI-compatible; no clash | A second process to start and stop; a download on first use                                |

## Decision

Hikaya downloads, on first use and with the user's consent, two pinned files:

- `llama-server` from llama.cpp's v1.0.0 build (`b12359`, MIT): the Vulkan build on Windows (any
  recent NVIDIA, AMD or Intel GPU, falling back to the CPU), the CPU build on Linux;
- Qwen3-4B-Instruct-2507 Q4_K_M (Apache 2.0, about 2.5 GB), the model that scored best on
  `eval/cleanup` and the one Ollama's `qwen3:4b-instruct` is.

Each file is streamed to disk and checked against its SHA-256 before it is used. The server runs
on `127.0.0.1` on a free port, only while Hikaya runs, and is offered as the provider
**"On this computer"**. Once the download is done, cleanup is turned on with it unless the user
already chose another provider.

## Consequences

- Dictation is cleaned up after a one-time 2.5 GB download, with no other app and no account.
- Nothing leaves the computer: the server listens on loopback only.
- The VRAM use (about 3 GB with the model on the GPU) is shared with speech-to-text; an 8 GB card
  holds both.
- Updating llama.cpp or the model is a change of the pinned names and hashes, in a release.
- Ollama and the other providers stay available for those who prefer them.
