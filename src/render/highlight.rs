//! Syntax highlighting for code fences, backed by [`syntect`].
//!
//! A [`Highlighter`] loads the `SyntaxSet` + `Theme` **once** when
//! [`new`] is called (~200 KB, ~5 ms) and caches them behind `Arc`.
//! Every subsequent [`highlight`] call reuses that cache — the per-frame
//! cost is just tokenising, a fraction of a millisecond.
//!
//! `highlight` takes no egui `Context`, so it is fully unit-testable
//! and the markdown renderer can call it without a live context.
//!
//! [`new`]: Highlighter::new
//! [`highlight`]: Highlighter::highlight

use std::sync::Arc;

use eframe::egui;
use syntect::highlighting::{
    FontStyle, HighlightIterator, HighlightState, Highlighter as SyntectHighlighter, Theme,
    ThemeSet,
};
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};

/// One colored run of source code, ready to be laid out by the egui renderer.
///
/// Fields map directly onto egui's `TextFormat`: `color` → foreground,
/// `bold`/`italic` → font-style modifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorSpan {
    /// The source substring this span covers.
    pub text: String,
    /// Foreground color from the active syntax theme.
    pub color: egui::Color32,
    /// Whether the theme styles this token as bold.
    pub bold: bool,
    /// Whether the theme styles this token as italic.
    pub italic: bool,
}

/// A cached `SyntaxSet` and `Theme`, reused across frames.
///
/// The `Arc` wrappers keep the struct cheaply cloneable even though the inner
/// syntect types are large.
#[derive(Clone, Debug)]
pub struct Highlighter {
    syntax_set: Arc<SyntaxSet>,
    theme: Arc<Theme>,
}

impl Highlighter {
    /// Build a highlighter with the full default syntax set and the
    /// `base16-ocean.dark` theme. Call this **once** in your app constructor.
    pub fn new() -> Self {
        Self {
            syntax_set: Arc::new(SyntaxSet::load_defaults_newlines()),
            // `load_defaults` returns all bundled themes keyed by name; pick the
            // one we want and fall back to `Default` (empty scopes → monochrome)
            // only if it somehow failed to load.
            theme: Arc::new(
                ThemeSet::load_defaults()
                    .themes
                    .get("base16-ocean.dark")
                    .cloned()
                    .unwrap_or_default(),
            ),
        }
    }

    /// Highlight `code` written in `language` (e.g. "rust", "bash", "python"),
    /// returning one [`ColorSpan`] per syntactic token.
    ///
    /// Every character of `code` appears in exactly one returned span.
    /// Newlines are preserved as separate spans so the concatenation of all
    /// `span.text` values equals the original `code`.
    ///
    /// An unknown `language` falls back to plain text — no colours, no dropped
    /// characters.
    pub fn highlight(&self, language: &str, code: &str) -> Vec<ColorSpan> {
        let syntax: &SyntaxReference = self
            .syntax_set
            .find_syntax_by_token(language)
            .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text());

        let hl = SyntectHighlighter::new(&self.theme);
        let mut parse_state = ParseState::new(syntax);
        let mut hi_state = HighlightState::new(&hl, ScopeStack::new());

        let lines: Vec<&str> = code.lines().collect();
        let mut spans = Vec::new();

        for (i, line) in lines.iter().enumerate() {
            let line_spans = match parse_state.parse_line(line, &self.syntax_set) {
                Ok(ops) => {
                    let iter = HighlightIterator::new(&mut hi_state, &ops, line, &hl);
                    iter.map(|(style, text)| {
                        let fg = style.foreground;
                        ColorSpan {
                            text: text.to_owned(),
                            color: egui::Color32::from_rgba_unmultiplied(fg.r, fg.g, fg.b, fg.a),
                            bold: style.font_style.contains(FontStyle::BOLD),
                            italic: style.font_style.contains(FontStyle::ITALIC),
                        }
                    })
                    .collect()
                }
                // If the regex engine fails on this line, fall back to a plain
                // (uncoloured, non-bold) span so no characters are lost.
                Err(_) => vec![plain_span(line)],
            };
            spans.extend(line_spans);
            // Re-insert the newline that `str::lines` strips, so concatenation
            // of all spans equals the original source.
            if i + 1 < lines.len() {
                spans.push(plain_span("\n"));
            }
        }

        spans
    }
}

impl Default for Highlighter {
    fn default() -> Self {
        Self::new()
    }
}

/// A white, plain-text span (no bold/italic).
fn plain_span(text: &str) -> ColorSpan {
    ColorSpan {
        text: text.to_owned(),
        color: egui::Color32::WHITE,
        bold: false,
        italic: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const RUST_SNIPPET: &str = "fn main() {\n    let x: u32 = 42;\n    println!(\"{x}\");\n}";
    const BASH_SNIPPET: &str = "#!/bin/bash\nif [ -f \"$1\" ]; then\n    echo \"$1\"\ndone";

    fn distinct_colors(spans: &[ColorSpan]) -> HashSet<egui::Color32> {
        spans.iter().map(|s| s.color).collect()
    }

    fn concatenated(spans: &[ColorSpan]) -> String {
        spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn rust_snippet_yields_multiple_colors_and_keeps_all_source() {
        let spans = Highlighter::new().highlight("rust", RUST_SNIPPET);
        assert_ne!(
            spans.len(),
            0,
            "a non-empty Rust snippet must yield at least one span"
        );

        let colors = distinct_colors(&spans);
        assert!(
            colors.len() >= 2,
            "a Rust snippet should produce ≥2 distinct colors, got {}",
            colors.len()
        );

        assert_eq!(
            concatenated(&spans),
            RUST_SNIPPET,
            "every character of the source must appear in the output"
        );
    }

    #[test]
    fn bash_snippet_yields_multiple_colors_and_keeps_all_source() {
        let spans = Highlighter::new().highlight("bash", BASH_SNIPPET);
        assert_ne!(
            spans.len(),
            0,
            "a non-empty bash snippet must yield at least one span"
        );

        let colors = distinct_colors(&spans);
        assert!(
            colors.len() >= 2,
            "a bash snippet should produce ≥2 distinct colors, got {}",
            colors.len()
        );

        assert_eq!(
            concatenated(&spans),
            BASH_SNIPPET,
            "every character of the source must appear in the output"
        );
    }

    #[test]
    fn empty_input_yields_no_spans() {
        let spans = Highlighter::new().highlight("rust", "");
        assert_eq!(spans.len(), 0);
        assert_eq!(concatenated(&spans), "");
    }

    #[test]
    fn unknown_language_falls_back_to_plain_text_without_dropping_chars() {
        let spans = Highlighter::new().highlight("nonexistent_language_xyz", "hello world");
        let colors = distinct_colors(&spans);
        assert_eq!(
            colors.len(),
            1,
            "an unknown language should produce a single plain-text color"
        );
        assert_eq!(
            concatenated(&spans),
            "hello world",
            "an unknown language must not drop any characters"
        );
    }
}
