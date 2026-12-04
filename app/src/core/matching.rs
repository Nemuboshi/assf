//! libass-compatible font selection scoring.
//!
//! This module is pure and dependency-free so the selection rules can be unit
//! tested against the numeric behaviour of `ass_fontselect.c`
//! (`font_attributes_similarity`, `matches_family_name`,
//! `matches_full_or_postscript_name`). Providers feed it their indexed faces.

use std::cmp::Ordering;

/// The style attributes a face exposes for scoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceAttributes {
    /// OS/2 weight class (100–900).
    pub weight: u16,
    /// Whether the face is italic or oblique.
    pub italic: bool,
    /// Whether the face is flagged bold (used for the faux-bold offset).
    pub bold: bool,
}

/// The style a subtitle row asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyleAttributes {
    /// Whether the row asks for bold text.
    pub bold: bool,
    /// Whether the row asks for italic text.
    pub italic: bool,
}

impl StyleAttributes {
    /// The libass request weight: bold maps to 700, normal to 400
    /// (`ass_parse.c:99-105`).
    #[must_use]
    pub const fn weight(self) -> u32 {
        if self.bold { 700 } else { 400 }
    }
}

/// The requested weight for a bold flag (`ass_parse.c:99-105`).
#[must_use]
pub const fn requested_weight(bold: bool) -> u16 {
    if bold { 700 } else { 400 }
}

/// libass `font_attributes_similarity` (`ass_fontselect.c:651-673`).
///
/// Lower is better. Italic mismatch is asymmetric (requested italic but face is
/// not costs 1; face is italic but request is not costs 4). Weight difference
/// is `73 * |Δ| / 256`, and a face that would need faux bold (request weight
/// more than 150 above a face that is not flagged bold) has its effective
/// weight raised by 120 first.
#[must_use]
pub fn attribute_similarity(face: FaceAttributes, style: StyleAttributes) -> u32 {
    let mut score = 0_u32;
    if style.italic && !face.italic {
        score = score.saturating_add(1);
    } else if !style.italic && face.italic {
        score = score.saturating_add(4);
    }

    let mut effective_weight = u32::from(face.weight);
    let request_weight = style.weight();
    if request_weight > effective_weight.saturating_add(150) && !face.bold {
        effective_weight = effective_weight.saturating_add(120);
    }
    let weight_delta = effective_weight.abs_diff(request_weight);
    // `73 * |Δ| / 256`; `checked_div` keeps the crate's integer-division lint.
    let weight_penalty = 73_u32
        .saturating_mul(weight_delta)
        .checked_div(256)
        .unwrap_or(0);
    score.saturating_add(weight_penalty)
}

/// The requested name without ASS's vertical-writing `@` prefix.
fn without_vertical(name: &str) -> &str {
    name.strip_prefix('@').unwrap_or(name)
}

/// libass `matches_family_name` (`ass_fontselect.c:599-611`).
#[must_use]
pub fn matches_family(families: &[String], family: &str) -> bool {
    let family = without_vertical(family);
    families
        .iter()
        .any(|candidate| without_vertical(candidate).eq_ignore_ascii_case(family))
}

/// libass `matches_full_or_postscript_name` (`ass_fontselect.c:617-641`).
///
/// A PostScript name only counts for PostScript-outline fonts; otherwise the
/// full name is what a request matches.
#[must_use]
pub fn matches_full_or_postscript(
    full_names: &[String],
    postscript_name: Option<&str>,
    is_postscript_outline: bool,
    name: &str,
) -> bool {
    let name = without_vertical(name);
    let matches_full = full_names
        .iter()
        .any(|candidate| without_vertical(candidate).eq_ignore_ascii_case(name));
    let matches_postscript = postscript_name
        .is_some_and(|candidate| without_vertical(candidate).eq_ignore_ascii_case(name));
    if matches_full == matches_postscript {
        matches_full
    } else if is_postscript_outline {
        matches_postscript
    } else {
        matches_full
    }
}

/// The stronger of the two scores a selector should keep: attribute score
/// first, then coverage gap as a tie-breaker.
#[must_use]
pub fn is_better(candidate: (u32, usize), current: (u32, usize)) -> bool {
    match candidate.0.cmp(&current.0) {
        Ordering::Less => true,
        Ordering::Greater => false,
        Ordering::Equal => candidate.1 < current.1,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FaceAttributes, StyleAttributes, attribute_similarity, is_better, matches_family,
        matches_full_or_postscript, requested_weight,
    };

    const fn face(weight: u16, italic: bool, bold: bool) -> FaceAttributes {
        FaceAttributes {
            weight,
            italic,
            bold,
        }
    }

    const fn style(bold: bool, italic: bool) -> StyleAttributes {
        StyleAttributes { bold, italic }
    }

    #[test]
    fn requested_weight_matches_libass() {
        assert_eq!(requested_weight(true), 700);
        assert_eq!(requested_weight(false), 400);
    }

    #[test]
    fn italic_mismatch_is_asymmetric() {
        // Requested italic, face not italic: +1.
        assert_eq!(
            attribute_similarity(face(400, false, false), style(false, true)),
            1
        );
        // Requested upright, face italic: +4.
        assert_eq!(
            attribute_similarity(face(400, true, false), style(false, false)),
            4
        );
        // Exact italic match: 0.
        assert_eq!(
            attribute_similarity(face(400, true, false), style(false, true)),
            0
        );
    }

    #[test]
    fn weight_penalty_follows_73_over_256() {
        // 400 vs normal: 0.
        assert_eq!(
            attribute_similarity(face(400, false, false), style(false, false)),
            0
        );
        // 700 vs normal: |700-400|=300 → 73*300/256 = 21900/256 = 85.
        assert_eq!(
            attribute_similarity(face(700, false, true), style(false, false)),
            85
        );
        // Bold request (700) against weight 400 not flagged bold: 400+120=520,
        // |520-700|=180 → 73*180/256 = 13140/256 = 51.
        assert_eq!(
            attribute_similarity(face(400, false, false), style(true, false)),
            51
        );
        // Bold request against a real 700 bold face: 0.
        assert_eq!(
            attribute_similarity(face(700, false, true), style(true, false)),
            0
        );
    }

    #[test]
    fn family_match_is_case_insensitive() {
        let families = vec!["Microsoft YaHei".to_owned(), "微软雅黑".to_owned()];
        assert!(matches_family(&families, "microsoft yahei"));
        assert!(matches_family(&families, "微软雅黑"));
        assert!(!matches_family(&families, "SimSun"));
    }

    #[test]
    fn vertical_writing_prefix_is_not_part_of_the_name() {
        let families = vec!["SimHei".to_owned()];
        assert!(matches_family(&families, "@SimHei"));
        assert!(matches_family(&["@SimHei".to_owned()], "SimHei"));
        assert!(matches_full_or_postscript(
            &["SimHei".to_owned()],
            None,
            false,
            "@SimHei"
        ));
    }

    #[test]
    fn full_name_counts_for_truetype_and_postscript_only_for_cff() {
        let full = vec!["Arial Bold".to_owned()];
        // TrueType: full name matches, PostScript-only request does not.
        assert!(matches_full_or_postscript(
            &full,
            Some("Arial-BoldMT"),
            false,
            "Arial Bold"
        ));
        assert!(!matches_full_or_postscript(
            &full,
            Some("Arial-BoldMT"),
            false,
            "Arial-BoldMT"
        ));
        // CFF/PostScript outline: the PostScript name matches.
        assert!(matches_full_or_postscript(
            &full,
            Some("Arial-BoldMT"),
            true,
            "Arial-BoldMT"
        ));
        assert!(!matches_full_or_postscript(
            &full,
            Some("Arial-BoldMT"),
            true,
            "Nope"
        ));
    }

    #[test]
    fn attribute_score_beats_coverage_tiebreak() {
        assert!(is_better((0, 5), (51, 0)));
        assert!(is_better((51, 1), (51, 2)));
        assert!(!is_better((51, 2), (51, 1)));
    }
}
