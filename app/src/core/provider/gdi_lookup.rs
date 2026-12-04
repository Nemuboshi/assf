//! The classic `VSFilter`/GDI selection path.
//!
//! This is the Windows-only backend: GDI picks a face by `CreateFontIndirectW`
//! and reports the name it actually selected, which the provider then resolves
//! back to a file through its own index. Keeping it here means the portable
//! provider never names `gdi-font`.

use crate::core::face::{Coverage, FontFace, FontSource};
use crate::core::fallback::GlyphPlan;
use crate::core::font::{LookupResult, LookupStatus};
use crate::core::matching;
use crate::core::model::{EmbeddedFont, StyleFontRequest};
use crate::core::provider::platform::PlatformProvider;

/// Classic `VSFilter`'s `Encoding` → `Windows` charset byte mapping.
///
/// `ASS` stores the `Windows` charset byte directly for the legacy range; the
/// values listed in `docs/p1-p2-audit.md` §10.3 are the ones `VSFilter`'s
/// `CreateFontIndirect` sees. Negative or unknown values fall back to
/// `DEFAULT_CHARSET` (1), matching `VSFilter`'s automatic mode.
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
    request: &StyleFontRequest,
    embedded: &[EmbeddedFont],
) -> LookupResult {
    if let Some(result) = provider.embedded_lookup(request, embedded) {
        return result;
    }
    let charset = encoding_to_charset(request.encoding);
    let selection = gdi_font::probe::select_face(
        &request.family,
        charset,
        matching::requested_weight(request.bold),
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
            weight: matching::requested_weight(request.bold),
            italic: request.italic,
            source: FontSource::Gdi,
        });
    face.source = FontSource::Gdi;
    let coverage = provider
        .coverage_for_face(&face, &request.chars)
        .or_else(|| {
            let chars = request.chars.iter().copied().collect::<Vec<_>>();
            let covered = gdi_font::probe::covered_chars(
                &selection.actual,
                charset,
                matching::requested_weight(request.bold),
                request.italic,
                &chars,
            )
            .ok()?;
            let missing = covered
                .into_iter()
                .filter_map(|(character, present)| (!present).then_some(character))
                .collect::<Vec<_>>();
            Some(Coverage {
                requested: request.chars.len(),
                missing,
            })
        })
        .unwrap_or_else(|| Coverage {
            requested: request.chars.len(),
            missing: request.chars.iter().copied().collect(),
        });
    let same_name = selection.actual.eq_ignore_ascii_case(&request.family);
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
