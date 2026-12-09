//! Compact code-point coverage for a parsed font face.
//! `.notdef` (glyph 0) mappings are not covered.

use std::cmp::Ordering;

use ttf_parser::{
    PlatformId,
    cmap::{Format, Subtable},
};

const BMP_WORDS: usize = 1_024;
const WORD_BITS: usize = 64;
const BMP_LIMIT: u32 = 0x1_0000;

/// A face's covered code points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharSet {
    bmp: Box<[u64]>,
    supplementary: Box<[(u32, u32)]>,
}

impl CharSet {
    /// An empty set.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            bmp: vec![0_u64; BMP_WORDS].into_boxed_slice(),
            supplementary: Box::new([]),
        }
    }

    /// Builds the set from one Unicode cmap subtable. Unlike libass, no Microsoft
    /// non-Unicode fallback, and never the union of subtables.
    #[must_use]
    pub fn from_face(face: &ttf_parser::Face<'_>) -> Self {
        let mut set = Self::empty();
        let Some(subtable) = choose_charmap(face) else {
            return set;
        };
        let mut supplementary_codes = Vec::new();
        subtable.codepoints(|code| {
            if subtable.glyph_index(code).is_some() {
                if code < BMP_LIMIT {
                    set.insert_bmp(code);
                } else {
                    supplementary_codes.push(code);
                }
            }
        });
        supplementary_codes.sort_unstable();
        supplementary_codes.dedup();
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        for code in supplementary_codes {
            if let Some(last) = ranges.last_mut() {
                if code <= last.1 {
                    continue;
                }
                if code == last.1.saturating_add(1) {
                    last.1 = code;
                    continue;
                }
            }
            ranges.push((code, code));
        }
        set.supplementary = ranges.into_boxed_slice();
        set
    }

    /// Whether the face has a glyph for `character`.
    #[must_use]
    pub fn contains(&self, character: char) -> bool {
        let code = u32::from(character);
        if code < BMP_LIMIT {
            let Some(index) = usize::try_from(code).ok() else {
                return false;
            };
            let word = index.checked_div(WORD_BITS).unwrap_or(0);
            let bit = index.checked_rem(WORD_BITS).unwrap_or(0);
            let mask = 1_u64
                .checked_shl(u32::try_from(bit).unwrap_or(0))
                .unwrap_or(0);
            return self.bmp.get(word).is_some_and(|value| value & mask != 0);
        }
        self.supplementary
            .binary_search_by(|range| {
                let (start, end) = *range;
                if end < code {
                    Ordering::Less
                } else if start > code {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                }
            })
            .is_ok()
    }

    fn insert_bmp(&mut self, code: u32) {
        let Some(index) = usize::try_from(code).ok() else {
            return;
        };
        let word = index.checked_div(WORD_BITS).unwrap_or(0);
        let bit = index.checked_rem(WORD_BITS).unwrap_or(0);
        let mask = 1_u64
            .checked_shl(u32::try_from(bit).unwrap_or(0))
            .unwrap_or(0);
        if let Some(slot) = self.bmp.get_mut(word) {
            *slot |= mask;
        }
    }
}

impl Default for CharSet {
    fn default() -> Self {
        Self::empty()
    }
}

fn choose_charmap<'a>(face: &ttf_parser::Face<'a>) -> Option<Subtable<'a>> {
    let cmap = face.tables().cmap?;
    let mut bmp = None;
    let mut first_windows = None;
    for subtable in cmap.subtables {
        if !subtable.is_unicode() {
            continue;
        }
        if subtable.platform_id == PlatformId::Windows {
            match subtable.encoding_id {
                10 if matches!(
                    subtable.format,
                    Format::SegmentedCoverage(_) | Format::ManyToOneRangeMappings(_)
                ) =>
                {
                    return Some(subtable);
                }
                1 if bmp.is_none() => bmp = Some(subtable),
                _ if first_windows.is_none() => first_windows = Some(subtable),
                _ => {}
            }
        }
    }
    bmp.or(first_windows)
        .or_else(|| cmap.subtables.into_iter().find(Subtable::is_unicode))
}

#[cfg(test)]
mod tests {
    use super::{BMP_WORDS, CharSet};
    use ttf_parser::Face;

    const FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/embedded_font.ttf");

    #[test]
    fn bitmap_has_one_bit_per_bmp_code_point() {
        assert_eq!(BMP_WORDS, 1_024);
    }

    #[test]
    fn char_set_matches_selected_charmap_for_every_code_point()
    -> Result<(), Box<dyn std::error::Error>> {
        let face = Face::parse(FIXTURE, 0)?;
        let set = CharSet::from_face(&face);
        let selected = super::choose_charmap(&face).ok_or("fixture font has no Unicode cmap")?;
        let mut codes = Vec::new();
        selected.codepoints(|code| codes.push(code));
        assert!(!codes.is_empty(), "fixture font has no Unicode cmap");
        for code in codes {
            if let Some(character) = char::from_u32(code) {
                let expected = selected.glyph_index(code).is_some();
                assert_eq!(
                    set.contains(character),
                    expected,
                    "U+{code:04X} disagrees with the selected charmap"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn empty_set_contains_nothing() {
        let set = CharSet::empty();
        assert!(!set.contains('A'));
        assert!(!set.contains('😀'));
    }
}
