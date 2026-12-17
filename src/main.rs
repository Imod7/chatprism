//! # chatprism
//!
//! A small native viewer for exported AI chat conversations — a *prism* that splits
//! one flat export into its parts: conversations, messages, and content blocks.
//!
//! It starts with Claude's `conversations.json` (the name leaves room for other
//! providers). By default it opens an egui window; `--stats` prints a conversation /
//! message count and exits instead.

mod error;
mod loader;
// Model members aren't all consumed yet — the GUI and `--stats` read only a slice of
// them. The module-level `allow` covers the rest;
#[allow(dead_code)]
mod model;
// The syntax-highlighting engine is built here; it is consumed by the markdown
// renderer and `ChatPrismApp` once that wiring lands.
#[allow(dead_code, unused_imports)]
mod render;
mod ui;

use std::collections::BTreeMap;

use crate::loader::{Loaded, load};
use crate::ui::ChatPrismApp;

/// Parse the CLI, load the export, then route to the GUI or the `--stats` report.
///
/// With no positional argument the synthetic test fixture is used, so `cargo run`
/// opens a window straight away. When `--stats` is present, a count is printed to
/// stdout and the process exits without opening a window.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Skip args[0] (the program name); everything after is user input.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let want_stats = args.iter().any(|arg| arg == "--stats");

    let path = args
        .iter()
        .find(|arg| !arg.starts_with('-'))
        .cloned()
        .unwrap_or_else(|| "testdata/test-conversations.json".into());

    // Load first so a missing or malformed *file* reports before a window opens — and
    // so the GUI can render the data it just loaded.
    let loaded = load(&path)?;

    if want_stats {
        print_stats(&loaded, &path);
        return Ok(());
    }

    eframe::run_native(
        "chatprism",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::new(ChatPrismApp::new(loaded.conversations)))),
    )?;

    Ok(())
}

/// Print a pre-UI preview of a loaded export: the conversation count, any skipped
/// (unparseable) entries, and a content-block-type histogram.
///
/// The `--stats` branch of [`main`]; it reads only from [`Loaded`] and touches no GUI.
fn print_stats(loaded: &Loaded, path: &str) {
    let conversations = loaded.conversations.len();
    println!(
        "chatprism {version}: {conversations} conversation(s) from {path}",
        version = env!("CARGO_PKG_VERSION"),
    );

    if !loaded.skipped.is_empty() {
        println!(
            "  {skipped_count} entry/entries did not parse and were kept as skipped:",
            skipped_count = loaded.skipped.len()
        );
        for skip in &loaded.skipped {
            let location = match skip.index {
                Some(index) => format!("array[{index}]"),
                None => "(single object)".to_owned(),
            };
            println!("    {location}: {reason}", reason = skip.reason);
        }
        println!();
    }

    let mut tally: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut messages = 0usize;
    for conversation in &loaded.conversations {
        for message in &conversation.chat_messages {
            messages += 1;
            for block in &message.content {
                *tally.entry(block.kind()).or_default() += 1;
            }
        }
    }

    if messages == 0 {
        println!("  (no messages to count)");
        return;
    }

    println!("  {messages} message(s); content blocks by type:");
    let mut rows: Vec<_> = tally.into_iter().collect();
    // Most common block type first, ties broken alphabetically for a stable output.
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    for (kind, count) in rows {
        println!("    {count:>3}  {kind}");
    }
}
