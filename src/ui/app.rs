//! The chatprism egui application.
//!
//! [`ChatPrismApp`] holds the loaded conversations and which one is selected,
//! and on each frame it rebuilds the UI (egui is immediate-mode, so there are
//! no retained widgets): a left sidebar of selectable conversation rows and a
//! central panel that lists the selected conversation's messages — each a sender
//! badge, a timestamp, and its content blocks: markdown-rendered prose with
//! syntax-highlighted code fences, citation footnotes, `thinking`/
//! `tool_use`/`tool_result` as collapsible JSON, and any
//! other type by its name and raw JSON.

use eframe::egui;
use eframe::{App, Frame};

use crate::model::{Citation, CitationDetails, ContentBlock, Conversation, Message};
use crate::render::Highlighter;
use crate::search::matches_query;

/// The egui application state for chatprism.
///
/// The window is rebuilt every frame from this struct: the sidebar is driven by
/// `conversations` and `search` (a filter), and the central panel by `selected`.
#[derive(Debug, Clone, Default)]
pub struct ChatPrismApp {
    /// Every conversation loaded from the export file, in original order.
    conversations: Vec<Conversation>,
    /// Index into [`ChatPrismApp::conversations`] of the currently selected
    /// conversation, if any. `None` until the user clicks a row.
    selected: Option<usize>,
    /// The live search text; the sidebar filters its rows to the matching
    /// conversations (case-insensitive; empty matches every conversation).
    search: String,
    /// A cached [`Highlighter`] built once in [`new`]; shared by `render_markdown`
    /// so the ~200 KB syntax set is never reloaded in the redraw loop.
    highlighter: Highlighter,
}

impl ChatPrismApp {
    /// Build a new app from the loaded conversations, with nothing selected yet.
    pub fn new(conversations: Vec<Conversation>) -> Self {
        Self {
            conversations,
            selected: None,
            search: String::new(),
            highlighter: Highlighter::new(),
        }
    }

    /// A left sidebar: a fixed "Conversations" heading above a vertically
    /// scrolling list — one `selectable_label` row per conversation, each showing
    /// its title and date. The list scrolls beneath the heading so the export's
    /// many conversations stay reachable; clicking a row selects it.
    fn render_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("conversations")
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.heading("Conversations");
                // Filter the list to the query as the user types; an empty query
                // keeps every conversation.
                let _ = ui.add(egui::TextEdit::singleline(&mut self.search).desired_width(280.0));
                ui.separator();

                if self.conversations.is_empty() {
                    ui.label("(no conversations loaded)");
                    return;
                }

                // The export can hold thousands of conversations, so let the list
                // scroll beneath the fixed heading rather than overflowing the
                // sidebar.
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut any_match = false;
                    for (index, conversation) in self.conversations.iter().enumerate() {
                        if !matches_query(conversation, &self.search) {
                            continue;
                        }
                        any_match = true;
                        let is_selected = self.selected == Some(index);
                        let title = display_title(conversation);
                        let date = format_date(&conversation.created_at);
                        let row = format!("{title}  {date}");

                        if ui.selectable_label(is_selected, row.as_str()).clicked() {
                            self.selected = Some(index);
                        }
                    }

                    if !any_match {
                        ui.label("(no matches)");
                    }
                });
            });
    }

    /// The central panel of the list/detail view. It names the selected conversation,
    /// then scrolls its messages — each a sender badge, a timestamp, and its content
    /// blocks as prose, JSON, or a named raw stand-in, so a message's structure survives.
    fn render_central(&self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| match self.selected {
            Some(index) if index < self.conversations.len() => {
                let conversation = &self.conversations[index];
                ui.heading(display_title(conversation));
                ui.label(format!("{} message(s)", conversation.chat_messages.len()));
                ui.separator();

                if conversation.chat_messages.is_empty() {
                    ui.label("(no messages)");
                } else {
                    // One panel, many messages: the export can hold thousands, so
                    // lay them out inside a vertical scroll area rather than all
                    // at once.
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (message_index, message) in
                            conversation.chat_messages.iter().enumerate()
                        {
                            render_message(ui, message_index, message, &self.highlighter);
                            ui.separator();
                        }
                    });
                }
            }
            _ => {
                ui.label("Select a conversation from the sidebar.");
            }
        });
    }
}

/// One `impl <Trait> for <Type>` block per trait: how `ChatPrismApp` satisfies
/// the `eframe::App` contract. It sits apart from the inherent block because trait
/// methods *cannot* live in an `impl ChatPrismApp { … }` block.
impl App for ChatPrismApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        // Two panels, left to right. Order matters only visually: the sidebar
        // is drawn first, then the central panel fills the remainder.
        self.render_sidebar(ctx);
        self.render_central(ctx);
    }
}

/// Render one message: a sender badge, a timestamp, then each block rendered fully
/// (collapsible tool/reasoning JSON, prose with citation footnotes, a named raw
/// stand-in). `message_index` gives each block a stable id so its collapse state persists.
fn render_message(
    ui: &mut egui::Ui,
    message_index: usize,
    message: &Message,
    highlighter: &Highlighter,
) {
    ui.horizontal(|ui| {
        ui.strong(egui::RichText::new(sender_label(message)));
        ui.separator();
        ui.label(
            egui::RichText::new(format_date(&message.created_at))
                .weak()
                .small(),
        );
    });

    for (block_index, block) in message.content.iter().enumerate() {
        render_block(ui, (message_index, block_index), block, highlighter);
    }

    ui.add_space(8.0);
}

/// Draw one content block: prose as text with citation footnotes; collapsible
/// JSON for `thinking`/`tool_use`/`tool_result` (each collapsed by default, with a
/// stable id so its state survives redraws); any other type by its name + raw JSON.
fn render_block(
    ui: &mut egui::Ui,
    key: (usize, usize),
    block: &ContentBlock,
    highlighter: &Highlighter,
) {
    match block {
        ContentBlock::Text(text) => {
            render_text_block(ui, highlighter, &text.text);
            render_citations(ui, &text.citations);
        }
        // Collapsed by default; its per-block id keeps the state stable across redraws.
        ContentBlock::Thinking(block) => {
            collapsible(ui, key, egui::RichText::new("Thinking"), |ui| {
                if block.summaries.is_empty() {
                    // No summaries: fall back to the raw reasoning so it isn't dropped.
                    ui.label(
                        egui::RichText::new(block.thinking.as_deref().unwrap_or("(no reasoning)"))
                            .weak(),
                    );
                } else {
                    for summary in &block.summaries {
                        ui.label(egui::RichText::new(&summary.summary).weak());
                    }
                }
            });
        }
        // A tool call: its name as the header, its JSON input in the body.
        ContentBlock::ToolUse(tool) => collapsible(
            ui,
            key,
            egui::RichText::new(format!("{}()", tool.name)),
            |ui| {
                ui.code(egui::RichText::new(dump_json(&tool.input, true)));
            },
        ),
        // A tool result: an error flag in the header, the JSON payload in the body.
        ContentBlock::ToolResult(result) => {
            let is_error = result.is_error.unwrap_or(false);
            let heading = if is_error {
                "tool result (error)"
            } else {
                "tool result"
            };
            collapsible(ui, key, egui::RichText::new(heading), |ui| {
                if is_error {
                    ui.strong(egui::RichText::new("error").color(egui::Color32::RED));
                }
                for item in &result.content {
                    ui.code(egui::RichText::new(dump_json(item, true)));
                }
            });
        }
        ContentBlock::VoiceNote(note) => {
            ui.label(egui::RichText::new("Voice note:").weak().small());
            if let Some(title) = &note.title {
                ui.label(egui::RichText::new(title).strong());
            }
            ui.label(egui::RichText::new(&note.text).weak());
        }
        // An unrecognised type: its own `type` name plus the raw JSON, so it is
        // shown verbatim and never mislabelled "unknown".
        ContentBlock::Raw(raw) => {
            let kind = block.raw_type().unwrap_or("unknown");
            ui.label(egui::RichText::new(format!("{kind} (raw)")).weak());
            ui.code(egui::RichText::new(dump_json(raw, true)));
        }
    }
}

/// Draw a text block: markdown-render prose with code fences colour-highlighted
/// by the [`Highlighter`], one `Label` per top-level block.
fn render_text_block(ui: &mut egui::Ui, highlighter: &Highlighter, text: &str) {
    // Clone the context handle (an `Rc` clone, O(1)); `ui.ctx()` would otherwise
    // hold an overlapping immutable borrow while `&mut ui` is used below.
    let ctx = ui.ctx().clone();
    crate::ui::render_markdown(ui, highlighter, &ctx, text);
}

/// Serialise a JSON value compactly or pretty-printed. A `Value` never fails to
/// serialise, so the fall-back is unreachable but keeps the signature honest.
fn dump_json(value: &serde_json::Value, indent: bool) -> String {
    if indent {
        serde_json::to_string_pretty(value).unwrap_or_default()
    } else {
        serde_json::to_string(value).unwrap_or_default()
    }
}

/// Show `heading` over an optional, collapsed-by-default body. The per-block `key`
/// is the header's id salt, so its open/closed state is independent yet stable
/// across egui's redraws — a hand-rolled `bool` would reset on every frame.
fn collapsible(
    ui: &mut egui::Ui,
    key: (usize, usize),
    heading: egui::RichText,
    body: impl FnOnce(&mut egui::Ui),
) {
    // Only the open/closed state matters; discard the (must-use) interaction result.
    let _ = ui.push_id(key, |ui| {
        egui::CollapsingHeader::new(heading).show(ui, |ui| body(ui));
    });
}

/// Render a text block's citations as a numbered footnote list under it.
fn render_citations(ui: &mut egui::Ui, citations: &[Citation]) {
    if citations.is_empty() {
        return;
    }
    ui.label(egui::RichText::new("Sources:").weak());
    for (index, citation) in citations.iter().enumerate() {
        ui.label(
            egui::RichText::new(format!("{}. {}", index + 1, citation_label(citation))).weak(),
        );
    }
}

/// The source a citation points to: a web-search URL when one is recorded, otherwise
/// the detail's raw JSON, so an unrecognised citation is shown, not dropped.
fn citation_label(citation: &Citation) -> String {
    match &citation.details {
        Some(CitationDetails::WebSearchCitation { url }) => {
            url.as_deref().unwrap_or("(no url recorded)").to_owned()
        }
        Some(CitationDetails::Raw(raw)) => dump_json(raw, true),
        None => "(no details)".to_owned(),
    }
}

/// Text for a message's sender badge: `"You"` for an own ("human") message,
/// otherwise the sender's raw wire label (`"assistant"`, or an unknown label
/// kept verbatim so nothing is silently mislabelled).
///
/// A pure function of `message`'s sender, so it is unit-tested directly.
fn sender_label(message: &Message) -> &str {
    if message.is_human() {
        "You"
    } else {
        message.sender.as_str()
    }
}

/// A label for a conversation row: its trimmed `name`, or `(untitled)` when the
/// name is empty or whitespace.
///
/// Trimming the label (rather than echoing the raw field) keeps sidebar rows
/// clean when a conversation was exported with stray surrounding whitespace.
fn display_title(conversation: &Conversation) -> String {
    let trimmed = conversation.name.trim();
    if trimmed.is_empty() {
        "(untitled)".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Shorten an RFC-3339 timestamp to its first ten characters for compact
/// sidebar rendering.
///
/// An RFC-3339 string like `"2025-06-15T12:34:56Z"` becomes `"2025-06-15"`. A
/// shorter or empty string is returned whole (it already has ≤ 10 chars). This
/// operates on *characters*, not bytes, so multibyte input is safe.
fn format_date(rfc3339: &str) -> String {
    rfc3339.chars().take(10).collect()
}

/// Tests for the rendering helpers and the app's initial state. The `render_*`
/// methods need a live egui `Context` to exercise; they are covered by `cargo run`
/// instead. Here we cover the pure helpers and the construction contract.
#[cfg(test)]
mod tests {
    use super::*;

    use crate::model::Sender;

    /// A conversation with a name + date and every other field defaulted — the
    /// minimal shape the sidebar and central panel read.
    fn conversation(name: &str, created_at: &str) -> Conversation {
        Conversation {
            name: name.to_owned(),
            created_at: created_at.to_owned(),
            ..Default::default()
        }
    }

    #[test]
    fn display_title_returns_the_name_when_present() {
        let convo = conversation("Planning trip", "2025-01-01T00:00:00Z");
        assert_eq!(display_title(&convo), "Planning trip");
    }

    #[test]
    fn display_title_reports_untitled_for_empty_name() {
        let convo = conversation("", "2025-01-01T00:00:00Z");
        assert_eq!(display_title(&convo), "(untitled)");
    }

    #[test]
    fn display_title_reports_untitled_for_whitespace_name() {
        let convo = conversation("   ", "2025-01-01T00:00:00Z");
        assert_eq!(display_title(&convo), "(untitled)");
    }

    #[test]
    fn display_title_trims_surrounding_whitespace_off_the_name() {
        let convo = conversation("  Trimmed name  ", "2025-01-01T00:00:00Z");
        assert_eq!(display_title(&convo), "Trimmed name");
    }

    #[test]
    fn format_date_takes_the_first_ten_chars_of_an_rfc3339() {
        assert_eq!(format_date("2025-06-15T12:34:56Z"), "2025-06-15");
        assert_eq!(format_date("2025-06-15T12:34:56.123456Z"), "2025-06-15");
    }

    #[test]
    fn format_date_keeps_a_short_string_whole() {
        assert_eq!(format_date("2025"), "2025");
        assert_eq!(format_date("2025-01"), "2025-01");
    }

    #[test]
    fn format_date_returns_empty_for_empty_input() {
        assert_eq!(format_date(""), "");
    }

    #[test]
    fn new_app_starts_with_nothing_selected() {
        let app = ChatPrismApp::new(Vec::new());
        assert_eq!(app.conversations.len(), 0);
        assert!(app.selected.is_none());
    }

    #[test]
    fn new_app_keeps_every_conversation_and_resets_selection() {
        let convos = vec![
            conversation("First", "2025-01-01T00:00:00Z"),
            conversation("Second", "2025-01-02T00:00:00Z"),
            conversation("Third", "2025-01-03T00:00:00Z"),
        ];

        let app = ChatPrismApp::new(convos.clone());

        assert_eq!(app.conversations, convos);
        assert_eq!(app.conversations.len(), 3);
        assert!(app.selected.is_none(), "a fresh app has no selection");
    }

    #[test]
    fn new_app_starts_with_an_empty_search() {
        let app = ChatPrismApp::new(Vec::new());
        assert!(
            app.search.is_empty(),
            "a fresh app starts with an empty search"
        );
    }

    #[test]
    fn sender_label_reads_you_for_a_human_message() {
        let message = Message {
            sender: Sender::Human,
            ..Default::default()
        };
        assert_eq!(sender_label(&message), "You");
    }

    #[test]
    fn sender_label_uses_the_wire_label_for_an_assistant_message() {
        let message = Message {
            sender: Sender::Assistant,
            ..Default::default()
        };
        assert_eq!(sender_label(&message), "assistant");
    }

    #[test]
    fn sender_label_keeps_an_unknown_sender_label_verbatim() {
        let message = Message {
            sender: Sender::Other("opus-4".to_owned()),
            ..Default::default()
        };
        assert_eq!(sender_label(&message), "opus-4");
    }

    #[test]
    fn dump_json_shapes_differ_compact_vs_pretty() {
        // A `Value` serialises either compactly or pretty; the two must differ.
        let value = serde_json::json!({ "a": 1, "b": [2, 3] });
        let compact = dump_json(&value, false);
        let pretty = dump_json(&value, true);
        assert_eq!(compact, r#"{"a":1,"b":[2,3]}"#);
        assert_ne!(compact, pretty, "pretty must differ from compact");
        assert!(
            pretty.contains('\n'),
            "pretty output should span multiple lines"
        );
    }

    #[test]
    fn citation_label_shows_a_web_search_url() {
        let citation = Citation {
            details: Some(CitationDetails::WebSearchCitation {
                url: Some("https://example.com/example-source".to_owned()),
            }),
            ..Default::default()
        };
        assert_eq!(
            citation_label(&citation),
            "https://example.com/example-source"
        );
    }

    #[test]
    fn citation_label_keeps_an_unknown_detail_as_raw() {
        let citation = Citation {
            details: Some(CitationDetails::Raw(serde_json::json!({
                "type": "unknown_citation",
                "n": 7
            }))),
            ..Default::default()
        };
        let label = citation_label(&citation);
        assert!(
            label.contains("unknown_citation"),
            "an unrecognised detail must fall back to its raw JSON, not be dropped"
        );
    }
}
