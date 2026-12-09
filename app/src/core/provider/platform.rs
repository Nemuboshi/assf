//! Native platform font providers; `font-kit` selects DirectWrite/CoreText/
//! fontconfig per OS, with `fontdb` as portable fallback.

use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    rc::Rc,
};

use font_kit::{
    family_name::FamilyName,
    font::Font as KitFont,
    handle::Handle as KitHandle,
    properties::{Properties as KitProperties, Style as KitStyle},
    source::SystemSource,
};

use crate::core::charset::CharSet;
use crate::core::face::{Coverage, FontFace, FontSource};
use crate::core::face_cache::{FaceCache, FaceMeta, ParsedMeta};
use crate::core::fallback::{self, GlyphPlan, GlyphResolver};
use crate::core::font::{FontProvider, LookupResult, LookupStatus, ProviderError, embedded_result};
use crate::core::matching;
use crate::core::model::{EmbeddedFont, StyleFontRequest};
use crate::core::provider::name_probe::{NameProbe, face_from_match};

pub use crate::core::provider::set::{Backend, EngineOutcome, ProviderSet};

/// The native source name for the current operating system.
#[must_use]
pub const fn platform_label() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "DirectWrite"
    }
    #[cfg(target_os = "macos")]
    {
        "CoreText"
    }
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    {
        "fontconfig"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    {
        "平台字体"
    }
}

/// One face of a queried family, with its metadata and character set ready.
struct FamilyFace {
    meta: Rc<FaceMeta>,
    charset: Option<Rc<CharSet>>,
}

struct FamilyEntry {
    faces: Vec<FamilyFace>,
}

type SelectionKey = (String, bool, bool);
type SelectionCache = RefCell<HashMap<SelectionKey, Option<FontFace>>>;
type CoverKey = (String, bool, bool, char);
type CoverCache = RefCell<HashMap<CoverKey, Option<FontFace>>>;
type DefaultCoverCache = RefCell<HashMap<(bool, bool, char), Option<FontFace>>>;

/// A cached platform handle: not asked yet, absent, or found.
#[derive(Debug)]
enum CachedHandle {
    Unknown,
    Missing,
    Found(KitHandle),
}

/// A platform-native provider through font-kit.
pub struct PlatformProvider {
    source: SystemSource,
    faces: usize,
    cache: FaceCache,
    names: NameProbe,
    family_cache: RefCell<HashMap<String, Rc<FamilyEntry>>>,
    selection_cache: SelectionCache,
    cover_cache: CoverCache,
    default_cover_cache: DefaultCoverCache,
    fallback_family_cache: RefCell<HashMap<char, Option<String>>>,
    sans_serif: RefCell<CachedHandle>,
}

impl std::fmt::Debug for PlatformProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PlatformProvider")
            .field("label", &platform_label())
            .field("families", &self.faces)
            .field("cache", &self.cache)
            .finish_non_exhaustive()
    }
}

impl PlatformProvider {
    /// Opens the native system font collection.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when the platform source cannot be read or is
    /// empty.
    pub fn load() -> Result<Self, ProviderError> {
        let source = SystemSource::new();
        // Do not enumerate every face: font-kit's DirectWrite source is slow on large sets.
        let families = source
            .all_families()
            .map_err(|error| ProviderError::Platform(error.to_string()))?
            .len();
        if families == 0 {
            return Err(ProviderError::Empty);
        }
        Ok(Self {
            source,
            faces: families,
            cache: FaceCache::new(),
            names: NameProbe::default(),
            family_cache: RefCell::new(HashMap::new()),
            selection_cache: RefCell::new(HashMap::new()),
            cover_cache: RefCell::new(HashMap::new()),
            default_cover_cache: RefCell::new(HashMap::new()),
            fallback_family_cache: RefCell::new(HashMap::new()),
            sans_serif: RefCell::new(CachedHandle::Unknown),
        })
    }

    /// Number of indexed families (not faces).
    #[must_use]
    pub const fn face_count(&self) -> usize {
        self.faces
    }

    /// Resolves a style through the native source.
    #[must_use]
    pub fn lookup_native(
        &self,
        request: &StyleFontRequest,
        embedded: &[EmbeddedFont],
    ) -> LookupResult {
        if let Some(result) = self.embedded_lookup(request, embedded) {
            return result;
        }
        let family = matching::without_vertical(substituted_family(&request.family));
        let key = (family.to_owned(), request.bold, request.italic);
        let cached = self.selection_cache.borrow().get(&key).cloned();
        let selected = cached.unwrap_or_else(|| {
            let face = self.select_initial_face(family, request);
            let _ = self.selection_cache.borrow_mut().insert(key, face.clone());
            face
        });
        let Some(face) = selected else {
            return self.fallback_result(request);
        };
        let coverage = self
            .coverage_for_face(&face, &request.chars)
            .unwrap_or_else(|| Coverage {
                requested: request.chars.len(),
                missing: request.chars.iter().copied().collect(),
            });
        if coverage.is_complete() {
            let alias = !face.family.eq_ignore_ascii_case(&request.family)
                && !substituted_family(&request.family).eq_ignore_ascii_case(&request.family);
            return LookupResult {
                style: request.clone(),
                status: if alias {
                    LookupStatus::Alias
                } else {
                    LookupStatus::Installed
                },
                reason: if alias {
                    format!("名称映射为 {}", face.family)
                } else {
                    "名称直接匹配".to_owned()
                },
                face,
                fallback: None,
                glyph_plan: GlyphPlan::default(),
                coverage,
            };
        }
        self.glyph_result(request, face, coverage)
    }

    /// The embedded-font result, with its own glyph plan, when the request
    /// names an embedded face. Both backends start here.
    pub(crate) fn embedded_lookup(
        &self,
        request: &StyleFontRequest,
        embedded: &[EmbeddedFont],
    ) -> Option<LookupResult> {
        let mut result = embedded_result(request, embedded)?;
        if !result.coverage.is_complete() {
            let plan = fallback::plan(&result.face, request, &result.coverage.missing, self);
            if !plan.fallbacks.is_empty() {
                result.reason = format!(
                    "字幕内嵌字体；主字面缺 {} 个字，已由 {} 个回退字面补足",
                    result.coverage.missing_count(),
                    plan.fallbacks.len()
                );
            }
            result.glyph_plan = plan;
        }
        Some(result)
    }

    fn glyph_result(
        &self,
        request: &StyleFontRequest,
        face: FontFace,
        coverage: Coverage,
    ) -> LookupResult {
        let plan = fallback::plan(&face, request, &coverage.missing, self);
        let missing = coverage.missing_count();
        let covered = plan
            .fallbacks
            .iter()
            .map(|fallback| fallback.chars.len())
            .fold(0_usize, usize::saturating_add);
        let unresolved = plan.unresolved.len();
        let reason = if plan.fallbacks.is_empty() {
            format!("缺 {missing} 个字，没有可用回退字体")
        } else if unresolved == 0 {
            format!(
                "缺 {missing} 个字，已由 {} 个回退字面补足",
                plan.fallbacks.len()
            )
        } else {
            format!("缺 {missing} 个字，已补 {covered} 个，仍有 {unresolved} 个无法补足")
        };
        let fallback = plan.fallbacks.first().map(|fallback| fallback.face.clone());
        LookupResult {
            style: request.clone(),
            status: LookupStatus::Glyph,
            face,
            fallback,
            glyph_plan: plan,
            reason,
            coverage,
        }
    }

    fn fallback_result(&self, request: &StyleFontRequest) -> LookupResult {
        let coverage = Coverage {
            requested: request.chars.len(),
            missing: request.chars.iter().copied().collect(),
        };
        let Some((face, _)) = self.default_face(request) else {
            return LookupResult {
                style: request.clone(),
                status: LookupStatus::Missing,
                face: FontFace::missing(request),
                fallback: None,
                glyph_plan: GlyphPlan::default(),
                reason: "未安装，且没有可用回退字体".to_owned(),
                coverage,
            };
        };
        let face_coverage = self
            .coverage_for_face(&face, &request.chars)
            .unwrap_or_else(|| Coverage {
                requested: request.chars.len(),
                missing: request.chars.iter().copied().collect(),
            });
        let mut result = self.glyph_or_fallback(request, face, face_coverage);
        result.status = LookupStatus::Fallback;
        result.reason = format!("未安装，替换为 {}", result.face.family);
        result
    }

    fn glyph_or_fallback(
        &self,
        request: &StyleFontRequest,
        face: FontFace,
        coverage: Coverage,
    ) -> LookupResult {
        if coverage.is_complete() {
            let family = face.family.clone();
            LookupResult {
                style: request.clone(),
                status: LookupStatus::Fallback,
                face,
                fallback: None,
                glyph_plan: GlyphPlan::default(),
                reason: format!("未安装，替换为 {family}"),
                coverage,
            }
        } else {
            self.glyph_result(request, face, coverage)
        }
    }

    fn family_entry(&self, family: &str) -> Rc<FamilyEntry> {
        if let Some(cached) = self.family_cache.borrow().get(family) {
            return Rc::clone(cached);
        }
        // Cache faces+metadata+charsets; families are immutable per process.
        let handles = self
            .source
            .select_family_by_name(family)
            .map_or_else(|_| Vec::new(), |family| family.fonts().to_vec());
        let mut faces = Vec::new();
        for handle in handles {
            let Some(meta) = self.face_meta(&handle) else {
                continue;
            };
            let charset = self.cache.charset(&handle);
            faces.push(FamilyFace { meta, charset });
        }
        let entry = Rc::new(FamilyEntry { faces });
        let _ = self
            .family_cache
            .borrow_mut()
            .insert(family.to_owned(), Rc::clone(&entry));
        entry
    }

    fn select_face_in(entry: &FamilyEntry, request: &StyleFontRequest) -> Option<FontFace> {
        let style = matching::StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        let mut best: Option<(&FamilyFace, u32)> = None;
        for face in &entry.faces {
            let score = matching::attribute_similarity(
                matching::FaceAttributes {
                    weight: face.meta.0.weight,
                    italic: face.meta.0.italic,
                    bold: face.meta.0.weight >= 600,
                },
                style,
            );
            if best.is_none_or(|(_, current)| score < current) {
                best = Some((face, score));
            }
        }
        best.map(|(face, _)| face_from_meta(&face.meta))
    }

    fn select_initial_face(&self, family: &str, request: &StyleFontRequest) -> Option<FontFace> {
        let entry = self.family_entry(family);
        if let Some(face) = Self::select_face_in(&entry, request) {
            return Some(face);
        }
        let matched = self.names.find(&[family])?;
        if matched.family_matched && !matched.family.eq_ignore_ascii_case(family) {
            let entry = self.family_entry(&matched.family);
            if let Some(face) = Self::select_face_in(&entry, request) {
                return Some(face);
            }
        }
        Some(face_from_match(&matched))
    }

    fn coverage_for_handle(&self, handle: &KitHandle, chars: &BTreeSet<char>) -> Option<Coverage> {
        if let Some(charset) = self.cache.charset(handle) {
            return Some(Coverage::from_charset(&charset, chars));
        }
        let font = font_from_handle(handle)?;
        Some(coverage_from_kit(&font, chars))
    }

    fn face_meta(&self, handle: &KitHandle) -> Option<Rc<FaceMeta>> {
        if let Some(meta) = self.cache.meta(handle) {
            return Some(meta);
        }
        let font = font_from_handle(handle)?;
        let face = face_from_kit(&font, handle);
        let meta = ParsedMeta {
            family: face.family.clone(),
            full_name: face.full_name,
            postscript_name: face.postscript_name,
            weight: face.weight,
            italic: face.italic,
        };
        Some(Rc::new((meta, face.path, face.face_index)))
    }

    fn family_face_covering_uncached(
        &self,
        family: &str,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        let family = matching::without_vertical(family);
        let style = matching::StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        let mut entry = self.family_entry(family);
        if entry.faces.is_empty()
            && let Some(matched) = self.names.find(&[family])
        {
            let face = face_from_match(&matched);
            if self.covers(&face, character) {
                return Some(face);
            }
            if matched.family_matched {
                entry = self.family_entry(&matched.family);
            }
        }
        let mut best: Option<(&FamilyFace, u32)> = None;
        for face in &entry.faces {
            if !face
                .charset
                .as_ref()
                .is_some_and(|charset| charset.contains(character))
            {
                continue;
            }
            let score = matching::attribute_similarity(
                matching::FaceAttributes {
                    weight: face.meta.0.weight,
                    italic: face.meta.0.italic,
                    bold: face.meta.0.weight >= 600,
                },
                style,
            );
            if best.is_none_or(|(_, current)| score < current) {
                best = Some((face, score));
            }
        }
        best.map(|(face, _)| face_from_meta(&face.meta))
    }

    fn sans_serif_handle(&self) -> Option<KitHandle> {
        match &*self.sans_serif.borrow() {
            CachedHandle::Unknown => {}
            CachedHandle::Missing => return None,
            CachedHandle::Found(handle) => return Some(handle.clone()),
        }
        let handle = self
            .source
            .select_best_match(&[FamilyName::SansSerif], &KitProperties::new())
            .ok();
        let state = handle
            .clone()
            .map_or(CachedHandle::Missing, CachedHandle::Found);
        *self.sans_serif.borrow_mut() = state;
        handle
    }

    fn default_face_covering_uncached(
        &self,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        for family in default_family_names() {
            if let Some(face) = self.family_face_covering(family, request, character) {
                return Some(face);
            }
        }
        let handle = self.sans_serif_handle()?;
        if !self.cache.contains(&handle, character) {
            return None;
        }
        self.face_meta(&handle).map(|meta| face_from_meta(&meta))
    }

    fn default_face(&self, request: &StyleFontRequest) -> Option<(FontFace, u32)> {
        let style = matching::StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        for family in default_family_names() {
            let entry = self.family_entry(family);
            let mut best: Option<(&FamilyFace, u32)> = None;
            for face in &entry.faces {
                let score = matching::attribute_similarity(
                    matching::FaceAttributes {
                        weight: face.meta.0.weight,
                        italic: face.meta.0.italic,
                        bold: face.meta.0.weight >= 600,
                    },
                    style,
                );
                if best.is_none_or(|(_, current)| score < current) {
                    best = Some((face, score));
                }
            }
            if let Some((face, score)) = best {
                return Some((face_from_meta(&face.meta), score));
            }
        }
        let handle = self.sans_serif_handle()?;
        let meta = self.face_meta(&handle)?;
        Some((face_from_meta(&meta), 0))
    }

    pub(crate) fn coverage_for_face(
        &self,
        face: &FontFace,
        chars: &BTreeSet<char>,
    ) -> Option<Coverage> {
        let path = face.path.as_ref()?;
        let handle = KitHandle::from_path(path.clone(), face.face_index);
        self.coverage_for_handle(&handle, chars)
    }

    pub(crate) fn find_face_by_name(&self, name: &str) -> Option<FontFace> {
        let name = matching::without_vertical(name);
        for face in &self.family_entry(name).faces {
            if face.meta.0.family.eq_ignore_ascii_case(name)
                || face.meta.0.full_name.eq_ignore_ascii_case(name)
                || face.meta.0.postscript_name.eq_ignore_ascii_case(name)
            {
                return Some(face_from_meta(&face.meta));
            }
        }
        self.names
            .find(&[name])
            .map(|matched| face_from_match(&matched))
    }
}

impl GlyphResolver for PlatformProvider {
    fn covers(&self, face: &FontFace, character: char) -> bool {
        let Some(path) = face.path.as_ref() else {
            return false;
        };
        self.cache.contains_path(path, face.face_index, character)
    }

    fn family_face_covering(
        &self,
        family: &str,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        let key = (family.to_owned(), request.bold, request.italic, character);
        if let Some(cached) = self.cover_cache.borrow().get(&key) {
            return cached.clone();
        }
        let face = self.family_face_covering_uncached(family, request, character);
        let _ = self.cover_cache.borrow_mut().insert(key, face.clone());
        face
    }

    fn default_face_covering(
        &self,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        let key = (request.bold, request.italic, character);
        if let Some(cached) = self.default_cover_cache.borrow().get(&key) {
            return cached.clone();
        }
        let face = self.default_face_covering_uncached(request, character);
        let _ = self
            .default_cover_cache
            .borrow_mut()
            .insert(key, face.clone());
        face
    }

    fn native_fallback_family(&self, character: char) -> Option<String> {
        if let Some(cached) = self.fallback_family_cache.borrow().get(&character) {
            return cached.clone();
        }
        let family = crate::core::provider::name_probe::fallback_family(character);
        let _ = self
            .fallback_family_cache
            .borrow_mut()
            .insert(character, family.clone());
        family
    }
}

impl FontProvider for PlatformProvider {
    fn name(&self) -> &'static str {
        platform_label()
    }

    fn lookup(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult {
        self.lookup_native(request, embedded)
    }
}

fn substituted_family(family: &str) -> &str {
    if family.eq_ignore_ascii_case("sans-serif") {
        default_family_names().first().copied().unwrap_or(family)
    } else if family.eq_ignore_ascii_case("serif") {
        serif_family_name()
    } else if family.eq_ignore_ascii_case("monospace") {
        monospace_family_name()
    } else {
        family
    }
}

const fn default_family_names() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &["Arial"]
    }
    #[cfg(not(target_os = "windows"))]
    {
        &[]
    }
}

const fn serif_family_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Times New Roman"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "serif"
    }
}

const fn monospace_family_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Courier New"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "monospace"
    }
}

fn font_from_handle(handle: &KitHandle) -> Option<KitFont> {
    KitFont::from_handle(handle).ok()
}

fn face_from_kit(font: &KitFont, handle: &KitHandle) -> FontFace {
    let (path, face_index) = match handle {
        KitHandle::Path { path, font_index } => (Some(path.clone()), *font_index),
        KitHandle::Memory { font_index, .. } => (None, *font_index),
    };
    let properties = font.properties();
    let family = font.family_name();
    let subfamily = if properties.style == KitStyle::Italic {
        "Italic"
    } else if properties.weight.0 >= 600.0 {
        "Bold"
    } else {
        "Regular"
    };
    FontFace {
        family,
        subfamily: subfamily.to_owned(),
        full_name: font.full_name(),
        postscript_name: font.postscript_name().unwrap_or_default(),
        path,
        face_index,
        weight: weight_to_u16(properties.weight.0),
        italic: matches!(properties.style, KitStyle::Italic | KitStyle::Oblique),
        source: FontSource::System,
    }
}

fn face_from_meta(meta: &FaceMeta) -> FontFace {
    meta.0.face(meta.1.clone(), meta.2)
}

fn coverage_from_kit(font: &KitFont, chars: &BTreeSet<char>) -> Coverage {
    let mut missing = Vec::new();
    for character in chars {
        if font.glyph_for_char(*character).is_none() {
            missing.push(*character);
        }
    }
    Coverage {
        requested: chars.len(),
        missing,
    }
}

fn weight_to_u16(value: f32) -> u16 {
    let rounded = value.round().clamp(100.0, 900.0).to_string();
    rounded
        .split('.')
        .next()
        .and_then(|whole| whole.parse::<u16>().ok())
        .unwrap_or(400)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::weight_to_u16;
    use crate::core::metadata::read_metadata;
    use crate::core::model::StyleFontRequest;
    use crate::core::provider::set::{Backend, ProviderSet};

    #[test]
    fn weight_conversion_is_bounded() {
        assert_eq!(weight_to_u16(400.0), 400);
        assert_eq!(weight_to_u16(12.0), 100);
        assert_eq!(weight_to_u16(1400.0), 900);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn directwrite_provider_is_available() {
        let loaded = ProviderSet::load();
        assert!(loaded.is_ok());
        if let Ok(provider) = loaded {
            assert!(provider.platform_available());
            assert!(provider.gdi_available());
            assert_eq!(provider.backend(), Backend::Platform);
            assert!(provider.face_count() > 0);
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn directwrite_metadata_is_parsed() {
        let loaded = ProviderSet::load();
        assert!(loaded.is_ok());
        if let Ok(provider) = loaded {
            let request = StyleFontRequest {
                style_name: "Default".to_owned(),
                family: "Arial".to_owned(),
                bold: false,
                italic: false,
                encoding: 1,
                usage: 0,
                chars: BTreeSet::from(['A', '永']),
                char_order: vec!['A', '永'],
                sample: String::new(),
            };
            let result = provider.lookup(&request, &[]);
            if let Some(ref path) = result.face.path {
                assert!(path.exists());
                let metadata = read_metadata(&result.face);
                assert!(metadata.is_ok());
                if let Ok(metadata) = metadata {
                    assert_ne!(metadata.full_name, "");
                    assert!(metadata.glyph_count > 0);
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn gdi_backend_is_scoped_to_windows() {
        let loaded = ProviderSet::load();
        assert!(loaded.is_ok());
        if let Ok(mut provider) = loaded {
            assert!(provider.set_backend(Backend::Gdi));
            assert_eq!(provider.backend(), Backend::Gdi);
            let request = StyleFontRequest {
                style_name: "Default".to_owned(),
                family: "Arial".to_owned(),
                bold: false,
                italic: false,
                encoding: 1,
                usage: 1,
                chars: BTreeSet::from(['A']),
                char_order: vec!['A'],
                sample: String::new(),
            };
            let result = provider.lookup(&request, &[]);
            assert!(result.face.path.is_some(), "{result:?}");
            assert!(matches!(
                result.status,
                crate::core::font::LookupStatus::Installed | crate::core::font::LookupStatus::Alias
            ));
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn gdi_has_no_per_glyph_fontlink_plan() {
        let loaded = ProviderSet::load();
        assert!(loaded.is_ok());
        if let Ok(mut provider) = loaded {
            assert!(provider.set_backend(Backend::Gdi));
            let request = StyleFontRequest {
                style_name: "Default".to_owned(),
                family: "Arial".to_owned(),
                bold: false,
                italic: false,
                encoding: 1,
                usage: 1,
                chars: BTreeSet::from(['中']),
                char_order: vec!['中'],
                sample: String::new(),
            };
            let result = provider.lookup(&request, &[]);
            assert_eq!(result.status, crate::core::font::LookupStatus::Glyph);
            assert_eq!(result.glyph_plan.fallbacks, Vec::new());
            assert_eq!(result.glyph_plan.unresolved, vec!['中']);
        }
    }

    #[test]
    fn backend_labels_are_distinct() {
        assert_ne!(Backend::Platform.label(), Backend::FontDb.label());
        assert_ne!(Backend::Gdi.label(), Backend::FontDb.label());
    }
}
