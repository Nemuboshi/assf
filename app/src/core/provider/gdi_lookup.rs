//! The classic `VSFilter`/GDI selection path. The portable provider never
//! names `gdi-font`.

use std::{cell::RefCell, collections::HashMap};

use crate::core::face::{Coverage, FontFace, FontSource};
use crate::core::fallback::GlyphPlan;
use crate::core::font::{LookupResult, LookupStatus};
use crate::core::matching;
use crate::core::model::{EmbeddedFont, StyleFontRequest};
use crate::core::provider::platform::PlatformProvider;

type SelectionKey = (String, u8, u16, bool);

/// Memoized GDI selection and coverage for the process lifetime; rebuilding
/// the font index replaces it.
#[derive(Debug, Default)]
pub struct GdiCache {
    selections: RefCell<HashMap<SelectionKey, Result<gdi_font::probe::FaceSelection, String>>>,
    coverages: RefCell<HashMap<SelectionKey, HashMap<char, bool>>>,
}

impl GdiCache {
    fn select(
        &self,
        family: &str,
        charset: u8,
        weight: u16,
        italic: bool,
    ) -> Result<gdi_font::probe::FaceSelection, String> {
        let key = (family.to_owned(), charset, weight, italic);
        if let Some(cached) = self.selections.borrow().get(&key) {
            return cached.clone();
        }
        let selection = gdi_font::probe::select_face(family, charset, weight, italic)
            .map_err(|error| error.to_string());
        let _ = self.selections.borrow_mut().insert(key, selection.clone());
        selection
    }

    /// Which of `chars` the selected face contains, using GDI only for the
    /// characters not answered before.
    fn covered(
        &self,
        selection: &gdi_font::probe::FaceSelection,
        weight: u16,
        italic: bool,
        chars: &[char],
    ) -> Result<Vec<bool>, String> {
        let key = (selection.actual.clone(), selection.charset, weight, italic);
        let mut present = Vec::with_capacity(chars.len());
        let mut unknown = Vec::new();
        {
            let cached = self.coverages.borrow();
            let answers = cached.get(&key);
            for character in chars {
                let value = answers.and_then(|answers| answers.get(character)).copied();
                present.push(value.unwrap_or(false));
                if value.is_none() {
                    unknown.push(*character);
                }
            }
        }
        if !unknown.is_empty() {
            let covered = gdi_font::probe::covered_chars(
                &selection.actual,
                selection.charset,
                weight,
                italic,
                &unknown,
            )
            .map_err(|error| error.to_string())?;
            let mut cached = self.coverages.borrow_mut();
            let answers = cached.entry(key).or_default();
            for (character, value) in covered {
                let _ = answers.insert(character, value);
            }
            for (index, character) in unknown.iter().enumerate() {
                if let Some(value) = present.get_mut(index) {
                    *value = answers.get(character).copied().unwrap_or(false);
                }
            }
        }
        Ok(present)
    }
}

/// Classic `VSFilter`'s `Encoding` → `Windows` charset byte mapping. `ASS` stores the charset byte directly.
#[must_use]
pub fn encoding_to_charset(encoding: i32) -> u8 {
    match encoding {
        0..=2 | 128..=130 | 134 | 136 | 161..=163 | 177 | 178 | 186 | 204 | 222 | 238 | 255 => {
            u8::try_from(encoding).unwrap_or(1)
        }
        _ => 1,
    }
}

/// Resolves one style the way `VSFilter` does.
#[must_use]
pub fn lookup_gdi(
    provider: &PlatformProvider,
    cache: &GdiCache,
    request: &StyleFontRequest,
    embedded: &[EmbeddedFont],
) -> LookupResult {
    if let Some(result) = provider.embedded_lookup(request, embedded) {
        return result;
    }
    let charset = encoding_to_charset(request.encoding);
    let weight = matching::requested_weight(request.bold);
    let selection = cache.select(
        matching::without_vertical(&request.family),
        charset,
        weight,
        request.italic,
    );
    let Ok(selection) = selection else {
        return LookupResult {
            style: request.clone(),
            status: LookupStatus::Missing,
            face: FontFace::missing(request),
            fallback: None,
            glyph_plan: GlyphPlan::default(),
            reason: "GDI 无法选择字体".to_owned(),
            coverage: Coverage {
                requested: request.chars.len(),
                missing: request.chars.iter().copied().collect(),
            },
        };
    };
    let mut face = provider
        .find_face_by_name(&selection.actual)
        .unwrap_or_else(|| FontFace {
            family: selection.actual.clone(),
            subfamily: "GDI".to_owned(),
            full_name: selection.actual.clone(),
            postscript_name: String::new(),
            path: None,
            face_index: 0,
            weight,
            italic: request.italic,
            source: FontSource::Gdi,
        });
    face.source = FontSource::Gdi;
    let coverage = provider
        .coverage_for_face(&face, &request.chars)
        .unwrap_or_else(|| {
            let chars = request.chars.iter().copied().collect::<Vec<_>>();
            match cache.covered(&selection, weight, request.italic, &chars) {
                Ok(present) => Coverage {
                    requested: request.chars.len(),
                    missing: chars
                        .iter()
                        .zip(present)
                        .filter_map(|(character, covered)| (!covered).then_some(*character))
                        .collect(),
                },
                Err(_) => Coverage {
                    requested: request.chars.len(),
                    missing: chars,
                },
            }
        });
    let same_name = matching::without_vertical(&selection.actual)
        .eq_ignore_ascii_case(matching::without_vertical(&request.family));
    let (status, reason) = if !same_name {
        (
            LookupStatus::Alias,
            format!("GDI 实际选择 {}（文件名反查）", selection.actual),
        )
    } else if coverage.is_complete() {
        (
            LookupStatus::Installed,
            "GDI 实际选择同名 face（文件名反查）".to_owned(),
        )
    } else {
        (
            LookupStatus::Glyph,
            format!(
                "缺 {} 个字；GDI FontLink 结果随系统配置变化",
                coverage.missing_count()
            ),
        )
    };
    LookupResult {
        style: request.clone(),
        status,
        face,
        fallback: None,
        glyph_plan: GlyphPlan {
            fallbacks: Vec::new(),
            unresolved: coverage.missing.clone(),
        },
        reason,
        coverage,
    }
}

#[cfg(test)]
mod tests {
    use super::encoding_to_charset;

    #[test]
    fn charset_mapping_matches_vsfilter_table() {
        assert_eq!(encoding_to_charset(0), 0);
        assert_eq!(encoding_to_charset(1), 1);
        assert_eq!(encoding_to_charset(2), 2);
        assert_eq!(encoding_to_charset(128), 128);
        assert_eq!(encoding_to_charset(134), 134);
        assert_eq!(encoding_to_charset(136), 136);
        assert_eq!(encoding_to_charset(238), 238);
        assert_eq!(encoding_to_charset(255), 255);
        assert_eq!(encoding_to_charset(-1), 1);
        assert_eq!(encoding_to_charset(9999), 1);
    }
}
