//! Full-text search over a loaded conversation.
//!
//! A query matches a conversation's title, its summary, or any message's text —
//! case-insensitive, and an empty query matches every conversation.

use crate::model::{Conversation, Message};

/// Whether `conversation` matches `query`, case-insensitively.
///
/// The query matches the conversation's title, its summary, or any message's
/// text; an empty or whitespace-only query matches every conversation.
pub fn matches_query(conversation: &Conversation, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    conversation_text(conversation)
        .to_lowercase()
        .contains(&needle)
}

/// The conversation's title, an optional summary, and every message's text.
fn conversation_text(conversation: &Conversation) -> String {
    let mut text = conversation.name.clone();
    if let Some(summary) = &conversation.summary {
        text.push('\n');
        text.push_str(summary);
    }
    for message in &conversation.chat_messages {
        text.push('\n');
        text.push_str(&message_text(message));
    }
    text
}

/// A message's `text` view (when present) and its content blocks' text.
fn message_text(message: &Message) -> String {
    let mut text = String::new();
    if let Some(view) = &message.text {
        text.push_str(view);
    }
    for block in &message.content {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&block.search_text());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ContentBlock, Conversation};
    use serde_json::json;
    use std::borrow::Cow;

    /// A one-message conversation; its `body` sits in both the flat `text` view
    /// and a `Text` block, so one test covers a body hit and a block hit.
    fn conversation_with_body(title: &str, body: &str) -> Conversation {
        serde_json::from_value(json!({
            "uuid": "c",
            "name": title,
            "chat_messages": [{
                "uuid": "m",
                "sender": "human",
                "text": body,
                "content": [{ "type": "text", "text": body }],
            }]
        }))
        .expect("a synthetic conversation must parse")
    }

    #[test]
    fn empty_query_matches_every_conversation() {
        let conversation = conversation_with_body("Quarterly planning", "nothing to find here");
        assert!(matches_query(&conversation, ""));
        assert!(matches_query(&conversation, "   "));
        assert!(matches_query(&conversation, "\t\n"));
    }

    #[test]
    fn query_matches_the_title_only() {
        let conversation = conversation_with_body("Quarterly planning", "we discussed sales");
        assert!(matches_query(&conversation, "planning"));
    }

    #[test]
    fn query_matches_the_message_text() {
        let conversation = conversation_with_body("No hint in the title", "the capital of France");
        assert!(matches_query(&conversation, "france"));
    }

    #[test]
    fn query_with_no_match_returns_false() {
        let conversation = conversation_with_body("Quarterly planning", "we discussed sales");
        assert!(!matches_query(&conversation, "zephyr"));
    }

    #[test]
    fn matching_is_case_insensitive() {
        let conversation = conversation_with_body("Python", "lowercase body");
        assert!(matches_query(&conversation, "PYTHON"));
        assert!(matches_query(&conversation, "python"));
        assert!(matches_query(&conversation, "Python"));
    }

    #[test]
    fn non_text_blocks_contribute_to_the_search() {
        let conversation: Conversation = serde_json::from_value(json!({
            "uuid": "c",
            "name": "nothing in the title",
            "chat_messages": [{
                "uuid": "m",
                "sender": "assistant",
                "content": [
                    { "type": "thinking", "summaries": [{ "summary": "checking the weather" }] },
                    { "type": "tool_use", "name": "web_search", "input": { "query": "paris" } },
                    { "type": "token_budget", "remaining": null }
                ]
            }]
        }))
        .expect("a conversation of non-text blocks must parse");

        // A thinking summary, a tool's name, and its input JSON are all reachable,
        // and the raw block carries its own JSON, which still contains "token_budget".
        assert!(matches_query(&conversation, "weather"));
        assert!(matches_query(&conversation, "web_search"));
        assert!(matches_query(&conversation, "paris"));
        assert!(matches_query(&conversation, "token_budget"));
    }

    #[test]
    fn search_text_borrows_a_text_block_without_dropping() {
        let block = ContentBlock::from_value(json!({
            "type": "text",
            "text": "hello world",
            "citations": [{ "details": { "type": "some_new_source", "blob": 42 } }]
        }));
        // A `Text` block borrows its text; its (unrecognised) citation detail is
        // preserved by the model but is not part of the block's text.
        assert_eq!(block.search_text(), "hello world");
        assert!(matches!(block.search_text(), Cow::Borrowed(_)));
    }
}
