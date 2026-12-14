//! # ui
//!
//! The egui/eframe GUI shell for chatprism.
//!
//! This module owns the window and the per-frame rendering. It reads the
//! [`crate::model::Conversation`]s (loaded by [`crate::loader`]) but knows
//! nothing about file I/O or the export shape — that boundary keeps the GUI
//! swappable and the loader UI-agnostic.

pub mod app;

// Re-export the app at the module root so callers write `crate::ui::ChatPrismApp`
// rather than the submodule path `crate::ui::app::ChatPrismApp`.
pub use app::ChatPrismApp;
