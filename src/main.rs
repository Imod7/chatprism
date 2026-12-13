//! # chatprism
//!
//! A small native viewer for exported AI chat conversations — a *prism* that splits one
//! flat export into its parts: conversations, messages, and content blocks.
//!
//! It starts with Claude's `conversations.json` (the name leaves room for other providers)
//! and, for now, runs as a CLI that loads an export and prints a `--stats` preview.
#[allow(dead_code)]
mod model;

mod error;
mod loader;

use std::collections::BTreeMap;

use crate::loader::{Loaded, load};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Any positional arg is the path; `--stats` is only a no-op flag. No path at all
    // falls back to the bundled fixture, so `cargo run` "just works" in the repo.
    let path = std::env::args()
        .skip(1)
        .find(|arg| arg != "--stats")
        .unwrap_or_else(|| "testdata/test-conversations.json".into());

    let loaded = load(path.as_str())?;
    print_stats(&loaded, path.as_str());
    Ok(())
}

/// Print a pre-UI preview of a loaded export: the conversation count, any skipped
/// (malformed) entries, and a content-block-type histogram.
fn print_stats(loaded: &Loaded, path: &str) {
    let conversations = loaded.conversations.len();
    println!(
        "chatprism {version}: {conversations} conversation(s) from {path}",
        version = env!("CARGO_PKG_VERSION")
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
