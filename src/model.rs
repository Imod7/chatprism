//! Tolerant, read-only model for a Claude `conversations.json` export.
//!
//! Decoding is *tolerant* by design: unknown fields are ignored and an unrecognised block
//! degrades to [`ContentBlock::Raw`] / [`CitationDetails::Raw`], keeping the original JSON
//! so a real export never fails on a block the model does not yet name. Inbound only (we
//! parse, never write), so the types derive [`serde::Deserialize`] alone — the block/
//! citation enums use a *manual* impl because `serde`'s `#[serde(other)]` catch-all is
//! unit-variant-only and would drop the JSON we want to keep.
//!
//! Consumed by the loader and the `--stats` preview; a few fields are parsed but unread,
//! so `main.rs` allows `dead_code` on this module for now.

use std::borrow::Cow;

use serde::Deserialize;

// ---------------------------------------------------------------------------
// Conversation
// ---------------------------------------------------------------------------

/// A conversation, as one element of a Claude `conversations.json` file.
///
/// Every field is `serde(default)`, so a partial or older export still parses; any
/// field not listed here on the wire is ignored.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Conversation {
    /// Globally unique id for the conversation.
    pub uuid: String,
    /// User-visible title; may be empty for untitled chats.
    pub name: String,
    /// Optional one-line summary.
    pub summary: Option<String>,
    /// Creation timestamp, kept as the raw RFC-3339 string from the export.
    /// (Parsed into a real time type later.)
    pub created_at: String,
    /// Last-update timestamp, as a raw string (see [`Conversation::created_at`]).
    pub updated_at: String,
    /// Model identifier, if the export records one.
    pub model: Option<String>,
    /// Whether the conversation is starred; `None` means undecided.
    pub is_starred: Option<bool>,
    /// Id of the live leaf message in threaded/branched conversations.
    pub current_leaf_message_uuid: Option<String>,
    /// Which provider produced this export (`"claude"` for now).
    pub provider: Option<String>,
    /// Owning account, when the export carries one (bulk exports).
    pub account: Option<Account>,
    /// The ordered messages of the conversation.
    pub chat_messages: Vec<Message>,
}

/// The account a conversation belongs to (bulk exports only).
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Account {
    /// The account's unique id.
    pub uuid: String,
}

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

/// A single message in a conversation.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    /// Globally unique id for the message.
    pub uuid: String,
    /// Who produced it.
    pub sender: Sender,
    /// The message's content blocks.
    pub content: Vec<ContentBlock>,
    /// Flat text view of the message, when present.
    pub text: Option<String>,
    /// Creation timestamp, as a raw string.
    pub created_at: String,
    /// Last-update timestamp, as a raw string.
    pub updated_at: String,
    /// File attachments (empty in the sample exports).
    pub attachments: Vec<serde_json::Value>,
    /// Alternative file format (empty in the sample exports).
    pub files: Vec<serde_json::Value>,
    /// Whether this message was truncated on export.
    pub truncated: bool,
    /// Id of the parent message, for branching/threading.
    pub parent_message_uuid: Option<String>,
    /// Position of the message within its conversation.
    pub index: usize,
}

impl Message {
    /// Convenience: `true` when the message was written by a human.
    pub fn is_human(&self) -> bool {
        self.sender.is_human()
    }
}

// ---------------------------------------------------------------------------
// Sender
// ---------------------------------------------------------------------------

/// The author of a message, parsed tolerantly.
///
/// Known labels map to variants; anything else (an unknown/legacy provider label)
/// is preserved verbatim in [`Sender::Other`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sender {
    /// An unrecognised sender label, kept as the original string.
    Other(String),
    /// The user.
    Human,
    /// An AI assistant.
    Assistant,
}

impl Default for Sender {
    fn default() -> Self {
        Sender::Other(String::new())
    }
}

impl<'de> Deserialize<'de> for Sender {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Ok(match raw.as_str() {
            "human" => Sender::Human,
            "assistant" => Sender::Assistant,
            other => Sender::Other(other.to_owned()),
        })
    }
}

impl Sender {
    /// The wire label, mapping variants back to their string form.
    pub fn as_str(&self) -> &str {
        match self {
            Sender::Other(label) => label,
            Sender::Human => "human",
            Sender::Assistant => "assistant",
        }
    }

    /// Convenience: `true` when this sender is a human.
    pub fn is_human(&self) -> bool {
        matches!(self, Sender::Human)
    }
}

// ---------------------------------------------------------------------------
// Content blocks
// ---------------------------------------------------------------------------

/// A typed content block inside a [`Message`].
///
/// Parsed tolerantly from an object tagged by its `"type"` field. Any type the
/// model does not name is kept as [`ContentBlock::Raw`] so nothing is lost.
#[derive(Debug, Clone, PartialEq)]
pub enum ContentBlock {
    /// Free-form user/assistant text, optionally with citations.
    Text(TextBlock),
    /// Hidden model reasoning, which may carry short summaries.
    Thinking(ThinkingBlock),
    /// A call to a tool; its (tool-specific) input is kept verbatim.
    ToolUse(ToolUseBlock),
    /// The result of a tool call.
    ToolResult(ToolResultBlock),
    /// A transcribed voice note.
    VoiceNote(VoiceNoteBlock),
    /// A content-block type the model does not name, preserved as raw JSON.
    Raw(serde_json::Value),
}

impl ContentBlock {
    /// Build a content block from a JSON value, tolerantly.
    ///
    /// A known type is deserialized into its variant; anything else (including a
    /// value with no recognized `type`) becomes [`ContentBlock::Raw`] with the
    /// original JSON intact. Each known type is parsed by *reference*, so a
    /// well-formed block pays no clone; only the fallback path moves the value.
    pub fn from_value(value: serde_json::Value) -> Self {
        match value.get("type").and_then(serde_json::Value::as_str) {
            Some("text") => TextBlock::deserialize(&value).map(ContentBlock::Text),
            Some("thinking") => ThinkingBlock::deserialize(&value).map(ContentBlock::Thinking),
            Some("tool_use") => ToolUseBlock::deserialize(&value).map(ContentBlock::ToolUse),
            Some("tool_result") => {
                ToolResultBlock::deserialize(&value).map(ContentBlock::ToolResult)
            }
            Some("voice_note") => VoiceNoteBlock::deserialize(&value).map(ContentBlock::VoiceNote),
            _ => return Self::Raw(value),
        }
        .unwrap_or(Self::Raw(value))
    }

    /// A stable, known name for grouping/histograms (e.g. the `--stats`
    /// view). Unknown types report `"unknown"`; use [`ContentBlock::raw_type`] to
    /// recover the original name of an unknown block.
    pub fn kind(&self) -> &'static str {
        match self {
            ContentBlock::Text(_) => "text",
            ContentBlock::Thinking(_) => "thinking",
            ContentBlock::ToolUse(_) => "tool_use",
            ContentBlock::ToolResult(_) => "tool_result",
            ContentBlock::VoiceNote(_) => "voice_note",
            ContentBlock::Raw(_) => "unknown",
        }
    }

    /// The original `type` string of an unknown [`ContentBlock::Raw`] block, or
    /// `None` for a block that had no `type` field.
    pub fn raw_type(&self) -> Option<&str> {
        match self {
            ContentBlock::Raw(value) => value.get("type").and_then(serde_json::Value::as_str),
            _ => None,
        }
    }

    /// A plain-text view of this block for full-text search.
    ///
    /// `Text` borrows its text; every other variant — including a `Raw` one —
    /// flattens to its readable content, so no unknown block is skipped.
    pub fn search_text(&self) -> Cow<'_, str> {
        match self {
            ContentBlock::Text(block) => Cow::Borrowed(&block.text),
            ContentBlock::Thinking(block) => {
                let mut text = block.thinking.clone().unwrap_or_default();
                for summary in &block.summaries {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(&summary.summary);
                }
                Cow::Owned(text)
            }
            ContentBlock::ToolUse(block) => {
                let json = serde_json::to_string(&block.input).unwrap_or_default();
                Cow::Owned(format!("{} {}", block.name, json))
            }
            ContentBlock::ToolResult(block) => {
                let mut text = String::new();
                if let Some(name) = &block.name {
                    text.push_str(name);
                    text.push(' ');
                }
                if let Some(message) = &block.message {
                    text.push_str(message);
                    text.push(' ');
                }
                for item in &block.content {
                    text.push_str(&serde_json::to_string(item).unwrap_or_default());
                    text.push(' ');
                }
                Cow::Owned(text)
            }
            ContentBlock::VoiceNote(block) => {
                let mut text = block.title.clone().unwrap_or_default();
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(&block.text);
                Cow::Owned(text)
            }
            ContentBlock::Raw(value) => {
                Cow::Owned(serde_json::to_string(value).unwrap_or_default())
            }
        }
    }
}

/// `Deserialize` builds each block via [`ContentBlock::from_value`], which is what
/// makes the whole tree tolerant of unknown content-block types.
impl<'de> Deserialize<'de> for ContentBlock {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(ContentBlock::from_value(value))
    }
}

/// Plain text content, optionally annotated with citations.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct TextBlock {
    /// The text, which may contain markdown and inline code fences.
    pub text: String,
    /// Footnote-style references backing statements in [`TextBlock::text`].
    pub citations: Vec<Citation>,
}

/// Footnote-style reference backing a statement in some text.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Citation {
    /// The citation's id, when present.
    pub uuid: Option<String>,
    /// Start character index into the backing text.
    pub start_index: Option<usize>,
    /// End character index into the backing text.
    pub end_index: Option<usize>,
    /// The source kind behind this citation.
    pub details: Option<CitationDetails>,
}

/// The source behind a [`Citation`], parsed tolerantly.
///
/// `web_search_citation` is the kind that appears in real exports; any other or
/// unrecognised detail is preserved as [`CitationDetails::Raw`].
#[derive(Debug, Clone, PartialEq)]
pub enum CitationDetails {
    /// A web-search citation with a source URL.
    WebSearchCitation {
        /// The cited URL, if the export records one.
        url: Option<String>,
    },
    /// Any other/unknown detail, preserved as raw JSON.
    Raw(serde_json::Value),
}

impl CitationDetails {
    pub fn from_value(value: serde_json::Value) -> Self {
        match value.get("type").and_then(serde_json::Value::as_str) {
            Some("web_search_citation") => {
                let url = value
                    .get("url")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned);
                Self::WebSearchCitation { url }
            }
            _ => Self::Raw(value),
        }
    }
}

impl<'de> Deserialize<'de> for CitationDetails {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(CitationDetails::from_value(value))
    }
}

/// A `thinking` block: hidden model reasoning, sometimes summarised.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct ThinkingBlock {
    /// The full reasoning text, when available.
    pub thinking: Option<String>,
    /// Short, human-readable summaries of the reasoning.
    pub summaries: Vec<ThinkingSummary>,
}

/// A one-line summary of a [`ThinkingBlock`]'s reasoning.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct ThinkingSummary {
    /// The summary text.
    pub summary: String,
}

/// A `tool_use` block: a request to run a tool.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct ToolUseBlock {
    /// The tool name, e.g. `"Bash"`, `"artifacts"`, or `"web_search"`.
    pub name: String,
    /// The tool's input payload; opaque and tool-specific, kept verbatim.
    pub input: serde_json::Value,
}

/// A `tool_result` block: the outcome of a tool call.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct ToolResultBlock {
    /// The name of the tool that produced this result, when recorded.
    pub name: Option<String>,
    /// The result payload, usually a list of source/knowledge items.
    pub content: Vec<serde_json::Value>,
    /// Whether the tool reported an error.
    pub is_error: Option<bool>,
    /// A user-facing description of the tool call, when present.
    pub message: Option<String>,
}

/// A `voice_note` block: a transcribed voice entry.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct VoiceNoteBlock {
    /// An optional title for the note.
    pub title: Option<String>,
    /// The transcribed text.
    pub text: String,
}

// ---------------------------------------------------------------------------
// Tests — required fixtures (unknown block + citations) plus coverage
// for each named variant and for tolerant defaults.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_with_citations_parses() {
        let value = serde_json::json!({
            "type": "text",
            "text": "Example answer with a footnote.",
            "citations": [
                {
                    "uuid": "abc-123",
                    "start_index": 0,
                    "end_index": 17,
                    "details": { "type": "web_search_citation", "url": "https://example.com/example-source" }
                }
            ]
        });

        match ContentBlock::from_value(value) {
            ContentBlock::Text(text) => {
                assert_eq!(text.text, "Example answer with a footnote.");
                assert_eq!(text.citations.len(), 1);

                let citation = &text.citations[0];
                assert_eq!(citation.uuid.as_deref(), Some("abc-123"));
                assert_eq!(citation.start_index, Some(0));
                assert_eq!(citation.end_index, Some(17));
                assert!(matches!(
                    citation.details,
                    Some(CitationDetails::WebSearchCitation { url: Some(_) })
                ));
            }
            other => panic!("expected a text block, got {other:?}"),
        }
    }

    #[test]
    fn unknown_citation_detail_is_preserved_raw() {
        // An unrecognised `details.type` must fall back to Raw, not fail the load.
        let block = ContentBlock::from_value(serde_json::json!({
            "type": "text",
            "citations": [{ "details": { "type": "some_new_source", "blob": 42 } }]
        }));

        match block {
            ContentBlock::Text(text) => assert!(
                matches!(text.citations[0].details, Some(CitationDetails::Raw(_))),
                "unknown citation detail should be preserved as Raw"
            ),
            other => panic!("expected a text block, got {other:?}"),
        }
    }

    #[test]
    fn unknown_block_type_tolerates_and_reports_its_kind() {
        // `token_budget` is a real export type the model does not name yet.
        let with_type = ContentBlock::from_value(
            serde_json::json!({ "type": "token_budget", "remaining": null }),
        );
        assert!(
            matches!(with_type, ContentBlock::Raw(_)),
            "unknown type must fall back to Raw"
        );
        assert_eq!(with_type.kind(), "unknown");
        assert_eq!(with_type.raw_type(), Some("token_budget"));

        // A block with no `type` field at all also survives, reporting "unknown".
        let no_type = ContentBlock::from_value(serde_json::json!({ "weird": 1 }));
        assert!(matches!(no_type, ContentBlock::Raw(_)));
        assert_eq!(no_type.kind(), "unknown");
        assert_eq!(no_type.raw_type(), None);
    }

    #[test]
    fn known_block_types_parse_to_their_variants() {
        let thinking = ContentBlock::from_value(serde_json::json!({
            "type": "thinking",
            "thinking": "weighing options",
            "summaries": [{ "summary": "Looking something up" }]
        }));
        assert!(matches!(thinking, ContentBlock::Thinking(b) if b.summaries.len() == 1));

        let tool_use = ContentBlock::from_value(serde_json::json!({
            "type": "tool_use",
            "name": "web_search",
            "input": { "query": "example query" }
        }));
        match tool_use {
            ContentBlock::ToolUse(b) => {
                assert_eq!(b.name, "web_search");
                assert_eq!(b.input, serde_json::json!({ "query": "example query" }));
            }
            other => panic!("expected a tool_use block, got {other:?}"),
        }

        let tool_result = ContentBlock::from_value(serde_json::json!({
            "type": "tool_result",
            "name": "web_search",
            "content": [{ "type": "knowledge", "title": "Uu" }],
            "is_error": false
        }));
        assert!(
            matches!(tool_result, ContentBlock::ToolResult(b) if b.content.len() == 1 && b.is_error == Some(false))
        );

        let voice = ContentBlock::from_value(
            serde_json::json!({ "type": "voice_note", "title": "Note", "text": "transcribed" }),
        );
        assert!(
            matches!(voice, ContentBlock::VoiceNote(b) if b.text == "transcribed" && b.title.as_deref() == Some("Note"))
        );
    }

    #[test]
    fn unknown_sender_label_is_preserved() {
        let message = serde_json::from_str::<Message>(
            r#"{ "uuid": "m1", "sender": "system", "content": [] }"#,
        )
        .expect("a message with an unknown sender must parse");

        assert_eq!(message.sender, Sender::Other("system".to_string()));
        assert_eq!(message.sender.as_str(), "system");
        assert!(!message.is_human());
    }

    #[test]
    fn minimal_conversation_defaults_missing_fields() {
        // Only `uuid` and `name` are present; everything else must default.
        let conversation =
            serde_json::from_str::<Conversation>(r#"{ "uuid": "c1", "name": "Hi" }"#)
                .expect("a minimal conversation must parse");

        assert_eq!(conversation.uuid, "c1");
        assert_eq!(conversation.name, "Hi");
        assert_eq!(
            conversation.chat_messages.len(),
            0,
            "a minimal conversation has no messages"
        );
        assert_eq!(conversation.summary, None);
        assert_eq!(conversation.is_starred, None);
        assert_eq!(conversation.account, None);
    }

    #[test]
    fn full_mixed_conversation_parses_without_losing_unknown_blocks() {
        let json = serde_json::json!({
            "uuid": "c1",
            "name": "Example conversation (synthetic)",
            "summary": "A mixed test conversation",
            "created_at": "2025-01-01T00:00:00.000000Z",
            "updated_at": "2025-01-01T00:00:05.000000Z",
            "account": { "uuid": "acc-1" },
            "chat_messages": [
                {
                    "uuid": "m1",
                    "sender": "human",
                    "text": "What is the capital of France?",
                    "content": [{ "type": "text", "text": "What is the capital of France?" }],
                    "created_at": "2025-01-01T00:00:00.000000Z",
                    "updated_at": "2025-01-01T00:00:00.000000Z",
                    "parent_message_uuid": "00000000-0000-4000-8000-000000000000",
                    "index": 0
                },
                {
                    "uuid": "m2",
                    "sender": "assistant",
                    "content": [
                        { "type": "thinking", "summaries": [{ "summary": "Placeholder summary" }] },
                        { "type": "tool_use", "name": "web_search", "input": { "query": "example query" } },
                        { "type": "tool_result", "content": [{ "type": "knowledge" }], "is_error": false },
                        { "type": "token_budget", "remaining": null },
                        { "type": "voice_note", "text": "voice" }
                    ],
                    "created_at": "2025-01-01T00:00:05.000000Z",
                    "updated_at": "2025-01-01T00:00:05.000000Z",
                    "index": 1
                }
            ]
        });

        let conversation: Conversation =
            serde_json::from_value(json).expect("a mixed conversation must parse");

        assert_eq!(conversation.chat_messages.len(), 2);
        assert!(conversation.chat_messages[0].is_human());
        assert!(!conversation.chat_messages[1].is_human());

        // The assistant message keeps all five content blocks, including the unknown
        // one, which degrades to Raw rather than failing the whole load.
        let assistant = &conversation.chat_messages[1];
        let kinds: Vec<&str> = assistant.content.iter().map(ContentBlock::kind).collect();
        assert_eq!(
            kinds,
            [
                "thinking",
                "tool_use",
                "tool_result",
                "unknown",
                "voice_note"
            ]
        );
        assert!(matches!(assistant.content[3], ContentBlock::Raw(_)));
        assert_eq!(assistant.content[3].raw_type(), Some("token_budget"));
    }

    #[test]
    fn a_message_missing_its_core_fields_still_defaults_them() {
        // Guards the `#[serde(default)]` hardening: a message missing the usual fields
        // still parses, so it never takes its whole conversation with it.
        let message = serde_json::from_str::<Message>(r#"{ "uuid": "m-9", "sender": "human" }"#)
            .expect("a message missing core fields should still parse");

        assert_eq!(message.uuid, "m-9");
        assert!(message.is_human());
        assert!(
            message.content.is_empty(),
            "a missing content field defaults to an empty vec"
        );
        assert_eq!(message.text, None);
        assert_eq!(message.created_at, "");
        assert_eq!(message.updated_at, "");
        assert!(
            !message.truncated,
            "a missing truncated flag defaults to false"
        );
        assert_eq!(message.index, 0usize);
        assert!(message.parent_message_uuid.is_none());
    }
}
