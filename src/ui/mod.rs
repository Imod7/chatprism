//! # ui
//!
//! The egui/eframe GUI shell for chatprism.
//!
//! This module owns the window and the per-frame rendering. It reads the
//! [`crate::model::Conversation`]s (loaded by [`crate::loader`]) but knows
//! nothing about file I/O or the export shape — that boundary keeps the GUI
//! swappable and the loader UI-agnostic.

pub mod app;
pub mod markdown;

// Re-export the app and the markdown renderer at the module root so callers
// write `crate::ui::ChatPrismApp` and `crate::ui::render_markdown`.
pub use app::ChatPrismApp;
pub use markdown::render_markdown;
