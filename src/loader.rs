//! Tolerant loading of a `conversations.json` export into [`Conversation`]s.
//!
//! - **Array or single.** A top-level JSON array is parsed element by element; a lone
//!   object is one conversation. Neither (a bare scalar/null) is [`LoadError::Unsupported`].
//! - **Skip, don't crash.** Each entry is decoded with the tolerant [`crate::model`]; the
//!   ones that still fail are recorded in [`Loaded::skipped`] with a reason, not fatal.
//!
//! A failure of the *file itself* (a missing path, an unparseable blob) *is* a hard error,
//! since there is no partial result to return.

use std::path::Path;

use serde_json::Value;

use crate::error::LoadError;
use crate::model::Conversation;

/// One conversation entry that could not be parsed, *even tolerantly*.
#[derive(Debug, Clone, PartialEq)]
pub struct SkippedItem {
    /// Position within the top-level array (`Some`); `None` when the lone top-level object
    /// itself failed to parse.
    pub index: Option<usize>,
    /// A short human-readable reason: the underlying serde parse-error message.
    pub reason: String,
}

/// The outcome of a tolerant load: what parsed, plus what was skipped.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The conversations that parsed successfully.
    pub conversations: Vec<Conversation>,
    /// The entries that were skipped, in original order.
    pub skipped: Vec<SkippedItem>,
}

/// Read `path` and parse it tolerantly into a [`Loaded`].
///
/// Per-entry problems are *not* errors — they land in [`Loaded::skipped`].
///
/// # Errors
///
/// * [`LoadError::Io`] — the file could not be read.
/// * [`LoadError::Json`] — the bytes were not valid JSON at all.
/// * [`LoadError::Unsupported`] — the JSON was valid but was neither an array of conversations
///   nor a single conversation object.
pub fn load<P: AsRef<Path>>(path: P) -> Result<Loaded, LoadError> {
    let bytes = std::fs::read(path)?;
    parse_json(&bytes)
}

/// Parse conversation JSON bytes tolerantly (see the module docs for the rules).
///
/// `pub(crate)` so the tests can exercise parsing from in-memory JSON without a file on disk.
///
/// # Errors
///
/// * [`LoadError::Json`] — the bytes were not valid JSON at all.
/// * [`LoadError::Unsupported`] — the JSON was valid but was neither an array of conversations
///   nor a single conversation object.
pub(crate) fn parse_json(bytes: &[u8]) -> Result<Loaded, LoadError> {
    // Parse the whole document first: a single unparseable blob is a hard error.
    let document: Value = serde_json::from_slice(bytes)?;

    match document {
        Value::Array(entries) => {
            let mut conversations = Vec::with_capacity(entries.len());
            let mut skipped: Vec<SkippedItem> = Vec::new();

            for (index, entry) in entries.into_iter().enumerate() {
                match serde_json::from_value::<Conversation>(entry) {
                    Ok(conversation) => conversations.push(conversation),
                    Err(error) => skipped.push(SkippedItem {
                        index: Some(index),
                        reason: error.to_string(),
                    }),
                }
            }

            Ok(Loaded {
                conversations,
                skipped,
            })
        }
        Value::Object(fields) => {
            // A single conversation object, read under the same rules.
            let (conversations, skipped) =
                match serde_json::from_value::<Conversation>(Value::Object(fields)) {
                    Ok(conversation) => (vec![conversation], Vec::new()),
                    Err(error) => (
                        Vec::new(),
                        vec![SkippedItem {
                            index: None,
                            reason: error.to_string(),
                        }],
                    ),
                };

            Ok(Loaded {
                conversations,
                skipped,
            })
        }
        _ => Err(LoadError::Unsupported),
    }
}

// Keep the tests local and self-contained: in-memory JSON (no fixtures on disk needed yet).
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn bytes_of(value: &Value) -> Vec<u8> {
        value.to_string().into_bytes()
    }

    #[test]
    fn an_array_of_conversations_is_parsed_in_full() {
        let bytes = bytes_of(&json!([
            {},
            {"uuid": "b", "name": "Second", "chat_messages": []}
        ]));

        let loaded = parse_json(&bytes).expect("a clean array should parse");

        assert_eq!(loaded.conversations.len(), 2);
        assert_eq!(loaded.skipped.len(), 0, "nothing should be skipped");
    }

    #[test]
    fn a_lone_object_is_one_conversation() {
        let bytes = bytes_of(&json!({
            "uuid": "solo",
            "name": "Only one",
            "chat_messages": []
        }));

        let loaded = parse_json(&bytes).expect("a lone object should parse");

        assert_eq!(loaded.conversations.len(), 1);
        assert_eq!(
            loaded.skipped.len(),
            0,
            "a lone object should not be skipped"
        );
    }

    #[test]
    fn malformed_entries_are_skipped_the_good_ones_survive() {
        // entry 1: a JSON string, not an object → not a conversation → skip
        // entry 2: `chat_messages` is a number, not an array → fails parse → skip
        let bytes = bytes_of(&json!([
            {"uuid": "ok", "name": "Kept"},
            "i am not an object",
            {"chat_messages": 99}
        ]));

        let loaded = parse_json(&bytes).expect("malformed entries are skipped, not fatal");

        assert_eq!(
            loaded.conversations.len(),
            1,
            "only the good entry survives"
        );
        assert_eq!(loaded.skipped.len(), 2, "the two bad entries are recorded");
        assert_eq!(loaded.skipped[0].index, Some(1usize));
        assert_eq!(loaded.skipped[1].index, Some(2usize));
    }

    #[test]
    fn a_top_level_that_is_not_a_list_or_object_is_unsupported() {
        for raw in ["\"just a string\"", "42", "true"] {
            let err = parse_json(raw.as_bytes())
                .expect_err("a non-array / non-object top level is unsupported");
            assert!(matches!(err, crate::error::LoadError::Unsupported));
        }
    }

    #[test]
    fn unparseable_json_is_a_json_error() {
        let err = parse_json(b"{ not valid json")
            .expect_err("truncated JSON should be a hard Json error");
        assert!(matches!(err, crate::error::LoadError::Json(_)));
    }

    #[test]
    fn a_missing_file_reports_an_io_error() {
        let err =
            load("/no/such/path/conversations.json").expect_err("a missing file is an I/O error");
        assert!(matches!(err, crate::error::LoadError::Io(_)));
    }

    #[test]
    fn the_synthetic_fixture_pares_to_two_conversations_no_skips() {
        let loaded = load("testdata/test-conversations.json")
            .expect("the synthetic fixture should parse cleanly");

        assert_eq!(
            loaded.conversations.len(),
            2,
            "fixture has two conversations"
        );
        assert!(
            loaded.skipped.is_empty(),
            "the clean fixture has no malformed entries"
        );
        assert_eq!(
            loaded.conversations[0].name,
            "Example conversation (synthetic)"
        );
        assert_eq!(
            loaded.conversations[0].chat_messages.len(),
            2,
            "conv-1 has a human + an assistant turn"
        );
    }

    #[test]
    fn a_malformed_entry_is_skipped_not_fatal() {
        // One good conversation and one entry that is not a conversation object.
        let bytes = br#"[ { "uuid": "ok", "name": "Kept" }, "this entry is not an object" ]"#;

        let loaded = parse_json(bytes).expect("a malformed entry is skipped, not fatal");

        assert_eq!(
            loaded.conversations.len(),
            1,
            "only the good entry survives"
        );
        assert_eq!(
            loaded.skipped.len(),
            1,
            "the bad entry is recorded as skipped"
        );
        assert_eq!(loaded.skipped[0].index, Some(1usize));
    }
}
