//! ASS/SSA parsing for styles, dialogue usage and embedded font markers.
//!
//! The parser intentionally consumes text that was already decoded by
//! [`crate::core::encoding`], so it never guesses bytes itself.

use std::{collections::BTreeSet, path::PathBuf};

use thiserror::Error;

use crate::core::model::{EmbeddedFont, SourceEncoding, StyleFontRequest, SubtitleDoc};

/// A parse failure with the one-based subtitle line that caused it.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AssError {
    /// A line could not be interpreted.
    #[error("line {line}: {message}")]
    Line {
        /// One-based line number.
        line: usize,
        /// Human-readable reason.
        message: String,
    },
    /// A `Style:` or `Dialogue:` row appeared before its `Format:` row.
    #[error("missing Format: before {kind}")]
    MissingFormat {
        /// The row kind that needs a format.
        kind: &'static str,
    },
    /// The dialogue counter overflowed.
    #[error("dialogue counter overflowed")]
    CounterOverflow,
}

/// One parsed section of an ASS file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    ScriptInfo,
    Styles,
    Events,
    Fonts,
}

/// Parses decoded ASS/SSA text.
///
/// # Errors
///
/// Returns [`AssError`] when a style or dialogue row is malformed, when a
/// row appears before its `Format:` declaration, or when a counter overflows.
pub fn parse_ass(
    text: &str,
    path: PathBuf,
    source_encoding: SourceEncoding,
) -> Result<SubtitleDoc, AssError> {
    let file_name = path
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .map_or_else(|| "subtitle.ass".to_owned(), ToOwned::to_owned);
    let mut section = Section::None;
    let mut style_format: Option<Vec<String>> = None;
    let mut event_format: Option<Vec<String>> = None;
    let mut styles: Vec<StyleFontRequest> = Vec::new();
    let mut embedded_fonts: Vec<EmbeddedFont> = Vec::new();
    let mut embedded_pending: Option<PendingEmbedded> = None;
    let mut dialogue_count = 0_usize;

    for (index, line) in text.lines().enumerate() {
        let line_number = index.checked_add(1).ok_or(AssError::CounterOverflow)?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(name) = section_name(trimmed) {
            if section == Section::Fonts {
                flush_embedded(&mut embedded_pending, &mut embedded_fonts);
            }
            section = match name.to_ascii_lowercase().as_str() {
                "script info" => Section::ScriptInfo,
                "v4+ styles" | "v4 styles" => Section::Styles,
                "events" => Section::Events,
                "fonts" => Section::Fonts,
                _ => Section::None,
            };
            continue;
        }
        if section == Section::Fonts {
            if trimmed
                .get(..9)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("fontname:"))
            {
                flush_embedded(&mut embedded_pending, &mut embedded_fonts);
                let name = trimmed.get(9..).map_or("", str::trim);
                if !name.is_empty() {
                    embedded_pending = Some(PendingEmbedded {
                        name: name.to_owned(),
                        encoded: String::new(),
                    });
                }
                continue;
            }
            if let Some(pending) = embedded_pending.as_mut() {
                pending.encoded.push_str(trimmed);
            }
            continue;
        }
        if trimmed.starts_with(';') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim_start();
        match section {
            Section::Styles => {
                if key.eq_ignore_ascii_case("Format") {
                    style_format = Some(parse_format(value));
                } else if key.eq_ignore_ascii_case("Style") {
                    parse_style(value, line_number, style_format.as_deref(), &mut styles)?;
                }
            }
            Section::Events => {
                if key.eq_ignore_ascii_case("Format") {
                    event_format = Some(parse_format(value));
                } else if key.eq_ignore_ascii_case("Dialogue") {
                    dialogue_count = dialogue_count
                        .checked_add(1)
                        .ok_or(AssError::CounterOverflow)?;
                    parse_dialogue(value, line_number, event_format.as_deref(), &mut styles)?;
                }
            }
            Section::Fonts | Section::None | Section::ScriptInfo => {}
        }
    }
    flush_embedded(&mut embedded_pending, &mut embedded_fonts);

    Ok(SubtitleDoc {
        path,
        file_name,
        styles,
        dialogue_count,
        embedded_fonts,
        source_encoding,
    })
}

fn section_name(line: &str) -> Option<&str> {
    if !line.starts_with('[') || !line.ends_with(']') {
        return None;
    }
    Some(line.trim_start_matches('[').trim_end_matches(']').trim())
}

/// One `[Fonts]` attachment while its data lines are being collected.
struct PendingEmbedded {
    name: String,
    encoded: String,
}

fn flush_embedded(pending: &mut Option<PendingEmbedded>, fonts: &mut Vec<EmbeddedFont>) {
    let Some(pending) = pending.take() else {
        return;
    };
    if pending.encoded.is_empty() {
        if !fonts
            .iter()
            .any(|font| font.name.eq_ignore_ascii_case(&pending.name))
        {
            fonts.push(EmbeddedFont::new(pending.name));
        }
        return;
    }
    match decode_font_data(&pending.encoded) {
        Ok(data) => fonts.push(EmbeddedFont::with_data(pending.name, data)),
        Err(error) => fonts.push(EmbeddedFont::invalid(pending.name, error)),
    }
}

/// Decodes the `UUencode` variant used by `ASS` `[Fonts]` attachments.
///
/// `libass` reads the data lines as one string and decodes each four
/// characters as three bytes, least-significant six bits first in the source
/// order: the first character supplies bits 18–23, the second 12–17, the third
/// 6–11 and the fourth 0–5 (`ass.c:decode_chars`). A trailing group of two
/// characters yields one byte and three characters yield two.
fn decode_font_data(encoded: &str) -> Result<Vec<u8>, String> {
    let bytes = encoded.as_bytes();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if bytes.len() % 4 == 1 {
        return Err("embedded font data has an invalid encoded length".to_owned());
    }
    let mut output = Vec::with_capacity(bytes.len().checked_div(4).unwrap_or(0).saturating_mul(3));
    let mut index = 0_usize;
    while index < bytes.len() {
        let remaining = bytes.len().saturating_sub(index);
        let take = remaining.min(4);
        let mut value: u32 = 0;
        for offset in 0..take {
            let byte = *bytes
                .get(index.saturating_add(offset))
                .ok_or_else(|| "embedded font data ended early".to_owned())?;
            if !(33..=96).contains(&byte) {
                return Err(format!(
                    "embedded font data contains an invalid byte 0x{byte:02X}"
                ));
            }
            let six = u32::from(byte.saturating_sub(33));
            let shift = u32::try_from(3_usize.saturating_sub(offset))
                .map_err(|_| "embedded font data shift overflow".to_owned())?
                .saturating_mul(6);
            value |= six
                .checked_shl(shift)
                .ok_or_else(|| "embedded font data shift overflow".to_owned())?;
        }
        output.push(
            u8::try_from(value >> 16).map_err(|_| "embedded font data byte overflow".to_owned())?,
        );
        if take >= 3 {
            output.push(
                u8::try_from((value >> 8) & 0xFF)
                    .map_err(|_| "embedded font data byte overflow".to_owned())?,
            );
        }
        if take >= 4 {
            output.push(
                u8::try_from(value & 0xFF)
                    .map_err(|_| "embedded font data byte overflow".to_owned())?,
            );
        }
        index = index.saturating_add(take);
    }
    Ok(output)
}

fn parse_format(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|field| field.trim().to_owned())
        .collect()
}

fn parse_style(
    value: &str,
    line: usize,
    format: Option<&[String]>,
    styles: &mut Vec<StyleFontRequest>,
) -> Result<(), AssError> {
    let format = format.ok_or(AssError::MissingFormat { kind: "Style:" })?;
    let fields = split_style_fields(value, format, line)?;
    let style_name = field_owned(format, &fields, "Name")
        .ok_or_else(|| line_error(line, "style has no Name field"))?;
    let family = field_owned(format, &fields, "Fontname")
        .ok_or_else(|| line_error(line, "style has no Fontname field"))?;
    let bold = parse_toggle(field_owned(format, &fields, "Bold"), line, "Bold")?;
    let italic = parse_toggle(field_owned(format, &fields, "Italic"), line, "Italic")?;
    let encoding = parse_encoding(field_owned(format, &fields, "Encoding"), line)?;
    styles.push(StyleFontRequest::new(
        style_name.to_owned(),
        family.to_owned(),
        bold,
        italic,
        encoding,
    ));
    Ok(())
}

/// Splits a `Style:` row into one field per `Format:` column.
///
/// Font family names very occasionally contain a comma (design §6.7). A plain
/// left-to-right split would shift every later column, so when there are more
/// comma-separated tokens than columns, the extra commas are folded back into
/// the `Fontname` column (and only that column).
fn split_style_fields(
    value: &str,
    format: &[String],
    line: usize,
) -> Result<Vec<String>, AssError> {
    let raw_tokens: Vec<&str> = value.split(',').collect();
    if raw_tokens.len() == format.len() {
        return Ok(raw_tokens
            .iter()
            .map(|token| token.trim().to_owned())
            .collect());
    }
    if let Some(extra) = raw_tokens.len().checked_sub(format.len())
        && extra > 0
        && let Some(font_index) = format
            .iter()
            .position(|column| column.eq_ignore_ascii_case("Fontname"))
        && let Some(join_end) = font_index.checked_add(extra)
        && raw_tokens.len() > join_end
    {
        let mut fields: Vec<String> = Vec::with_capacity(format.len());
        if let Some(prefix) = raw_tokens.get(0..font_index) {
            fields.extend(prefix.iter().map(|token| token.trim().to_owned()));
        }
        let joined = raw_tokens
            .get(font_index..=join_end)
            .map_or_else(String::new, |slice| slice.join(",").trim().to_owned());
        fields.push(joined);
        if let Some(suffix_from) = join_end.checked_add(1)
            && let Some(suffix) = raw_tokens.get(suffix_from..)
        {
            fields.extend(suffix.iter().map(|token| token.trim().to_owned()));
        }
        if fields.len() == format.len() {
            return Ok(fields);
        }
    }
    Err(line_error(
        line,
        "row does not match its Format: field count",
    ))
}

fn field_owned<'a>(format: &[String], fields: &'a [String], name: &str) -> Option<&'a str> {
    let index = format
        .iter()
        .position(|column| column.eq_ignore_ascii_case(name))?;
    fields.get(index).map(String::as_str)
}

fn parse_dialogue(
    value: &str,
    line: usize,
    format: Option<&[String]>,
    styles: &mut [StyleFontRequest],
) -> Result<(), AssError> {
    let format = format.ok_or(AssError::MissingFormat { kind: "Dialogue:" })?;
    let fields = split_fields(value, format.len(), line)?;
    let style_name = field(format, &fields, "Style")
        .ok_or_else(|| line_error(line, "dialogue has no Style field"))?;
    let text = field(format, &fields, "Text")
        .ok_or_else(|| line_error(line, "dialogue has no Text field"))?;
    if let Some(style) = styles
        .iter_mut()
        .find(|style| style.style_name.eq_ignore_ascii_case(style_name))
    {
        style
            .increment_usage()
            .map_err(|message| line_error(line, message))?;
        let (chars, order, sample) = dialogue_chars(text);
        style.chars.extend(chars);
        if style.sample.is_empty() && !sample.is_empty() {
            style.sample = sample.chars().take(80).collect();
        }
        for character in order {
            if !style.char_order.contains(&character) {
                style.char_order.push(character);
            }
        }
    }
    Ok(())
}

fn split_fields(value: &str, count: usize, line: usize) -> Result<Vec<&str>, AssError> {
    if count == 0 {
        return Err(line_error(line, "Format: has no fields"));
    }
    let fields: Vec<&str> = value.splitn(count, ',').map(str::trim).collect();
    if fields.len() != count {
        return Err(line_error(line, "row has fewer fields than its Format:"));
    }
    Ok(fields)
}

fn field<'a>(format: &[String], fields: &[&'a str], name: &str) -> Option<&'a str> {
    let index = format
        .iter()
        .position(|candidate| candidate.eq_ignore_ascii_case(name))?;
    fields.get(index).copied()
}

fn parse_toggle(value: Option<&str>, line: usize, name: &str) -> Result<bool, AssError> {
    let Some(raw) = value else {
        return Ok(false);
    };
    let parsed = raw
        .parse::<i32>()
        .map_err(|_| line_error(line, format!("{name} is not an integer")))?;
    Ok(parsed != 0)
}

fn parse_encoding(value: Option<&str>, line: usize) -> Result<i32, AssError> {
    let Some(raw) = value else {
        return Ok(1);
    };
    raw.parse::<i32>()
        .map_err(|_| line_error(line, "Encoding is not an integer"))
}

fn dialogue_chars(text: &str) -> (BTreeSet<char>, Vec<char>, String) {
    let mut chars = BTreeSet::new();
    let mut order = Vec::new();
    let mut sample = String::new();
    let mut in_override = false;
    let mut iter = text.chars();
    while let Some(character) = iter.next() {
        if in_override {
            if character == '}' {
                in_override = false;
            }
            continue;
        }
        let value = match character {
            '{' => {
                in_override = true;
                None
            }
            '\\' => {
                // `\N`/`\n` are line breaks and `\h` is a hard space; none of
                // them are glyphs the font must cover. Any other escape
                // (`\,`, `\;`, `\{`, `\}` …) is the literal character.
                match iter.next() {
                    Some('N' | 'n' | 'h') => {
                        sample.push(' ');
                        None
                    }
                    Some(escaped) if !escaped.is_whitespace() => Some(escaped),
                    _ => None,
                }
            }
            value if !value.is_whitespace() => Some(value),
            _ => {
                sample.push(' ');
                None
            }
        };
        if let Some(value) = value {
            sample.push(value);
            if chars.insert(value) {
                order.push(value);
            }
        }
    }
    let sample = sample.split_whitespace().collect::<Vec<_>>().join(" ");
    (chars, order, sample)
}

fn line_error(line: usize, message: impl Into<String>) -> AssError {
    AssError::Line {
        line,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{AssError, dialogue_chars, parse_ass};
    use crate::core::model::SourceEncoding;

    const SAMPLE: &str = r"[Script Info]
Title: Test
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, Bold, Italic, Encoding
Style: Default,Arial,20,&H00FFFFFF,-1,0,1
Style: Note,Times New Roman,18,&H00FFFFFF,0,-1,134
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hello{\i1} world\NNext
Dialogue: 0,0:00:02.00,0:00:03.00,Note,,0,0,0,,Second line
[Fonts]
fontname: Arial
";

    #[test]
    fn parses_styles_usage_and_chars() -> Result<(), AssError> {
        let doc = parse_ass(SAMPLE, PathBuf::from("sub.ass"), SourceEncoding::UTF_8)?;
        assert_eq!(doc.styles.len(), 2);
        assert_eq!(doc.dialogue_count, 2);
        let default = doc.styles.first().ok_or(AssError::CounterOverflow)?;
        assert_eq!(default.style_name, "Default");
        assert_eq!(default.family, "Arial");
        assert!(default.bold);
        assert!(!default.italic);
        assert_eq!(default.usage, 1);
        assert!(default.chars.contains(&'H'));
        assert!(!default.chars.contains(&'i'));
        let note = doc.styles.get(1).ok_or(AssError::CounterOverflow)?;
        assert!(note.italic);
        assert_eq!(note.encoding, 134);
        assert_eq!(note.usage, 1);
        assert_eq!(
            doc.embedded_fonts.first().map(|f| f.name.as_str()),
            Some("Arial")
        );
        Ok(())
    }

    #[test]
    fn v4_style_section_is_accepted() -> Result<(), AssError> {
        let text = "[V4 Styles]\nFormat: Name, Fontname, Bold, Italic, Encoding\nStyle: Default,SimHei,1,0,134\n";
        let doc = parse_ass(text, PathBuf::from("v4.ssa"), SourceEncoding::UTF_8)?;
        assert_eq!(
            doc.styles.first().map(|s| s.family.as_str()),
            Some("SimHei")
        );
        Ok(())
    }

    #[test]
    fn missing_format_is_an_error() {
        let text = "[V4+ Styles]\nStyle: Default,Arial,20\n";
        assert!(matches!(
            parse_ass(text, PathBuf::from("bad.ass"), SourceEncoding::UTF_8),
            Err(AssError::MissingFormat { .. })
        ));
    }

    #[test]
    fn malformed_encoding_is_a_line_error() {
        let text = "[V4+ Styles]\nFormat: Name, Fontname, Encoding\nStyle: Default,Arial,abc\n";
        assert!(matches!(
            parse_ass(text, PathBuf::from("bad.ass"), SourceEncoding::UTF_8),
            Err(AssError::Line { .. })
        ));
    }

    #[test]
    fn dialogue_chars_ignore_overrides_and_newlines() {
        let (chars, _, sample) = dialogue_chars(r"你好{\b1}世界\Nnext");
        assert_eq!(sample, "你好世界 next");
        assert!(chars.contains(&'你'));
        assert!(chars.contains(&'n'));
        assert!(!chars.contains(&'b'));
    }

    #[test]
    fn hard_space_escape_is_not_a_glyph() {
        let (chars, _, sample) = dialogue_chars(r"a\hb\,c");
        assert_eq!(sample, "a b,c");
        assert!(chars.contains(&'a'));
        assert!(chars.contains(&'b'));
        assert!(chars.contains(&','));
        assert!(!chars.contains(&'h'));
    }

    #[test]
    fn comma_in_fontname_keeps_columns() -> Result<(), AssError> {
        let text = "[V4+ Styles]\nFormat: Name, Fontname, Fontsize, Bold, Italic, Encoding\nStyle: Default,ACME, Inc.,20,-1,0,1\n";
        let doc = parse_ass(text, PathBuf::from("comma.ass"), SourceEncoding::UTF_8)?;
        let style = doc.styles.first().ok_or(AssError::CounterOverflow)?;
        assert_eq!(style.family, "ACME, Inc.");
        assert!(style.bold);
        assert!(!style.italic);
        assert_eq!(style.encoding, 1);
        Ok(())
    }
}
