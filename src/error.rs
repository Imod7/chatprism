//! Errors raised while loading a `conversations.json` export.
//!
//! A single enum wraps the two failure sources of a load — the file read and the JSON
//! parse — plus an `Unsupported` case for well-formed-but-unrecognised input, so the
//! loader and the CLI share one error type and `?` composes through it.

use std::fmt;

/// Something went wrong while loading a conversation export.
///
/// It bundles the I/O and JSON failures plus a shape-mismatch case behind one type, with
/// [`From`] conversions so the loader's `?` operator just works.
#[derive(Debug)]
pub enum LoadError {
    /// The file could not be read (missing path, permission, a read error, …).
    Io(std::io::Error),
    /// The file was read but not parsed as the JSON we expected.
    Json(serde_json::Error),
    /// The JSON parsed but was a shape chatprism does not support: it is neither a single
    /// conversation object nor an array of conversations.
    Unsupported,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io(err) => {
                write!(f, "could not read the conversation file: {err}")
            }
            LoadError::Json(err) => {
                write!(f, "could not parse the conversation file as JSON: {err}")
            }
            LoadError::Unsupported => write!(
                f,
                "unrecognised export shape: expected a conversation or an array of conversations"
            ),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Io(err) => Some(err),
            LoadError::Json(err) => Some(err),
            LoadError::Unsupported => None,
        }
    }
}

impl From<std::io::Error> for LoadError {
    fn from(err: std::io::Error) -> Self {
        LoadError::Io(err)
    }
}

impl From<serde_json::Error> for LoadError {
    fn from(err: serde_json::Error) -> Self {
        LoadError::Json(err)
    }
}

// Small, local tests: the conversions and Display the future loader will rely on.
#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn io_error_is_wrapped_with_message_and_source() {
        let io = std::io::Error::new(std::io::ErrorKind::NotFound, "no such file");
        let err = LoadError::from(io);

        assert_eq!(
            err.to_string(),
            "could not read the conversation file: no such file"
        );
        assert!(
            err.source().is_some(),
            "Io should expose its underlying source"
        );
    }

    #[test]
    fn json_error_is_wrapped_with_message_and_source() {
        let err =
            LoadError::from(serde_json::from_str::<serde_json::Value>("{ not json").unwrap_err());

        assert!(
            err.to_string().contains("could not parse"),
            "message should name the JSON failure"
        );
        assert!(
            err.source().is_some(),
            "Json should expose its underlying source"
        );
    }

    #[test]
    fn unsupported_reports_shape_and_has_no_source() {
        let err = LoadError::Unsupported;

        assert!(
            err.to_string().contains("unrecognised export shape"),
            "message should describe the shape mismatch"
        );
        assert!(
            err.source().is_none(),
            "a shape mismatch has no underlying source"
        );
    }
}
