//! libass-style per-glyph fallback planning.
//!
//! libass keeps at most `ASS_FONT_MAX_FACES` (10) faces per style: the initial
//! face selected for the style, then one additional face per missing code
//! point, in the order the glyphs are shaped. This module owns that policy and
//! leaves coverage and family lookup to a provider through `GlyphResolver`,
//! so provider-specific details stay out of the planner.

use std::collections::BTreeSet;

use crate::core::face::FontFace;
use crate::core::model::StyleFontRequest;

/// libass's `ASS_FONT_MAX_FACES` (`ass_font.h`).
pub const MAX_FACES: usize = 10;

/// One additional face and the code points it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphFallback {
    /// The appended face.
    pub face: FontFace,
    /// Code points that needed this face, in first-seen order.
    pub chars: Vec<char>,
}

/// The outcome of planning a style's missing code points.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GlyphPlan {
    /// Faces appended after the initial face, at most [`MAX_FACES`] − 1.
    pub fallbacks: Vec<GlyphFallback>,
    /// Code points no appended face covered before the limit was reached.
    pub unresolved: Vec<char>,
}

impl GlyphPlan {
    /// Total faces used by the style, including the initial face.
    #[must_use]
    pub fn face_count(&self, initial: bool) -> usize {
        self.fallbacks.len().saturating_add(usize::from(initial))
    }
}

/// Provider behavior the planner needs.
pub trait GlyphResolver {
    /// Whether `face` contains `character`.
    fn covers(&self, face: &FontFace, character: char) -> bool;
    /// A face in `family` that covers `character`, preferring the request's
    /// style.
    fn family_face_covering(
        &self,
        family: &str,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace>;
    /// The provider's default family face (libass's `family_default`, Arial on
    /// Windows) that covers `character`.
    fn default_face_covering(
        &self,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace>;
    /// The provider's `get_fallback` family for `character` (DirectWrite's
    /// system fallback, fontconfig's substitution, or none).
    fn native_fallback_family(&self, character: char) -> Option<String>;
}

/// Plans the faces libass would append for `missing`.
///
/// `missing` are the code points the initial face lacks; `request` supplies
/// the family and the first-seen character order. The initial face is not
/// repeated in the plan.
#[must_use]
pub fn plan(
    initial: &FontFace,
    request: &StyleFontRequest,
    missing: &[char],
    resolver: &dyn GlyphResolver,
) -> GlyphPlan {
    let missing_set: BTreeSet<char> = missing.iter().copied().collect();
    let ordered = requested_order(request, &missing_set);
    let mut faces: Vec<FontFace> = vec![initial.clone()];
    let mut plan = GlyphPlan::default();
    for character in ordered {
        if let Some(index) = faces
            .iter()
            .position(|face| resolver.covers(face, character))
        {
            if index > 0
                && let Some(fallback) = plan.fallbacks.get_mut(index.saturating_sub(1))
                && !fallback.chars.contains(&character)
            {
                fallback.chars.push(character);
            }
            continue;
        }
        let candidate = candidate_face(&request.family, request, character, resolver);
        let Some(candidate) = candidate else {
            plan.unresolved.push(character);
            continue;
        };
        if faces.len() >= MAX_FACES {
            plan.unresolved.push(character);
            continue;
        }
        if faces.iter().any(|face| same_face(face, &candidate)) {
            if let Some(index) = faces.iter().position(|face| same_face(face, &candidate)) {
                if index == 0 {
                    plan.unresolved.push(character);
                } else if let Some(fallback) = plan.fallbacks.get_mut(index.saturating_sub(1))
                    && !fallback.chars.contains(&character)
                {
                    fallback.chars.push(character);
                }
            }
            continue;
        }
        faces.push(candidate.clone());
        plan.fallbacks.push(GlyphFallback {
            face: candidate,
            chars: vec![character],
        });
    }
    plan
}

fn candidate_face(
    family: &str,
    request: &StyleFontRequest,
    character: char,
    resolver: &dyn GlyphResolver,
) -> Option<FontFace> {
    resolver
        .family_face_covering(family, request, character)
        .or_else(|| resolver.default_face_covering(request, character))
        .or_else(|| {
            resolver
                .native_fallback_family(character)
                .and_then(|fallback| resolver.family_face_covering(&fallback, request, character))
        })
}

fn requested_order(request: &StyleFontRequest, missing: &BTreeSet<char>) -> Vec<char> {
    let mut ordered = Vec::with_capacity(missing.len());
    for character in &request.char_order {
        if missing.contains(character) && !ordered.contains(character) {
            ordered.push(*character);
        }
    }
    for character in missing {
        if !ordered.contains(character) {
            ordered.push(*character);
        }
    }
    ordered
}

/// Whether two faces identify the same file face.
#[must_use]
pub fn same_face(left: &FontFace, right: &FontFace) -> bool {
    match (&left.path, &right.path) {
        (Some(left_path), Some(right_path)) => {
            left_path == right_path && left.face_index == right.face_index
        }
        _ => {
            !left.postscript_name.is_empty()
                && left
                    .postscript_name
                    .eq_ignore_ascii_case(&right.postscript_name)
                && left.face_index == right.face_index
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{GlyphPlan, GlyphResolver, MAX_FACES, plan};
    use crate::core::face::{FontFace, FontSource};
    use crate::core::model::StyleFontRequest;

    struct FakeResolver {
        family: Vec<char>,
        default: Vec<char>,
        native: Vec<(char, &'static str)>,
    }

    impl GlyphResolver for FakeResolver {
        fn covers(&self, face: &FontFace, character: char) -> bool {
            match face.family.as_str() {
                "Family" => self.family.contains(&character),
                "Default" => self.default.contains(&character),
                other => self
                    .native
                    .iter()
                    .any(|(code, family)| *code == character && *family == other),
            }
        }

        fn family_face_covering(
            &self,
            family: &str,
            _request: &StyleFontRequest,
            character: char,
        ) -> Option<FontFace> {
            let covers = match family {
                "Family" => self.family.contains(&character),
                "Default" => self.default.contains(&character),
                other => self
                    .native
                    .iter()
                    .any(|(code, name)| *code == character && *name == other),
            };
            covers.then(|| face(family, character))
        }

        fn default_face_covering(
            &self,
            _request: &StyleFontRequest,
            character: char,
        ) -> Option<FontFace> {
            self.default
                .contains(&character)
                .then(|| face("Default", character))
        }

        fn native_fallback_family(&self, character: char) -> Option<String> {
            self.native
                .iter()
                .find(|(code, _)| *code == character)
                .map(|(_, family)| (*family).to_owned())
        }
    }

    fn face(family: &str, character: char) -> FontFace {
        FontFace {
            family: family.to_owned(),
            subfamily: "Regular".to_owned(),
            full_name: family.to_owned(),
            postscript_name: format!("{family}-{character}"),
            path: Some(std::path::PathBuf::from(format!("/fonts/{family}.ttf"))),
            face_index: 0,
            weight: 400,
            italic: false,
            source: FontSource::System,
        }
    }

    fn request(order: &str) -> StyleFontRequest {
        let mut style =
            StyleFontRequest::new("Default".to_owned(), "Family".to_owned(), false, false, 1);
        style.char_order = order.chars().collect();
        style.chars = order.chars().collect::<BTreeSet<_>>();
        style
    }

    #[test]
    fn appends_faces_in_first_seen_order_and_dedups_chars() {
        let request = request("A中B😀C");
        let initial = face("Family", 'A');
        let resolver = FakeResolver {
            family: vec![],
            default: vec![],
            native: vec![('中', "CJK"), ('B', "FamilyB"), ('😀', "Emoji")],
        };
        let plan = plan(&initial, &request, &['中', 'B', '😀'], &resolver);
        assert_eq!(plan.fallbacks.len(), 3);
        assert_eq!(
            plan.fallbacks
                .iter()
                .map(|fallback| fallback.face.family.as_str())
                .collect::<Vec<_>>(),
            ["CJK", "FamilyB", "Emoji"]
        );
        assert_eq!(
            plan.fallbacks
                .first()
                .map(|fallback| fallback.chars.clone()),
            Some(vec!['中'])
        );
        assert_eq!(plan.unresolved, Vec::<char>::new());
    }

    #[test]
    fn stops_at_ten_faces_and_reports_unresolved() {
        let order = "ABCDEFGHIJKLMNOP";
        let request = request(order);
        let initial = face("Family", 'A');
        let resolver = FakeResolver {
            family: vec![],
            default: vec![],
            native: order
                .chars()
                .enumerate()
                .map(|(index, character)| {
                    (
                        character,
                        [
                            "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11",
                            "F12",
                        ]
                        .get(index)
                        .copied()
                        .unwrap_or("F12"),
                    )
                })
                .collect(),
        };
        let missing: Vec<char> = order.chars().skip(1).collect();
        let plan = plan(&initial, &request, &missing, &resolver);
        assert_eq!(plan.fallbacks.len(), MAX_FACES.saturating_sub(1));
        assert_ne!(plan.unresolved, Vec::<char>::new());
    }

    #[test]
    fn an_existing_fallback_reuses_its_face() {
        let request = request("A中一");
        let initial = face("Family", 'A');
        let resolver = FakeResolver {
            family: vec![],
            default: vec![],
            native: vec![('中', "CJK"), ('一', "CJK")],
        };
        let plan = plan(&initial, &request, &['中', '一'], &resolver);
        assert_eq!(plan.fallbacks.len(), 1);
        assert_eq!(
            plan.fallbacks
                .first()
                .map(|fallback| fallback.chars.clone()),
            Some(vec!['中', '一'])
        );
    }

    #[test]
    fn empty_plan_for_complete_coverage() {
        let request = request("AB");
        let initial = face("Family", 'A');
        let resolver = FakeResolver {
            family: vec![],
            default: vec![],
            native: vec![],
        };
        let plan: GlyphPlan = plan(&initial, &request, &[], &resolver);
        assert_eq!(plan.fallbacks, Vec::new());
        assert_eq!(plan.unresolved, Vec::<char>::new());
    }
}
