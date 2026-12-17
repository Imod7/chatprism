//! A markdown renderer for chat message text.
//!
//! Parses `pulldown-cmark` events and draws each top-level block
//! (paragraph, heading, code fence) as its own `LayoutJob`-based
//! egui `Label`.  Fenced code blocks are syntax-coloured by the
//! [`Highlighter`]; inline `**bold**` / `*italic*` / `` `code` ``
//! are expressed as `TextFormat` fields on individual
//! `LayoutSection`s, so mixed formatting wraps within one block.

use eframe::egui;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{Color32, FontFamily, FontId, Style, TextStyle};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::render::Highlighter;

/// Render `markdown` into `ui`, one `Label` per top-level block.
///
/// `highlighter` must be a cached [`Highlighter`] — not re-created
/// per frame.  Each block's `LayoutJob` is handed to the fonts
/// cache (a single `layout_job` call per block), then added via
/// `ui.add(Label::new(galley))`.
pub fn render_markdown(
    ui: &mut egui::Ui,
    highlighter: &Highlighter,
    ctx: &egui::Context,
    markdown: &str,
) {
    let style = ui.style().as_ref();
    let width = ui.available_width();
    let jobs = build_jobs(markdown, highlighter, style, width);
    for job in jobs {
        let galley = ctx.fonts(|font| font.layout_job(job));
        ui.add(egui::Label::new(galley));
    }
}

/// Walk the `pulldown-cmark` event stream and produce one
/// `LayoutJob` per top-level block.
///
/// Pure (no `&Context`), so it is unit-testable with `Style::default()`.
#[allow(clippy::too_many_lines)]
fn build_jobs(
    markdown: &str,
    highlighter: &Highlighter,
    style: &Style,
    width: f32,
) -> Vec<LayoutJob> {
    let parser = Parser::new_ext(markdown, Options::all());
    let mut pending: Option<LayoutJob> = None;
    let mut jobs: Vec<LayoutJob> = Vec::new();

    // Inline-format state within a paragraph / heading.
    let mut bold = false;
    let mut italic = false;

    // Code-fence state.
    let mut in_code_block = false;
    let mut code_lang: Option<String> = None;
    let mut code_buffer = String::new();

    let body_font = TextStyle::Body.resolve(style);
    let heading_font = TextStyle::Heading.resolve(style);
    let mono_font = TextStyle::Monospace.resolve(style);

    for event in parser {
        match event {
            // ── Block boundaries ─────────────────────────────────────
            Event::Start(Tag::Paragraph) => {
                flush(&mut pending, &mut jobs);
                pending = Some(new_job(width));
                in_code_block = false;
            }
            Event::Start(Tag::Heading { .. }) => {
                flush(&mut pending, &mut jobs);
                // A small placeholder keeps the section list non-empty;
                // the real text lands in the next `Event::Text`.
                let mut job = new_job(width);
                append_section(&mut job, " ", &heading_font, base_color(style), false);
                pending = Some(job);
                in_code_block = false;
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                flush(&mut pending, &mut jobs);
                code_lang = Some(match kind {
                    CodeBlockKind::Fenced(s) => s.to_string(),
                    CodeBlockKind::Indented => String::new(),
                });
                code_buffer.clear();
                in_code_block = true;
            }

            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::CodeBlock) => {
                if in_code_block {
                    let lang = code_lang.as_deref().unwrap_or("");
                    let spans = highlighter.highlight(lang, &code_buffer);
                    let mut job = new_job(width);
                    if spans.is_empty() {
                        // An empty fence: leave a space so it doesn't
                        // collapse into a zero-size galley.
                        append_section(&mut job, " ", &mono_font, base_color(style), false);
                    } else {
                        for span in &spans {
                            append_section(
                                &mut job,
                                &span.text,
                                &mono_font,
                                span.color,
                                span.italic,
                            );
                        }
                    }
                    jobs.push(job);
                    in_code_block = false;
                    code_lang = None;
                }
            }

            // ── Inline content ──────────────────────────────────────
            Event::Text(text) => {
                if in_code_block {
                    code_buffer.push_str(&text);
                } else if let Some(job) = pending.as_mut() {
                    let font = if bold {
                        // egui has no real bold font; a brighter colour
                        // stands in for emphasis.
                        FontId::new(14.0, FontFamily::Proportional)
                    } else {
                        body_font.clone()
                    };
                    let color = if bold {
                        style.visuals.strong_text_color()
                    } else {
                        base_color(style)
                    };
                    append_section(job, &text, &font, color, italic);
                }
            }
            Event::Code(text) => {
                if let Some(job) = pending.as_mut() {
                    let fmt = TextFormat {
                        font_id: mono_font.clone(),
                        color: base_color(style),
                        background: style.visuals.code_bg_color,
                        ..Default::default()
                    };
                    job.append(&text, 0.0, fmt);
                }
            }
            Event::Start(Tag::Strong) => {
                bold = true;
            }
            Event::End(TagEnd::Strong) => {
                bold = false;
            }
            Event::Start(Tag::Emphasis) => {
                italic = true;
            }
            Event::End(TagEnd::Emphasis) => {
                italic = false;
            }
            Event::HardBreak => {
                if let Some(job) = pending.as_mut() {
                    append_section(job, "\n", &body_font, base_color(style), false);
                }
            }
            Event::SoftBreak => {
                if let Some(job) = pending.as_mut() {
                    append_section(job, " ", &body_font, base_color(style), false);
                }
            }
            _ => {}
        }
    }

    flush(&mut pending, &mut jobs);
    jobs
}

// ── helpers ───────────────────────────────────────────────────────────────────

fn flush(pending: &mut Option<LayoutJob>, jobs: &mut Vec<LayoutJob>) {
    if let Some(job) = pending.take() {
        jobs.push(job);
    }
}

fn new_job(max_width: f32) -> LayoutJob {
    LayoutJob {
        wrap: TextWrapping {
            max_width,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Append a string section to a `LayoutJob` with a simple format.
fn append_section(job: &mut LayoutJob, text: &str, font_id: &FontId, color: Color32, italic: bool) {
    job.append(text, 0.0, text_format(font_id, color, italic));
}

fn text_format(font_id: &FontId, color: Color32, italic: bool) -> TextFormat {
    TextFormat {
        font_id: font_id.clone(),
        italics: italic,
        color,
        ..Default::default()
    }
}

fn base_color(style: &Style) -> Color32 {
    style.visuals.text_color()
}

// ── tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_jobs(markdown: &str) -> Vec<LayoutJob> {
        let hl = Highlighter::new();
        build_jobs(markdown, &hl, &Style::default(), 400.0)
    }

    fn concatenated_text(jobs: &[LayoutJob]) -> String {
        jobs.iter().map(|job| job.text.as_str()).collect()
    }

    #[test]
    fn paragraph_text_appears_without_markdown_markers() {
        let jobs = plain_jobs("Hello *world*.");
        let text = concatenated_text(&jobs);
        assert!(text.contains("world"), "the word must appear: {text:?}");
        assert!(
            !text.contains('*'),
            "raw markdown markers must not appear: {text:?}"
        );
    }

    #[test]
    fn bold_and_italic_produce_separate_sections() {
        let jobs = plain_jobs("**bold** and *italic*");
        let text = concatenated_text(&jobs);
        assert_eq!(
            text, "bold and italic",
            "markers must be stripped from the job text"
        );
        let total_sections: usize = jobs.iter().map(|j| j.sections.len()).sum();
        assert!(
            total_sections >= 3,
            "bold + normal + italic must produce ≥3 sections, got {total_sections}"
        );
    }

    #[test]
    fn code_fence_content_is_preserved() {
        let jobs = plain_jobs("```rust\nlet x = 42;\n```\n");
        let text = concatenated_text(&jobs);
        assert!(
            text.contains("42"),
            "code fence content must appear: {text:?}"
        );
        assert!(
            !text.contains("```"),
            "fence markers must not appear: {text:?}"
        );
    }

    #[test]
    fn heading_and_body_are_separate_jobs() {
        let jobs = plain_jobs("# Title\n\nBody here\n");
        let text = concatenated_text(&jobs);
        assert!(text.contains("Title"), "heading must appear: {text:?}");
        assert!(text.contains("Body"), "body must appear: {text:?}");
        assert!(
            jobs.len() >= 2,
            "heading and body must be in separate jobs, got {}/",
            jobs.len(),
        );
    }

    #[test]
    fn empty_input_yields_no_jobs() {
        let jobs = plain_jobs("");
        assert_eq!(jobs.len(), 0);
    }
}
