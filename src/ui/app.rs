//! The chatprism egui application.
//!
//! [`ChatPrismApp`] holds the loaded conversations and which one is selected,
//! and on each frame it rebuilds the UI (egui is immediate-mode, so there are
//! no retained widgets): a left sidebar of selectable conversation rows and a
//! central panel that, for now, just names the selected conversation.

use eframe::egui;
use eframe::{App, Frame};

use crate::model::Conversation;

/// The egui application state for chatprism.
///
/// The window is rebuilt every frame from this struct: the sidebar is driven by
/// `conversations` and the central panel by `selected`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChatPrismApp {
    /// Every conversation loaded from the export file, in original order.
    conversations: Vec<Conversation>,
    /// Index into [`ChatPrismApp::conversations`] of the currently selected
    /// conversation, if any. `None` until the user clicks a row.
    selected: Option<usize>,
}

impl ChatPrismApp {
    /// Build a new app from the loaded conversations, with nothing selected yet.
    pub fn new(conversations: Vec<Conversation>) -> Self {
        Self {
            conversations,
            selected: None,
        }
    }

    /// A left sidebar: heading + a `selectable_label` row per conversation, each
    /// showing its title and date. Clicking a row sets the selection.
    fn render_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("conversations")
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.heading("Conversations");
                ui.separator();

                if self.conversations.is_empty() {
                    ui.label("(no conversations loaded)");
                    return;
                }

                for (index, conversation) in self.conversations.iter().enumerate() {
                    let is_selected = self.selected == Some(index);
                    let title = display_title(conversation);
                    let date = format_date(&conversation.created_at);
                    let row = format!("{title}  {date}");

                    if ui.selectable_label(is_selected, row.as_str()).clicked() {
                        self.selected = Some(index);
                    }
                }
            });
    }

    /// The central panel. For now it just names the selected conversation and
    /// its message count.
    fn render_central(&self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| match self.selected {
            Some(index) if index < self.conversations.len() => {
                let conversation = &self.conversations[index];
                ui.heading(display_title(conversation));
                ui.label(format!("{} message(s)", conversation.chat_messages.len()));
                ui.separator();
                ui.label("(message detail view arrives in next commit)");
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
}
