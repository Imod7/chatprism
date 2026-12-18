# chatprism

A small, fast, native-Rust tool to **browse your exported AI chat conversations**.
The name is a prism metaphor: one undifferentiated export file gets *split into its
parts* — conversations → messages → content blocks. It starts with Claude's
`conversations.json` format; the name leaves room for other providers later.

## Status

**Full message view, markdown + code highlighting, and live search.** The project has
moved past its CLI preview into a working browsing GUI:

- ✅ **Data layer** — tolerant `serde` model, `LoadError`, the loader (array *or* single,
  array-of-conversations or a lone object, skip-malformed-don't-crash), the synthetic
  fixture, and the `--stats` CLI.
- ✅ **GUI shell** — a native **egui/eframe** window: a left **sidebar** listing every
  conversation (title + date, click to select) and a central panel that names the
  selected conversation and its message count.
- ✅ **Message view** — the central panel renders the selected conversation's messages:
  a sender badge + timestamp per message, then each content block — `text` as
  **markdown** (bold/italic/inline code/headings, no raw `**`/`#`), `thinking` and
  `tool_use`/`tool_result` as **collapsible JSON** (collapsed by default, expandable on
  click), `voice_note` transcripts, citation **footnotes**, and any *unrecognised* block
  shown by its own type + raw JSON (never silently dropped).
- ✅ **Code highlighting** — fenced code inside `text` blocks is **syntax-highlighted**
  (a `syntect` `Highlighter` cached once, not rebuilt per frame).
- ✅ **Live full-text search** — a search box in the sidebar filters the conversation
  list as you type (case-insensitive; matches a title, an optional summary, or any
  message/block text, including a block's raw JSON).

All 51 unit tests pass; `cargo build`, `cargo clippy … -D warnings`, and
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
listed), never fatal. A run *without* `--stats` opens the GUI instead, where the sidebar's
search box filters the conversation list live (typing narrows it; an empty box shows all);
with `--stats`, the fixture output looks like:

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
  `serde = { features = ["derive"] }`, `serde_json`, `syntect = "5.3.0"` (syntax
  highlighting), `pulldown-cmark = "0.13"` (the markdown event stream).
- Strict policy: `unsafe_code = "forbid"`, clippy `pedantic` enabled.
- Layout: `main.rs` (CLI parse + GUI/`--stats` dispatch), `model.rs` (tolerant parser + the
  `search_text` flattener), `loader.rs` (read + parse, skip-malformed), `error.rs` (the one
  `LoadError`), `search.rs` (`matches_query`, the live-filter predicate), `render/` (the
  cached `syntect` `Highlighter`), and `ui/` (the `ChatPrismApp` egui shell + the
  `pulldown-cmark`-backed `markdown` renderer).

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

- ✅ Native GUI: the window + list/detail **sidebar**.
- ✅ Message view: render messages + content blocks in the central panel (`text`,
  `thinking`, `voice_note`, `tool_use`, `tool_result`, citations, code fences;
  collapsible thinking/tool blocks, citation footnotes).
- ✅ Markdown + syntax-highlighted code, and live full-text search.
- Other providers (ChatGPT, …) via small loader adapters.

## Demo

<div align="left">
  <img src="docs/gui-demo.gif" alt="Full-screen GUI walkthrough" width="480" />
</div>
