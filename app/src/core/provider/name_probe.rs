//! DirectWrite name-table probing behind a portable seam.
//!
//! `gdi-font` only exists on Windows, so the cross-platform provider asks this
//! module for a name match instead of naming `gdi_font` itself. Off Windows the
//! probe always misses and the provider falls back to its own index.

use std::{cell::RefCell, collections::HashMap, path::PathBuf};

use crate::core::face::{FontFace, FontSource};

/// One face matched by the platform's own name table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameMatch {
    /// Family name.
    pub family: String,
    /// Full name.
    pub full_name: String,
    /// PostScript name.
    pub postscript_name: String,
    /// File path.
    pub path: PathBuf,
    /// Face index inside the file.
    pub face_index: u32,
    /// Weight class.
    pub weight: u16,
    /// Whether the face is italic or oblique.
    pub italic: bool,
    /// Whether the request matched a family name rather than a full or
    /// PostScript name.
    pub family_matched: bool,
}

/// Name-table lookups, cached per requested name list.
///
/// A family hit is one index lookup; only a miss walks face metadata, and it
/// walks once. The fallback planner re-asks for the same names per missing
/// character, so every answer is kept.
#[derive(Debug, Default)]
pub struct NameProbe {
    cache: RefCell<HashMap<String, Option<NameMatch>>>,
}

impl NameProbe {
    /// The first face whose family, full or PostScript name matches one of
    /// `names`, or `None` when the platform cannot answer.
    #[must_use]
    pub fn find(&self, names: &[&str]) -> Option<NameMatch> {
        let key = names.join("\u{1f}");
        if let Some(cached) = self.cache.borrow().get(&key) {
            return cached.clone();
        }
        let found = probe(names);
        let _ = self.cache.borrow_mut().insert(key, found.clone());
        found
    }
}

/// The face record for a name match.
#[must_use]
pub fn face_from_match(matched: &NameMatch) -> FontFace {
    let subfamily = if matched.italic && matched.weight >= 600 {
        "Bold Italic"
    } else if matched.weight >= 600 {
        "Bold"
    } else if matched.italic {
        "Italic"
    } else {
        "Regular"
    };
    FontFace {
        family: matched.family.clone(),
        subfamily: subfamily.to_owned(),
        full_name: matched.full_name.clone(),
        postscript_name: matched.postscript_name.clone(),
        path: Some(matched.path.clone()),
        face_index: matched.face_index,
        weight: matched.weight,
        italic: matched.italic,
        source: FontSource::System,
    }
}

#[cfg(target_os = "windows")]
fn probe(names: &[&str]) -> Option<NameMatch> {
    let matched = gdi_font::probe::find_face(names)?;
    Some(NameMatch {
        family: matched.family,
        full_name: matched.full_name,
        postscript_name: matched.postscript_name,
        path: matched.path,
        face_index: matched.face_index,
        weight: matched.weight,
        italic: matched.italic,
        family_matched: matched.matched_by == gdi_font::probe::MatchKind::Family,
    })
}

#[cfg(not(target_os = "windows"))]
fn probe(_names: &[&str]) -> Option<NameMatch> {
    None
}

/// The family the platform itself would use for one code point.
#[must_use]
pub fn fallback_family(character: char) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        gdi_font::probe::fallback_family(character)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = character;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{NameMatch, face_from_match};

    fn sample(weight: u16, italic: bool) -> NameMatch {
        NameMatch {
            family: "Arial".to_owned(),
            full_name: "Arial Bold".to_owned(),
            postscript_name: "Arial-BoldMT".to_owned(),
            path: std::path::PathBuf::from("C:/fonts/arial.ttf"),
            face_index: 0,
            weight,
            italic,
            family_matched: true,
        }
    }

    #[test]
    fn subfamily_follows_weight_and_slant() {
        assert_eq!(face_from_match(&sample(400, false)).subfamily, "Regular");
        assert_eq!(face_from_match(&sample(700, false)).subfamily, "Bold");
        assert_eq!(face_from_match(&sample(400, true)).subfamily, "Italic");
        assert_eq!(face_from_match(&sample(700, true)).subfamily, "Bold Italic");
    }
}
