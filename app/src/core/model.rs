//! Data records shared by the parser, analysis, packing and UI layers.
//!
//! These are deliberately plain records: the modules that own behavior take
//! them by reference and return new values rather than exposing mutable
//! internals.

use std::{collections::BTreeSet, fmt, path::PathBuf};

/// One subtitle document parsed from an `.ass` or `.ssa` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleDoc {
    /// Absolute or user-selected path of the subtitle.
    pub path: PathBuf,
    /// File name without its directory, kept for display and manifests.
    pub file_name: String,
    /// One entry per `Style:` row, in file order.
    pub styles: Vec<StyleFontRequest>,
    /// Number of `Dialogue:` rows, including rows whose style is unknown.
    pub dialogue_count: usize,
    /// Font names declared in a `[Fonts]` section.
    pub embedded_fonts: Vec<EmbeddedFont>,
    /// Encoding used to decode the file before parsing.
    pub source_encoding: SourceEncoding,
}

impl SubtitleDoc {
    /// Human-readable name for this document.
    #[must_use]
    pub const fn display_name(&self) -> &str {
        self.file_name.as_str()
    }
}

/// A font request collected from one `Style:` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleFontRequest {
    /// ASS style name (`Default`, `Note`, …).
    pub style_name: String,
    /// Requested font family from the `Fontname` field.
    pub family: String,
    /// Whether the style asks for bold text.
    pub bold: bool,
    /// Whether the style asks for italic text.
    pub italic: bool,
    /// Raw ASS `Encoding` field; negative values mean automatic.
    pub encoding: i32,
    /// Number of dialogue lines that use this style.
    pub usage: usize,
    /// Non-whitespace characters used by this style's dialogue text.
    pub chars: BTreeSet<char>,
    /// Characters in first-seen text order; used for libass-style per-glyph
    /// fallback ordering. May be empty for records built by callers that only
    /// have a set.
    pub char_order: Vec<char>,
    /// First dialogue text this style uses, with override tags removed and
    /// whitespace collapsed; the preview's sample content.
    pub sample: String,
}

impl StyleFontRequest {
    /// Creates an empty style request with no usage yet.
    #[must_use]
    pub const fn new(
        style_name: String,
        family: String,
        bold: bool,
        italic: bool,
        encoding: i32,
    ) -> Self {
        Self {
            style_name,
            family,
            bold,
            italic,
            encoding,
            usage: 0,
            chars: BTreeSet::new(),
            char_order: Vec::new(),
            sample: String::new(),
        }
    }

    /// Increments usage by one, returning an error message when the counter
    /// cannot grow (only possible if it already equals `usize::MAX`).
    /// # Errors
    ///
    /// Returns a message when the counter overflowed.
    pub fn increment_usage(&mut self) -> Result<(), &'static str> {
        self.usage = self
            .usage
            .checked_add(1)
            .ok_or("style usage counter overflowed")?;
        Ok(())
    }
}

/// One name declared under a `[Fonts]` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedFont {
    /// Original `fontname:` value.
    pub name: String,
    /// Decoded `UUencode` font bytes, empty when the attachment is only a\n    /// marker or could not be decoded.
    pub data: Vec<u8>,
    /// Decode failure text, when the attachment was present but malformed.
    pub decode_error: Option<String>,
}

impl EmbeddedFont {
    /// Creates an embedded-font marker without decoded bytes.
    #[must_use]
    pub const fn new(name: String) -> Self {
        Self {
            name,
            data: Vec::new(),
            decode_error: None,
        }
    }

    /// Creates an embedded font with decoded bytes.
    #[must_use]
    pub const fn with_data(name: String, data: Vec<u8>) -> Self {
        Self {
            name,
            data,
            decode_error: None,
        }
    }

    /// Creates a record for an attachment whose data could not be decoded.
    #[must_use]
    pub const fn invalid(name: String, error: String) -> Self {
        Self {
            name,
            data: Vec::new(),
            decode_error: Some(error),
        }
    }

    /// Whether decoded font bytes are available.
    #[must_use]
    pub const fn has_data(&self) -> bool {
        !self.data.is_empty()
    }
}

/// The encoding that decoded a subtitle successfully.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceEncoding(&'static str);

impl SourceEncoding {
    /// UTF-8 without a byte-order mark.
    pub const UTF_8: Self = Self("UTF-8");
    /// UTF-8 with a byte-order mark.
    pub const UTF_8_BOM: Self = Self("UTF-8 BOM");
    /// UTF-16 little-endian.
    pub const UTF_16_LE: Self = Self("UTF-16LE");
    /// UTF-16 big-endian.
    pub const UTF_16_BE: Self = Self("UTF-16BE");

    /// Wraps an encoding name reported by `encoding_rs`.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// Returns the display name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for SourceEncoding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}
