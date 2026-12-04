//! Pure-Rust subtitle parsing, font discovery and packing.
//!
//! This layer has no nsh dependency, so it can be tested in isolation and
//! reused by the analysis and UI layers.

/// ASS/SSA style and dialogue parsing.
pub mod ass;
/// Byte-to-text decoding with BOM and legacy encoding support.
pub mod encoding;
/// Font-face and coverage records shared by providers and the UI.
pub mod face;
/// Cached font file bytes and parsed name tables.
pub mod face_cache;
/// Per-glyph fallback planning with libass's ten-face limit.
pub mod fallback;
/// Font matching, system indexing and character coverage.
pub mod font;
/// libass-compatible font selection scoring.
pub mod matching;
/// Metadata read from a font file.
pub mod metadata;
/// Parsed subtitle and style request records.
pub mod model;
/// Copy/ZIP packing and manifest generation.
pub mod pack;
/// Native platform font providers and backend switching.
pub mod platform;
/// The backend switch over the indexed providers.
pub mod provider_set;
/// Writing-system classification for the coverage panel.
pub mod script;
