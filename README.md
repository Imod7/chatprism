# chatprism

A small, fast, native-Rust tool to **browse your exported AI chat conversations**.
The name is a prism metaphor: one undifferentiated export file gets *split into its
parts* — conversations → messages → content blocks. It starts with Claude's
`conversations.json` format; the name leaves room for other providers later.

## Status

**GUI shell exists; message view coming next.** The project has moved past its CLI
preview into the early GUI:

- ✅ **Steps 0–3** — tolerant `serde` model, `LoadError`, the loader (array *or* single,
  array-of-conversations or a lone object, skip-malformed-don't-crash), the synthetic
  fixture, and the `--stats` CLI.
- ✅ **Steps 4a–4c** — a native **egui/eframe** window: a left **sidebar** listing every
  conversation (title + date, click to select) and a central panel that names the
  selected conversation and its message count.
- ⬜ **Step 5 (next)** — the central panel renders the actual messages + content blocks.
  Today it shows a *placeholder* ("message detail view arrives in Step 5").

All 28 unit tests pass; `cargo build`, `cargo clippy … -D warnings`, and
`cargo fmt --check` are clean.

The window is **immediate-mode** and reads only the loaded in-memory data — the loader
stays UI-agnostic, so the parsing half is fully testable with no window and no real data.

## Usage

No build step in the way of `cargo run`; with no path argument it falls back to the
bundled synthetic fixture, so `cargo run` "just works" in the repo and opens the window.

```bash
# Open the GUI on the bundled fixture (a real export is never committed)
cargo run

# Open the GUI on a specific export, passed as a CLI argument
cargo run -- /path/to/conversations.json

# Instead of a window, print a pre-UI report and exit: count + block-type histogram
cargo run -- --stats /path/to/conversations.json
```

`--stats` (the CLI mode) prints the conversation count, any skipped (unparseable) entries,
and a content-block-type histogram, most-common-first; malformed entries are skipped (and
listed), never fatal. A run *without* `--stats` opens the GUI instead; with `--stats`, the
fixture output looks like:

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
- Dependencies: `eframe = "0.32"` (the egui GUI; re-exports `egui` via `eframe::egui`),
  `serde = { features = ["derive"] }`, `serde_json`.
- Strict policy: `unsafe_code = "forbid"`, clippy `pedantic` enabled.
- Layout: `main.rs` (CLI parse + GUI/`--stats` dispatch), `model.rs` (tolerant parser),
  `loader.rs` (read + parse, skip-malformed), `error.rs` (the one `LoadError`), and
  `ui/` (the `ChatPrismApp` egui shell).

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

- ✅ Native GUI: the window + master/detail **sidebar** (Steps 4a–4c).
- ⬜ **Next (Step 5):** render messages + content blocks in the central panel
  (`text`, `thinking`, `voice_note`, `tool_use`, `tool_result`, citations, code fences;
  collapsible thinking/tool blocks).
- Markdown + syntax-highlighted code, live full-text search.
- Polish: star filter, sort, dark theme, keyboard shortcuts.
- Other providers (ChatGPT, …) via small loader adapters.

## Demo

<video controls width="800" src="docs/gui-demo.mp4"></video>
