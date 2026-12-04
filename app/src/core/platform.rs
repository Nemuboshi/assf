//! Native platform font providers and the backend switch.
//!
//! `font-kit` selects DirectWrite on Windows, CoreText on macOS and
//! fontconfig on Linux; `fontdb` remains the portable fallback. The Windows
//! build additionally exposes the classic VSFilter/GDI selection through the
//! `gdi-font` safe wrapper crate. Keeping all of them behind
//! `ProviderSet` makes the backend switch explicit and testable.

use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
};

use font_kit::{
    family_name::FamilyName,
    font::Font as KitFont,
    handle::Handle as KitHandle,
    properties::{Properties as KitProperties, Style as KitStyle},
    source::SystemSource,
};

use crate::core::face::{Coverage, FontFace, FontSource};
use crate::core::fallback::{self, GlyphPlan, GlyphResolver};
use crate::core::font::{
    FontProvider, LookupResult, LookupStatus, ProviderError, SystemFontProvider, embedded_result,
};
use crate::core::matching;
use crate::core::model::{EmbeddedFont, StyleFontRequest};

/// Which native backend analyses fonts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// The operating system's native font source.
    Platform,
    /// Classic VSFilter/GDI selection (Windows only).
    Gdi,
    /// The portable fontdb index.
    FontDb,
}

impl Backend {
    /// Label for the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Platform => platform_label(),
            Self::Gdi => "VSFilter（GDI）",
            Self::FontDb => "fontdb（通用）",
        }
    }

    /// The label of the backend picker: the libass path names its provider.
    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Platform => {
                #[cfg(target_os = "windows")]
                {
                    "libass（DirectWrite）"
                }
                #[cfg(target_os = "macos")]
                {
                    "libass（CoreText）"
                }
                #[cfg(target_os = "linux")]
                {
                    "libass（fontconfig）"
                }
                #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
                {
                    "libass"
                }
            }
            Self::Gdi => "VSFilter（GDI）",
            Self::FontDb => "fontdb（通用）",
        }
    }

    /// Whether this backend is compiled for the current target.
    #[must_use]
    pub const fn compiled(self) -> bool {
        match self {
            Self::Gdi => cfg!(target_os = "windows"),
            Self::Platform | Self::FontDb => true,
        }
    }
}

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

/// One engine's result for the inspector's “查找对比” panel (§5.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineOutcome {
    /// Engine label shown in the list.
    pub label: String,
    /// Whether the engine can run on this platform.
    pub available: bool,
    /// A short note when unavailable, or a description of the method.
    pub note: String,
    /// The engine's result for the current request, when available.
    pub result: Option<LookupResult>,
}

/// The metadata read from a parsed face, without loading a rasterizer.
#[derive(Debug, Clone)]
struct ParsedMeta {
    family: String,
    full_name: String,
    postscript_name: String,
    weight: u16,
    italic: bool,
}

/// One face's metadata, path and collection index.
type FaceMeta = (ParsedMeta, Option<PathBuf>, u32);

/// A face file and its index inside a collection.
type FaceKey = (PathBuf, u32);

impl ParsedMeta {
    fn from_ttf(parsed: &ttf_parser::Face<'_>, fallback_family: &str) -> Self {
        let mut family = String::new();
        let mut full_name = String::new();
        let mut postscript_name = String::new();
        let mut mac_postscript = String::new();
        for name in parsed.names() {
            if name.name_id == ttf_parser::name_id::POST_SCRIPT_NAME {
                let Some(value) = postscript_record_text(&name) else {
                    continue;
                };
                if name.platform_id == ttf_parser::PlatformId::Macintosh
                    && mac_postscript.is_empty()
                {
                    mac_postscript = value;
                } else if postscript_name.is_empty() {
                    postscript_name = value;
                }
                continue;
            }
            let Some(value) = name.to_string() else {
                continue;
            };
            if value.is_empty() {
                continue;
            }
            if !name.is_unicode() {
                continue;
            }
            if matches!(
                name.name_id,
                ttf_parser::name_id::FAMILY | ttf_parser::name_id::TYPOGRAPHIC_FAMILY
            ) && family.is_empty()
            {
                family = value;
            } else if name.name_id == ttf_parser::name_id::FULL_NAME && full_name.is_empty() {
                full_name = value;
            }
        }
        if !mac_postscript.is_empty() {
            postscript_name = mac_postscript;
        }
        let family = if family.is_empty() {
            fallback_family.to_owned()
        } else {
            family
        };
        if full_name.is_empty() {
            full_name.clone_from(&family);
        }
        Self {
            family,
            full_name,
            postscript_name,
            weight: parsed.weight().to_number(),
            italic: parsed.is_italic() || parsed.is_oblique(),
        }
    }

    fn face(&self, path: Option<PathBuf>, face_index: u32) -> FontFace {
        let subfamily = if self.italic && self.weight >= 600 {
            "Bold Italic"
        } else if self.weight >= 600 {
            "Bold"
        } else if self.italic {
            "Italic"
        } else {
            "Regular"
        };
        FontFace {
            family: self.family.clone(),
            subfamily: subfamily.to_owned(),
            full_name: self.full_name.clone(),
            postscript_name: self.postscript_name.clone(),
            path,
            face_index,
            weight: self.weight,
            italic: self.italic,
            source: FontSource::System,
        }
    }
}

/// A platform-native provider through font-kit.
pub struct PlatformProvider {
    source: SystemSource,
    faces: usize,
    file_cache: RefCell<HashMap<PathBuf, Rc<Vec<u8>>>>,
    name_cache: RefCell<HashMap<String, Option<gdi_font::probe::FontMatch>>>,
    meta_cache: RefCell<HashMap<FaceKey, FaceMeta>>,
    family_cache: RefCell<HashMap<String, Rc<Vec<KitHandle>>>>,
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
        // Do not enumerate every face here: font-kit's DirectWrite source
        // creates a font face for each handle and takes seconds on a large
        // Windows font set. Family enumeration is enough for the startup
        // count and keeps first paint interactive; a name miss asks
        // DirectWrite's metadata directly through `gdi-font`.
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
            file_cache: RefCell::new(HashMap::new()),
            name_cache: RefCell::new(HashMap::new()),
            meta_cache: RefCell::new(HashMap::new()),
            family_cache: RefCell::new(HashMap::new()),
        })
    }

    /// Number of indexed families (not faces).
    ///
    /// Counting faces requires the expensive DirectWrite handle walk, so the
    /// startup status reports families; a name miss asks DirectWrite for
    /// metadata without building a full face index.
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
        if let Some(mut result) = embedded_result(request, embedded) {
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
            return result;
        }
        let family = substituted_family(&request.family);
        let mut best = self.best_face_from_handles(self.family_handles(family), request);
        if best.is_none()
            && let Some(matched) = self.find_face_cached(&[family])
        {
            if matched.matched_by == gdi_font::probe::MatchKind::Family {
                best = self.best_face_from_handles(self.family_handles(&matched.family), request);
            }
            if best.is_none() {
                let face = face_from_match(&matched);
                let coverage = self
                    .coverage_for_face(&face, &request.chars)
                    .unwrap_or_else(|| Coverage {
                        requested: request.chars.len(),
                        missing: request.chars.iter().copied().collect(),
                    });
                best = Some((face, coverage, 0));
            }
        }
        let Some((face, coverage, _)) = best else {
            return self.fallback_result(request);
        };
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

    fn family_handles(&self, family: &str) -> Vec<KitHandle> {
        if let Some(cached) = self.family_cache.borrow().get(family) {
            return cached.as_ref().clone();
        }
        // The family list is immutable for the process lifetime, and the
        // fallback planner re-asks for the same families per missing
        // character; each DirectWrite query costs tens of microseconds.
        let handles = self
            .source
            .select_family_by_name(family)
            .map_or_else(|_| Vec::new(), |family| family.fonts().to_vec());
        let handles = Rc::new(handles);
        self.family_cache
            .borrow_mut()
            .insert(family.to_owned(), Rc::clone(&handles));
        handles.as_ref().clone()
    }

    fn find_face_cached(&self, names: &[&str]) -> Option<gdi_font::probe::FontMatch> {
        let key = names.join("\u{1f}");
        if let Some(cached) = self.name_cache.borrow().get(&key) {
            return cached.clone();
        }
        let found = gdi_font::probe::find_face(names);
        self.name_cache.borrow_mut().insert(key, found.clone());
        found
    }

    fn best_face_from_handles(
        &self,
        handles: Vec<KitHandle>,
        request: &StyleFontRequest,
    ) -> Option<(FontFace, Coverage, u32)> {
        let style = matching::StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        let mut best: Option<(FontFace, Coverage, u32)> = None;
        for handle in handles {
            let Some((face, coverage)) = self.face_and_coverage(&handle, &request.chars) else {
                continue;
            };
            let score = matching::attribute_similarity(
                matching::FaceAttributes {
                    weight: face.weight,
                    italic: face.italic,
                    bold: face.weight >= 600,
                },
                style,
            );
            if best.as_ref().is_none_or(|(_, _, current)| score < *current) {
                best = Some((face, coverage, score));
            }
        }
        best
    }

    fn file_bytes(&self, path: &Path) -> Option<Rc<Vec<u8>>> {
        if let Some(bytes) = self.file_cache.borrow().get(path) {
            return Some(Rc::clone(bytes));
        }
        let bytes = Rc::new(std::fs::read(path).ok()?);
        self.file_cache
            .borrow_mut()
            .insert(path.to_path_buf(), Rc::clone(&bytes));
        Some(bytes)
    }

    fn with_parsed<T>(
        &self,
        handle: &KitHandle,
        action: impl FnOnce(&ttf_parser::Face<'_>, &Path, u32) -> T,
    ) -> Option<T> {
        match handle {
            KitHandle::Path { path, font_index } => {
                let bytes = self.file_bytes(path)?;
                let parsed = ttf_parser::Face::parse(&bytes, *font_index).ok()?;
                Some(action(&parsed, path, *font_index))
            }
            KitHandle::Memory { .. } => None,
        }
    }

    fn face_meta(&self, handle: &KitHandle) -> Option<FaceMeta> {
        // A font file's name table never changes while the process runs. The
        // fallback planner re-asks for the same faces for every missing
        // character, and each miss re-reads and re-parses the whole file.
        let key = match handle {
            KitHandle::Path { path, font_index } => Some((path.clone(), *font_index)),
            KitHandle::Memory { .. } => None,
        };
        if let Some(key) = key.as_ref()
            && let Some(cached) = self.meta_cache.borrow().get(key)
        {
            return Some(cached.clone());
        }
        if let Some(meta) = self.with_parsed(handle, |parsed, path, index| {
            (
                ParsedMeta::from_ttf(parsed, &fallback_family_name(path)),
                Some(path.to_path_buf()),
                index,
            )
        }) {
            if let Some(key) = key {
                self.meta_cache.borrow_mut().insert(key, meta.clone());
            }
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
        Some((meta, face.path, face.face_index))
    }

    fn face_and_coverage(
        &self,
        handle: &KitHandle,
        chars: &BTreeSet<char>,
    ) -> Option<(FontFace, Coverage)> {
        if let Some(result) = self.with_parsed(handle, |parsed, path, index| {
            let meta = ParsedMeta::from_ttf(parsed, &fallback_family_name(path));
            let face = meta.face(Some(path.to_path_buf()), index);
            let mut missing = Vec::new();
            for character in chars {
                if parsed.glyph_index(*character).is_none() {
                    missing.push(*character);
                }
            }
            (
                face,
                Coverage {
                    requested: chars.len(),
                    missing,
                },
            )
        }) {
            return Some(result);
        }
        let font = font_from_handle(handle)?;
        let face = face_from_kit(&font, handle);
        let coverage = coverage_from_kit(&font, chars);
        Some((face, coverage))
    }

    fn default_face(&self, request: &StyleFontRequest) -> Option<(FontFace, u32)> {
        let style = matching::StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        for family in default_family_names() {
            let mut best: Option<(FontFace, u32)> = None;
            for handle in self.family_handles(family) {
                let Some((meta, path, index)) = self.face_meta(&handle) else {
                    continue;
                };
                let face = meta.face(path, index);
                let score = matching::attribute_similarity(
                    matching::FaceAttributes {
                        weight: face.weight,
                        italic: face.italic,
                        bold: face.weight >= 600,
                    },
                    style,
                );
                if best.as_ref().is_none_or(|(_, current)| score < *current) {
                    best = Some((face, score));
                }
            }
            if best.is_some() {
                return best;
            }
        }
        let handle = self
            .source
            .select_best_match(&[FamilyName::SansSerif], &KitProperties::new())
            .ok()?;
        let (meta, path, index) = self.face_meta(&handle)?;
        Some((meta.face(path, index), 0))
    }

    fn coverage_for_face(&self, face: &FontFace, chars: &BTreeSet<char>) -> Option<Coverage> {
        let path = face.path.as_ref()?;
        let handle = KitHandle::from_path(path.clone(), face.face_index);
        self.with_parsed(&handle, |parsed, _, _| {
            let mut missing = Vec::new();
            for character in chars {
                if parsed.glyph_index(*character).is_none() {
                    missing.push(*character);
                }
            }
            Coverage {
                requested: chars.len(),
                missing,
            }
        })
    }

    fn find_face_by_name(&self, name: &str) -> Option<FontFace> {
        let family_handles = self.family_handles(name);
        for handle in &family_handles {
            let Some((meta, path, index)) = self.face_meta(handle) else {
                continue;
            };
            if meta.family.eq_ignore_ascii_case(name)
                || meta.full_name.eq_ignore_ascii_case(name)
                || meta.postscript_name.eq_ignore_ascii_case(name)
            {
                return Some(meta.face(path, index));
            }
        }
        self.find_face_cached(&[name])
            .map(|matched| face_from_match(&matched))
    }

    #[cfg(target_os = "windows")]
    #[allow(
        clippy::too_many_lines,
        reason = "GDI lookup keeps selection, coverage, reverse lookup and status semantics in one place; splitting would duplicate the provider boundary"
    )]
    fn lookup_gdi(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult {
        if let Some(mut result) = embedded_result(request, embedded) {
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
        let mut face = self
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
        let coverage = self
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
}

impl GlyphResolver for PlatformProvider {
    fn covers(&self, face: &FontFace, character: char) -> bool {
        let Some(path) = face.path.as_ref() else {
            return false;
        };
        let handle = KitHandle::from_path(path.clone(), face.face_index);
        self.with_parsed(&handle, |parsed, _, _| {
            parsed.glyph_index(character).is_some()
        })
        .unwrap_or(false)
    }

    fn family_face_covering(
        &self,
        family: &str,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        let style = matching::StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        let mut best: Option<(FontFace, u32)> = None;
        let mut handles = self.family_handles(family);
        if handles.is_empty()
            && let Some(matched) = self.find_face_cached(&[family])
        {
            let face = face_from_match(&matched);
            if self.covers(&face, character) {
                return Some(face);
            }
            if matched.matched_by == gdi_font::probe::MatchKind::Family {
                handles = self.family_handles(&matched.family);
            }
        }
        for handle in handles {
            let Some((meta, path, index)) = self.face_meta(&handle) else {
                continue;
            };
            let covers = self
                .with_parsed(&handle, |parsed, _, _| {
                    parsed.glyph_index(character).is_some()
                })
                .unwrap_or(false);
            if !covers {
                continue;
            }
            let face = meta.face(path, index);
            let score = matching::attribute_similarity(
                matching::FaceAttributes {
                    weight: face.weight,
                    italic: face.italic,
                    bold: face.weight >= 600,
                },
                style,
            );
            if best.as_ref().is_none_or(|(_, current)| score < *current) {
                best = Some((face, score));
            }
        }
        best.map(|(face, _)| face)
    }

    fn default_face_covering(
        &self,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        for family in default_family_names() {
            if let Some(face) = self.family_face_covering(family, request, character) {
                return Some(face);
            }
        }
        let handle = self
            .source
            .select_best_match(&[FamilyName::SansSerif], &KitProperties::new())
            .ok()?;
        let covers = self
            .with_parsed(&handle, |parsed, _, _| {
                parsed.glyph_index(character).is_some()
            })
            .unwrap_or(false);
        if !covers {
            return None;
        }
        let (meta, path, index) = self.face_meta(&handle)?;
        Some(meta.face(path, index))
    }

    fn native_fallback_family(&self, character: char) -> Option<String> {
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

fn face_from_match(matched: &gdi_font::probe::FontMatch) -> FontFace {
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

fn postscript_record_text(name: &ttf_parser::name::Name<'_>) -> Option<String> {
    name.to_string().or_else(|| {
        (name.platform_id == ttf_parser::PlatformId::Macintosh).then(|| {
            name.name
                .iter()
                .map(|byte| char::from(*byte))
                .collect::<String>()
        })
    })
}

fn fallback_family_name(path: &Path) -> String {
    path.file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("unknown")
        .to_owned()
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

/// Both indexed providers and the active backend.
pub struct ProviderSet {
    platform: Option<PlatformProvider>,
    fontdb: SystemFontProvider,
    backend: Backend,
    gdi_available: bool,
}

impl ProviderSet {
    /// Loads the native source and the portable fallback.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when no provider can be indexed.
    pub fn load() -> Result<Self, ProviderError> {
        let platform = PlatformProvider::load().ok();
        let gdi_available = cfg!(target_os = "windows") && platform.is_some();
        let fontdb = SystemFontProvider::load()?;
        let backend = if platform.is_some() {
            Backend::Platform
        } else {
            Backend::FontDb
        };
        Ok(Self {
            platform,
            fontdb,
            backend,
            gdi_available,
        })
    }

    /// Active backend.
    #[must_use]
    pub const fn backend(&self) -> Backend {
        self.backend
    }

    /// Whether DirectWrite/CoreText/fontconfig is available.
    #[must_use]
    pub const fn platform_available(&self) -> bool {
        self.platform.is_some()
    }

    /// Whether VSFilter/GDI is available on this build and machine.
    #[must_use]
    pub const fn gdi_available(&self) -> bool {
        self.gdi_available
    }

    /// Switches backend; returns false when the backend is unavailable.
    pub fn set_backend(&mut self, backend: Backend) -> bool {
        if backend == Backend::Platform && self.platform.is_none() {
            return false;
        }
        if backend == Backend::Gdi && !self.gdi_available {
            return false;
        }
        self.backend = backend;
        true
    }

    /// Face count of the active backend.
    #[must_use]
    pub fn face_count(&self) -> usize {
        match self.backend {
            Backend::Platform | Backend::Gdi => self
                .platform
                .as_ref()
                .map_or_else(|| self.fontdb.face_count(), PlatformProvider::face_count),
            Backend::FontDb => self.fontdb.face_count(),
        }
    }

    /// Resolves one style through the active backend.
    pub fn lookup(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult {
        match self.backend {
            Backend::Platform => self.platform.as_ref().map_or_else(
                || self.fontdb.lookup(request, embedded),
                |provider| provider.lookup_native(request, embedded),
            ),
            Backend::Gdi => {
                #[cfg(target_os = "windows")]
                {
                    self.platform.as_ref().map_or_else(
                        || self.fontdb.lookup(request, embedded),
                        |provider| provider.lookup_gdi(request, embedded),
                    )
                }
                #[cfg(not(target_os = "windows"))]
                {
                    self.fontdb.lookup(request, embedded)
                }
            }
            Backend::FontDb => self.fontdb.lookup(request, embedded),
        }
    }

    /// Rebuilds both indexes.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError`] when the portable fallback disappears.
    pub fn rebuild(&mut self) -> Result<(), ProviderError> {
        let platform = PlatformProvider::load().ok();
        let fontdb = SystemFontProvider::load()?;
        self.gdi_available = cfg!(target_os = "windows") && platform.is_some();
        self.platform = platform;
        self.fontdb = fontdb;
        if !self.backend.compiled() {
            self.backend = Backend::FontDb;
        }
        if self.backend == Backend::Platform && self.platform.is_none() {
            self.backend = Backend::FontDb;
        }
        if self.backend == Backend::Gdi && !self.gdi_available {
            self.backend = Backend::FontDb;
        }
        Ok(())
    }

    /// Every engine's result for the current request, for §5.4.
    ///
    /// The list always names the engines this build knows; engines that cannot
    /// run on this platform are reported unavailable with a reason instead of
    /// being dropped.
    #[must_use]
    pub fn compare(
        &self,
        request: &StyleFontRequest,
        embedded: &[EmbeddedFont],
    ) -> Vec<EngineOutcome> {
        let mut engines = Vec::new();
        match &self.platform {
            Some(platform) => engines.push(EngineOutcome {
                label: format!("libass（{}）", platform_label()),
                available: true,
                note: "名称 + 样式打分 + 逐字回退".to_owned(),
                result: Some(platform.lookup_native(request, embedded)),
            }),
            None => engines.push(EngineOutcome {
                label: format!("libass（{}）", platform_label()),
                available: false,
                note: "本机无此平台字体源".to_owned(),
                result: None,
            }),
        }
        #[cfg(target_os = "windows")]
        {
            let result = self
                .platform
                .as_ref()
                .map(|platform| platform.lookup_gdi(request, embedded));
            engines.push(EngineOutcome {
                label: "VSFilter（GDI）".to_owned(),
                available: result.is_some(),
                note: "CreateFontIndirect + GetTextFace，文件名为反查".to_owned(),
                result,
            });
        }
        #[cfg(not(target_os = "windows"))]
        {
            engines.push(EngineOutcome {
                label: "VSFilter（GDI）".to_owned(),
                available: false,
                note: "仅 Windows".to_owned(),
                result: None,
            });
        }
        engines.push(EngineOutcome {
            label: "fontdb（通用）".to_owned(),
            available: true,
            note: "可移植字体索引".to_owned(),
            result: Some(self.fontdb.lookup(request, embedded)),
        });
        let unavailable: [(&str, &str); 2] = if cfg!(target_os = "windows") {
            [("CoreText", "仅 macOS"), ("fontconfig", "仅 Linux")]
        } else if cfg!(target_os = "macos") {
            [("DirectWrite", "仅 Windows"), ("fontconfig", "仅 Linux")]
        } else {
            [("DirectWrite", "仅 Windows"), ("CoreText", "仅 macOS")]
        };
        for (label, note) in unavailable {
            engines.push(EngineOutcome {
                label: label.to_owned(),
                available: false,
                note: note.to_owned(),
                result: None,
            });
        }
        engines
    }
}

impl FontProvider for ProviderSet {
    fn name(&self) -> &'static str {
        self.backend.label()
    }

    fn lookup(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult {
        Self::lookup(self, request, embedded)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Backend, ProviderSet, encoding_to_charset, weight_to_u16};
    use crate::core::metadata::read_metadata;
    use crate::core::model::StyleFontRequest;

    #[test]
    fn weight_conversion_is_bounded() {
        assert_eq!(weight_to_u16(400.0), 400);
        assert_eq!(weight_to_u16(12.0), 100);
        assert_eq!(weight_to_u16(1400.0), 900);
    }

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
