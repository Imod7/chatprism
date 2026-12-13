# chatprism

A small, fast, native-Rust tool to **browse your exported AI chat conversations**.
The name is a prism metaphor: one undifferentiated export file gets *split into its
parts* — conversations → messages → content blocks. It starts with Claude's
`conversations.json` format; the name leaves room for other providers later.

## Status

Pre-GUI. Today it is a **tolerant loader + a `--stats` CLI preview** — no window yet.
A native GUI (egui) is the next piece.

## Usage

No build step in the way of `cargo run`; it falls back to a bundled synthetic fixture,
so `cargo run` "just works" in the repo.

```bash
# Preview the bundled fixture (a real export is never committed)
cargo run

# Preview a specific export, passed as a CLI argument
cargo run -- --stats /path/to/conversations.json
```

`--stats` prints the conversation count and a content-block-type histogram; malformed
entries are skipped (and listed), never fatal:

```text
chatprism 0.1.0: 2 conversation(s) from testdata/test-conversations.json
  4 message(s); content blocks by type:
      3  text
      1  thinking
      1  tool_result
      1  tool_use
      1  unknown
      1  voice_note
```

## How parsing works

- **Array *or* single.** Reads a top-level JSON array of conversations, or a single
  conversation object.
- **Tolerant.** Unknown fields are ignored; unrecognised content-block types degrade to
  a raw fallback, so a large real-world export never fails to load.
- **Skip, don't crash.** Malformed entries are skipped and reported with a reason; the
  rest of the file still loads.

## Safety

Real exports are **never committed** — they are passed only as a CLI argument. The
committed `testdata/test-conversations.json` is a small, synthetic fixture.

## Development

- **Edition 2024**, `rust-version = "1.85"`.
- Dependencies: `serde`, `serde_json` only.
- Strict policy: `unsafe_code = "forbid"`, clippy `pedantic` enabled.

```bash
cargo build
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

## How this was written

Authored with an AI coding agent, **`pi`**, driving a **local Ollama** model - no cloud API key.

- **Model:** Qwen 3.8 (~27.8B parameters)
- **Provider:** Ollama, run on local machine, reasoning level `medium`
- **Agent:** `pi` coding agent; web search via Ollama's `@ollama/pi-web-search` add-in
- **Steering:** the agent was guided by a curated set of Rust **skills** (reusable instruction
  sets the human selects as the work proceeds) — *debugging*, *idioms*, *testing*,
  *toolchain/CI*, *code-review* — so its choices stay on conventional, idiomatic Rust
  rather than the model's default guesses
- **Host:** macOS

The agent proposes and writes the changes; **each change is reviewed by the human author
and gated on a green local `build` / `clippy` / `test` before it is kept** — the local
toolchain, not the model, is the arbiter of correctness.

## Roadmap

- Native GUI: master/detail list, then render messages + content blocks.
- Markdown + syntax-highlighted code, live full-text search.
- Other providers (ChatGPT, …) via small loader adapters.
