//! Rendering helpers shared between the GUI and non-UI consumers.
//!
//! [`highlight`] caches a `SyntaxSet` and `Theme` once (not per frame) and
//! produces `ColorSpan` runs that the markdown renderer lays out as colored
//! code in fenced blocks.

pub mod highlight;

// Re-export the main types at the module root so callers write
// `crate::render::Highlighter` rather than the submodule path.
pub use highlight::{ColorSpan, Highlighter};
