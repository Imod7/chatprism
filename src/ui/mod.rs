//! # ui
//!
//! The egui/eframe GUI shell for chatprism.
//!
//! This module owns the window and the per-frame rendering. It reads the
//! [`crate::model::Conversation`]s (loaded by [`crate::loader`]) but knows
//! nothing about file I/O or the export shape — that boundary keeps the GUI
//! swappable and the loader UI-agnostic.

pub mod app;
// The renderer is not yet wired into `ChatPrismApp`; that lands in the
// next step. The module is public but no in-crate caller uses it yet.
#[allow(dead_code)]
pub mod markdown;

// Re-export the app at the module root so callers write `crate::ui::ChatPrismApp`
// rather than the submodule path `crate::ui::app::ChatPrismApp`.
pub use app::ChatPrismApp;
