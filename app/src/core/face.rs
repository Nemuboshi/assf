//! Font-face and coverage records shared by providers, matching and the UI.
//!
//! These records deliberately hold no behavior beyond display helpers, so the
//! provider layer and the fallback planner can both use them without a module
//! cycle.

use std::path::PathBuf;

/// The source of a resolved face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontSource {
    /// A font installed on the system.
    System,
    /// A face shipped in the subtitle.
    Embedded,
    /// A face selected by GDI and reverse-resolved to a file.
    Gdi,
    /// No face was found.
    Missing,
}

/// One resolved font face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    /// Family name shown in the UI.
    pub family: String,
    /// Subfamily such as `Regular`, `Bold` or `Italic`.
    pub subfamily: String,
    /// Full name when known; falls back to family + subfamily.
    pub full_name: String,
    /// PostScript name when known.
    pub postscript_name: String,
    /// File path, when the face is a system file.
    pub path: Option<PathBuf>,
    /// Face index inside a TTC/OTC collection.
    pub face_index: u32,
    /// OS/2 weight value.
    pub weight: u16,
    /// Whether the face is italic or oblique.
    pub italic: bool,
    /// Where the face came from.
    pub source: FontSource,
}

impl FontFace {
    /// The path or a readable placeholder.
    #[must_use]
    pub fn display_path(&self) -> String {
        self.path.as_ref().map_or_else(
            || match self.source {
                FontSource::Embedded => "字幕附件".to_owned(),
                FontSource::Gdi => "GDI 反查未命中".to_owned(),
                FontSource::Missing | FontSource::System => "—".to_owned(),
            },
            |path| path.display().to_string(),
        )
    }
}

/// Requested and missing characters for one face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    /// Number of requested characters.
    pub requested: usize,
    /// Characters absent from the face's cmap.
    pub missing: Vec<char>,
}

impl Coverage {
    /// Creates an empty, complete coverage record.
    #[must_use]
    pub const fn complete(requested: usize) -> Self {
        Self {
            requested,
            missing: Vec::new(),
        }
    }

    /// Whether every requested character is present.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.missing.is_empty()
    }

    /// Number of missing characters.
    #[must_use]
    pub const fn missing_count(&self) -> usize {
        self.missing.len()
    }
}
