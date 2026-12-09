//! System font indexing and libass-like matching/coverage; platform backends
//! live in `core::platform` and share `core::matching`/`core::fallback`.

use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    rc::Rc,
};

use fontdb::{Database, Family, Query, Source, Stretch, Style as DbStyle, Weight as DbWeight};
use thiserror::Error;

use crate::core::charset::CharSet;
use crate::core::face::{Coverage, FontFace, FontSource};
use crate::core::fallback::{self, GlyphFallback, GlyphPlan, GlyphResolver};
use crate::core::matching::{self, FaceAttributes, StyleAttributes};
use crate::core::model::{EmbeddedFont, StyleFontRequest, SubtitleDoc};
use crate::core::script::{self, Script};

/// The result of matching one style request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupResult {
    /// The style request that produced this row.
    pub style: StyleFontRequest,
    /// Combined status for the row.
    pub status: LookupStatus,
    /// The main face that will render the text.
    pub face: FontFace,
    /// The first appended face, kept for the compact table reason.
    pub fallback: Option<FontFace>,
    /// Per-glyph appended faces, at most libass's ten-face limit.
    pub glyph_plan: GlyphPlan,
    /// One-line explanation for the table and inspector.
    pub reason: String,
    /// Coverage of the requested characters by the main face.
    pub coverage: Coverage,
}

impl LookupResult {
    /// The first appended face, when one exists.
    #[must_use]
    pub fn first_fallback(&self) -> Option<&GlyphFallback> {
        self.glyph_plan.fallbacks.first()
    }

    /// Characters that no face in the plan covers.
    #[must_use]
    pub fn unresolved(&self) -> &[char] {
        &self.glyph_plan.unresolved
    }
}

/// The status semantics used by the table and filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupStatus {
    /// The requested family is installed and covers every character.
    Installed,
    /// A name mapped to a different face.
    Alias,
    /// The requested family is absent and another face covers the text.
    Fallback,
    /// No face could be found.
    Missing,
    /// The family exists but some characters need a fallback.
    Glyph,
    /// The face is shipped inside the subtitle.
    Embedded,
}

impl LookupStatus {
    /// Chinese label for the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Installed => "已安装",
            Self::Alias => "别名",
            Self::Fallback => "替换",
            Self::Missing => "未找到",
            Self::Glyph => "缺字",
            Self::Embedded => "内嵌",
        }
    }

    /// Sort priority for aggregate rows: worse statuses come first.
    #[must_use]
    pub const fn priority(self) -> u8 {
        match self {
            Self::Missing => 0,
            Self::Fallback => 1,
            Self::Glyph => 2,
            Self::Alias => 3,
            Self::Embedded => 4,
            Self::Installed => 5,
        }
    }
}

impl FontFace {
    /// A placeholder for a request whose family cannot be found.
    #[must_use]
    pub fn missing(request: &StyleFontRequest) -> Self {
        let subfamily = if request.bold && request.italic {
            "Bold Italic"
        } else if request.bold {
            "Bold"
        } else if request.italic {
            "Italic"
        } else {
            "Regular"
        };
        Self {
            family: request.family.clone(),
            subfamily: subfamily.to_owned(),
            full_name: request.family.clone(),
            postscript_name: String::new(),
            path: None,
            face_index: 0,
            weight: requested_weight(request),
            italic: request.italic,
            source: FontSource::Missing,
        }
    }

    /// A placeholder for a face shipped in the subtitle.
    #[must_use]
    pub fn embedded(name: &str) -> Self {
        Self {
            family: name.to_owned(),
            subfamily: "Embedded".to_owned(),
            full_name: name.to_owned(),
            postscript_name: String::new(),
            path: None,
            face_index: 0,
            weight: 400,
            italic: false,
            source: FontSource::Embedded,
        }
    }
}

/// Resolves a request that names a `[Fonts]` attachment; libass falls back to
/// system faces for missing glyphs.
#[must_use]
pub fn embedded_result(
    request: &StyleFontRequest,
    embedded: &[EmbeddedFont],
) -> Option<LookupResult> {
    let font = embedded
        .iter()
        .find(|font| font.name.eq_ignore_ascii_case(&request.family))?;
    let face = embedded_face(font);
    let coverage = embedded_coverage(font, &request.chars);
    let missing = coverage.missing_count();
    Some(LookupResult {
        style: request.clone(),
        status: LookupStatus::Embedded,
        face,
        fallback: None,
        glyph_plan: GlyphPlan::default(),
        reason: if missing == 0 {
            "字幕内嵌字体".to_owned()
        } else {
            format!("字幕内嵌字体；主字面缺 {missing} 个字")
        },
        coverage,
    })
}

fn embedded_face(font: &EmbeddedFont) -> FontFace {
    if !font.has_data() {
        return FontFace::embedded(&font.name);
    }
    let Ok(parsed) = ttf_parser::Face::parse(&font.data, 0) else {
        return FontFace::embedded(&font.name);
    };
    let name = |id: u16| {
        parsed
            .names()
            .into_iter()
            .find(|entry| entry.name_id == id && entry.is_unicode())
            .and_then(|entry| entry.to_string())
            .unwrap_or_default()
    };
    let postscript_name = {
        let mut mac = String::new();
        let mut other = String::new();
        for entry in parsed.names() {
            if entry.name_id != ttf_parser::name_id::POST_SCRIPT_NAME {
                continue;
            }
            let value = entry.to_string().or_else(|| {
                (entry.platform_id == ttf_parser::PlatformId::Macintosh).then(|| {
                    entry
                        .name
                        .iter()
                        .map(|byte| char::from(*byte))
                        .collect::<String>()
                })
            });
            let Some(value) = value else {
                continue;
            };
            if entry.platform_id == ttf_parser::PlatformId::Macintosh && mac.is_empty() {
                mac = value;
            } else if other.is_empty() {
                other = value;
            }
        }
        if mac.is_empty() { other } else { mac }
    };
    let family = {
        let value = name(ttf_parser::name_id::FAMILY);
        if value.is_empty() {
            font.name.clone()
        } else {
            value
        }
    };
    let full_name = {
        let value = name(ttf_parser::name_id::FULL_NAME);
        if value.is_empty() {
            family.clone()
        } else {
            value
        }
    };
    let weight = parsed.weight().to_number();
    let italic = parsed.is_italic() || parsed.is_oblique();
    let subfamily = if italic && weight >= 600 {
        "Bold Italic"
    } else if weight >= 600 {
        "Bold"
    } else if italic {
        "Italic"
    } else {
        "Regular"
    };
    FontFace {
        family,
        subfamily: subfamily.to_owned(),
        full_name,
        postscript_name,
        path: None,
        face_index: 0,
        weight,
        italic,
        source: FontSource::Embedded,
    }
}

fn embedded_coverage(font: &EmbeddedFont, chars: &BTreeSet<char>) -> Coverage {
    let requested = chars.len();
    if !font.has_data() {
        return Coverage::complete(requested);
    }
    let Ok(parsed) = ttf_parser::Face::parse(&font.data, 0) else {
        return Coverage::complete(requested);
    };
    let charset = CharSet::from_face(&parsed);
    Coverage::from_charset(&charset, chars)
}

/// One system face in the provider index.
#[derive(Debug, Clone)]
struct FaceRecord {
    id: fontdb::ID,
    family: String,
    families: Vec<String>,
    full_names: Vec<String>,
    postscript_name: String,
    is_postscript: bool,
    path: Option<PathBuf>,
    face_index: u32,
    weight: u16,
    italic: bool,
}

impl FaceRecord {
    const fn attributes(&self) -> FaceAttributes {
        FaceAttributes {
            weight: self.weight,
            italic: self.italic,
            bold: self.weight >= 600,
        }
    }

    fn face(&self) -> FontFace {
        let subfamily = if self.italic && self.weight >= 600 {
            "Bold Italic"
        } else if self.weight >= 600 {
            "Bold"
        } else if self.italic {
            "Italic"
        } else {
            "Regular"
        };
        let full_name = self
            .full_names
            .first()
            .cloned()
            .unwrap_or_else(|| format!("{} {subfamily}", self.family));
        FontFace {
            family: self.family.clone(),
            subfamily: subfamily.to_owned(),
            full_name,
            postscript_name: self.postscript_name.clone(),
            path: self.path.clone(),
            face_index: self.face_index,
            weight: self.weight,
            italic: self.italic,
            source: FontSource::System,
        }
    }
}

type CoverKey = (String, bool, bool, char);
type CoverCache = RefCell<HashMap<CoverKey, Option<FontFace>>>;
type DefaultCoverCache = RefCell<HashMap<(bool, bool, char), Option<FontFace>>>;

/// A system-font provider backed by `fontdb`.
pub struct SystemFontProvider {
    database: Database,
    records: Vec<FaceRecord>,
    family_index: HashMap<String, Vec<usize>>,
    full_or_postscript_index: HashMap<String, Vec<usize>>,
    record_by_file: HashMap<(PathBuf, u32), usize>,
    record_by_postscript: HashMap<String, usize>,
    char_sets: RefCell<HashMap<fontdb::ID, Option<Rc<CharSet>>>>,
    default_cache: RefCell<Option<Vec<usize>>>,
    family_cover_cache: CoverCache,
    default_cover_cache: DefaultCoverCache,
    fallback_family_cache: RefCell<HashMap<char, Option<String>>>,
}

impl std::fmt::Debug for SystemFontProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SystemFontProvider")
            .field("faces", &self.records.len())
            .finish_non_exhaustive()
    }
}

/// Failure to build a system font index.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// No system fonts were found.
    #[error("the system font index is empty")]
    Empty,
    /// The native platform source could not be opened.
    #[error("platform font source: {0}")]
    Platform(String),
}

impl SystemFontProvider {
    /// Builds the provider by loading the platform's system font index.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Empty`] when the platform reports no fonts.
    pub fn load() -> Result<Self, ProviderError> {
        let mut database = Database::new();
        database.load_system_fonts();
        let records = database
            .faces()
            .filter_map(|face| record_from_face(&database, face))
            .collect::<Vec<_>>();
        if records.is_empty() {
            return Err(ProviderError::Empty);
        }
        let (family_index, full_or_postscript_index) = build_name_index(&records);
        let (record_by_file, record_by_postscript) = build_face_index(&records);
        Ok(Self {
            database,
            records,
            family_index,
            full_or_postscript_index,
            record_by_file,
            record_by_postscript,
            char_sets: RefCell::new(HashMap::new()),
            default_cache: RefCell::new(None),
            family_cover_cache: RefCell::new(HashMap::new()),
            default_cover_cache: RefCell::new(HashMap::new()),
            fallback_family_cache: RefCell::new(HashMap::new()),
        })
    }

    /// Number of indexed faces.
    #[must_use]
    pub const fn face_count(&self) -> usize {
        self.records.len()
    }

    /// Rebuilds the system font index.
    ///
    /// # Errors
    ///
    /// Returns [`ProviderError::Empty`] when the rebuilt index is empty.
    pub fn rebuild(&mut self) -> Result<(), ProviderError> {
        let fresh = Self::load()?;
        self.database = fresh.database;
        self.records = fresh.records;
        self.family_index = fresh.family_index;
        self.full_or_postscript_index = fresh.full_or_postscript_index;
        self.record_by_file = fresh.record_by_file;
        self.record_by_postscript = fresh.record_by_postscript;
        self.char_sets.get_mut().clear();
        *self.default_cache.get_mut() = None;
        self.family_cover_cache.get_mut().clear();
        self.default_cover_cache.get_mut().clear();
        self.fallback_family_cache.get_mut().clear();
        Ok(())
    }

    /// Resolves one style request.
    #[must_use]
    pub fn lookup(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult {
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

        let candidates = self.candidates(request);
        if candidates.is_empty() {
            return self.fallback_result(request);
        }
        let style = StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        let Some(record) = candidates
            .iter()
            .min_by_key(|record| matching::attribute_similarity(record.attributes(), style))
        else {
            return self.fallback_result(request);
        };
        let Some(coverage) = self.coverage(record, &request.chars) else {
            return self.fallback_result(request);
        };
        let face = record.face();
        if coverage.is_complete() {
            return LookupResult {
                style: request.clone(),
                status: LookupStatus::Installed,
                face,
                fallback: None,
                glyph_plan: GlyphPlan::default(),
                reason: "名称直接匹配".to_owned(),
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

    fn candidates(&self, request: &StyleFontRequest) -> Vec<&FaceRecord> {
        let name = name_key(&request.family);
        if let Some(indices) = self.family_index.get(&name) {
            return indices
                .iter()
                .filter_map(|index| self.records.get(*index))
                .collect();
        }
        self.full_or_postscript_index
            .get(&name)
            .map_or_else(Vec::new, |indices| {
                indices
                    .iter()
                    .filter_map(|index| self.records.get(*index))
                    .collect()
            })
    }

    fn coverage(&self, record: &FaceRecord, chars: &BTreeSet<char>) -> Option<Coverage> {
        let charset = self.char_set(record)?;
        Some(Coverage::from_charset(&charset, chars))
    }

    fn char_set(&self, record: &FaceRecord) -> Option<Rc<CharSet>> {
        if let Some(cached) = self.char_sets.borrow().get(&record.id) {
            return cached.clone();
        }
        let charset = self
            .database
            .with_face_data(record.id, |data, face_index| {
                let face = ttf_parser::Face::parse(data, face_index).ok()?;
                Some(Rc::new(CharSet::from_face(&face)))
            })
            .flatten();
        let _ = self
            .char_sets
            .borrow_mut()
            .insert(record.id, charset.clone());
        charset
    }

    fn default_indices(&self) -> Vec<usize> {
        if let Some(cached) = self.default_cache.borrow().as_ref() {
            return cached.clone();
        }
        let indices = self.compute_default_indices();
        let _ = self.default_cache.borrow_mut().insert(indices.clone());
        indices
    }

    fn compute_default_indices(&self) -> Vec<usize> {
        for name in default_family_names() {
            let key = name_key(name);
            if let Some(indices) = self.family_index.get(&key) {
                return indices.clone();
            }
        }
        let families = [Family::SansSerif];
        let query = Query {
            families: &families,
            weight: DbWeight::NORMAL,
            stretch: Stretch::Normal,
            style: DbStyle::Normal,
        };
        self.database
            .query(&query)
            .and_then(|id| self.records.iter().position(|record| record.id == id))
            .map_or_else(Vec::new, |index| vec![index])
    }

    fn default_candidates(&self) -> Vec<&FaceRecord> {
        self.default_indices()
            .iter()
            .filter_map(|index| self.records.get(*index))
            .collect()
    }

    fn matching_indices(&self, name: &str) -> Vec<usize> {
        let key = name_key(name);
        let mut indices = self.family_index.get(&key).cloned().unwrap_or_default();
        if let Some(full_or_postscript) = self.full_or_postscript_index.get(&key) {
            indices.extend(full_or_postscript.iter().copied());
        }
        indices.sort_unstable();
        indices.dedup();
        indices
    }

    fn family_face_covering_uncached(
        &self,
        family: &str,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        let style = StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        let mut best: Option<(&FaceRecord, u32)> = None;
        for index in self.matching_indices(family) {
            let Some(record) = self.records.get(index) else {
                continue;
            };
            if !self.record_covers(record, character) {
                continue;
            }
            let score = matching::attribute_similarity(record.attributes(), style);
            if best.is_none_or(|(_, current)| score < current) {
                best = Some((record, score));
            }
        }
        best.map(|(record, _)| record.face())
    }

    fn default_face_covering_uncached(
        &self,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        let style = StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        self.default_candidates()
            .into_iter()
            .filter(|record| self.record_covers(record, character))
            .min_by_key(|record| matching::attribute_similarity(record.attributes(), style))
            .map(FaceRecord::face)
    }

    fn default_face(&self, request: &StyleFontRequest) -> Option<FontFace> {
        let style = StyleAttributes {
            bold: request.bold,
            italic: request.italic,
        };
        self.default_candidates()
            .into_iter()
            .min_by_key(|record| matching::attribute_similarity(record.attributes(), style))
            .map(FaceRecord::face)
    }

    fn fallback_result(&self, request: &StyleFontRequest) -> LookupResult {
        let requested = request.chars.len();
        let coverage = Coverage {
            requested,
            missing: request.chars.iter().copied().collect(),
        };
        let Some(face) = self.default_face(request) else {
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
        let covered = self.coverage_for_face(&face, &request.chars);
        let (status, reason) = if covered.is_some_and(|coverage| coverage.is_complete()) {
            (
                LookupStatus::Fallback,
                format!("未安装，替换为 {}", face.family),
            )
        } else {
            (
                LookupStatus::Fallback,
                format!("未安装，使用默认字体 {}；部分字符需逐字回退", face.family),
            )
        };
        LookupResult {
            style: request.clone(),
            status,
            face,
            fallback: None,
            glyph_plan: GlyphPlan::default(),
            reason,
            coverage,
        }
    }

    fn coverage_for_face(&self, face: &FontFace, chars: &BTreeSet<char>) -> Option<Coverage> {
        let record = self.record_for_face(face)?;
        self.coverage(record, chars)
    }

    fn record_for_face(&self, face: &FontFace) -> Option<&FaceRecord> {
        if let Some(path) = face.path.as_ref() {
            return self
                .record_by_file
                .get(&(path.clone(), face.face_index))
                .and_then(|index| self.records.get(*index));
        }
        let postscript_name = face.postscript_name.to_ascii_lowercase();
        self.record_by_postscript
            .get(&postscript_name)
            .and_then(|index| self.records.get(*index))
    }

    fn record_covers(&self, record: &FaceRecord, character: char) -> bool {
        self.char_set(record)
            .is_some_and(|charset| charset.contains(character))
    }
}

impl GlyphResolver for SystemFontProvider {
    fn covers(&self, face: &FontFace, character: char) -> bool {
        self.record_for_face(face)
            .is_some_and(|record| self.record_covers(record, character))
    }

    fn family_face_covering(
        &self,
        family: &str,
        request: &StyleFontRequest,
        character: char,
    ) -> Option<FontFace> {
        let key = (family.to_owned(), request.bold, request.italic, character);
        if let Some(cached) = self.family_cover_cache.borrow().get(&key) {
            return cached.clone();
        }
        let face = self.family_face_covering_uncached(family, request, character);
        let _ = self
            .family_cover_cache
            .borrow_mut()
            .insert(key, face.clone());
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
        let candidates = script_fallback_families(script::classify(character));
        let family = candidates.iter().find_map(|family| {
            self.family_face_covering(family, &generic_request(), character)
                .map(|_| (*family).to_owned())
        });
        let _ = self
            .fallback_family_cache
            .borrow_mut()
            .insert(character, family.clone());
        family
    }
}

const fn generic_request() -> StyleFontRequest {
    StyleFontRequest::new(String::new(), String::new(), false, false, 1)
}

const fn default_family_names() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &["Arial", "sans-serif"]
    }
    #[cfg(not(target_os = "windows"))]
    {
        &["sans-serif"]
    }
}

const fn script_fallback_families(script: Script) -> &'static [&'static str] {
    match script {
        Script::Han => &[
            "Microsoft YaHei",
            "SimSun",
            "Microsoft JhengHei",
            "Noto Sans CJK SC",
            "Noto Serif CJK SC",
            "Source Han Sans SC",
            "PingFang SC",
            "MS Gothic",
        ],
        Script::Kana => &[
            "Yu Gothic",
            "Meiryo",
            "MS Gothic",
            "Hiragino Sans",
            "Noto Sans CJK JP",
        ],
        Script::Hangul => &["Malgun Gothic", "Noto Sans CJK KR", "Apple SD Gothic Neo"],
        Script::Greek | Script::Cyrillic | Script::Latin => &["Arial", "Segoe UI", "Noto Sans"],
        Script::Symbols => &[
            "Segoe UI Emoji",
            "Segoe UI Symbol",
            "Apple Color Emoji",
            "Noto Color Emoji",
            "Noto Sans Symbols 2",
        ],
    }
}

fn record_from_face(database: &Database, face: &fontdb::FaceInfo) -> Option<FaceRecord> {
    let family = face.families.first()?.0.clone();
    let families = face
        .families
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>();
    let path = match &face.source {
        Source::File(path) | Source::SharedFile(path, _) => Some(path.clone()),
        Source::Binary(_) => None,
    };
    let (full_names, is_postscript) = database
        .with_face_data(face.id, |data, face_index| {
            let parsed = ttf_parser::Face::parse(data, face_index).ok()?;
            let mut full_names: Vec<String> = Vec::new();
            for name in parsed.names() {
                if name.name_id == ttf_parser::name_id::FULL_NAME
                    && name.is_unicode()
                    && let Some(value) = name.to_string()
                    && !value.is_empty()
                    && !full_names.iter().any(|seen| seen == &value)
                {
                    full_names.push(value);
                }
            }
            let is_postscript = parsed.tables().cff.is_some() || parsed.tables().cff2.is_some();
            Some((full_names, is_postscript))
        })
        .flatten()
        .unwrap_or_default();
    Some(FaceRecord {
        id: face.id,
        family,
        families,
        full_names,
        postscript_name: face.post_script_name.clone(),
        is_postscript,
        path,
        face_index: face.index,
        weight: face.weight.0,
        italic: matches!(face.style, DbStyle::Italic | DbStyle::Oblique),
    })
}

fn build_name_index(
    records: &[FaceRecord],
) -> (HashMap<String, Vec<usize>>, HashMap<String, Vec<usize>>) {
    let mut families = HashMap::new();
    let mut full_or_postscript = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        for family in &record.families {
            push_index_name(&mut families, family, index);
        }
        for full_name in &record.full_names {
            push_index_name(&mut full_or_postscript, full_name, index);
        }
        if record.is_postscript {
            push_index_name(&mut full_or_postscript, &record.postscript_name, index);
        }
    }
    (families, full_or_postscript)
}

fn name_key(name: &str) -> String {
    matching::without_vertical(name).to_ascii_lowercase()
}

fn push_index_name(map: &mut HashMap<String, Vec<usize>>, name: &str, index: usize) {
    if name.is_empty() {
        return;
    }
    let key = name_key(name);
    let slot = map.entry(key).or_default();
    if slot.last().copied() != Some(index) {
        slot.push(index);
    }
}

fn build_face_index(
    records: &[FaceRecord],
) -> (HashMap<(PathBuf, u32), usize>, HashMap<String, usize>) {
    let mut by_file = HashMap::new();
    let mut by_postscript = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        if let Some(path) = record.path.as_ref() {
            let _ = by_file
                .entry((path.clone(), record.face_index))
                .or_insert(index);
        }
        if !record.postscript_name.is_empty() {
            let _ = by_postscript
                .entry(record.postscript_name.to_ascii_lowercase())
                .or_insert(index);
        }
    }
    (by_file, by_postscript)
}

pub(crate) const fn requested_weight(request: &StyleFontRequest) -> u16 {
    matching::requested_weight(request.bold)
}

/// The narrow interface the UI and future platform providers share.
pub trait FontProvider {
    /// Provider label.
    fn name(&self) -> &'static str;
    /// Resolves one style request.
    fn lookup(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult;
}

impl FontProvider for SystemFontProvider {
    fn name(&self) -> &'static str {
        "系统字体（fontdb）"
    }

    fn lookup(&self, request: &StyleFontRequest, embedded: &[EmbeddedFont]) -> LookupResult {
        Self::lookup(self, request, embedded)
    }
}

/// Analyzes every style in a document with the given provider.
#[must_use]
pub fn analyze_doc(provider: &dyn FontProvider, doc: &SubtitleDoc) -> Vec<LookupResult> {
    doc.styles
        .iter()
        .map(|style| provider.lookup(style, &doc.embedded_fonts))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Coverage, FontFace, FontProvider, LookupResult, LookupStatus};
    use crate::core::model::{EmbeddedFont, StyleFontRequest};

    struct FakeProvider;

    impl FontProvider for FakeProvider {
        fn name(&self) -> &'static str {
            "fake"
        }

        fn lookup(&self, request: &StyleFontRequest, _embedded: &[EmbeddedFont]) -> LookupResult {
            LookupResult {
                style: request.clone(),
                status: LookupStatus::Installed,
                face: FontFace {
                    family: request.family.clone(),
                    subfamily: "Regular".to_owned(),
                    full_name: request.family.clone(),
                    postscript_name: String::new(),
                    path: None,
                    face_index: 0,
                    weight: 400,
                    italic: false,
                    source: super::FontSource::System,
                },
                fallback: None,
                glyph_plan: crate::core::fallback::GlyphPlan::default(),
                reason: "test".to_owned(),
                coverage: Coverage::complete(request.chars.len()),
            }
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn embedded_missing_glyph_gets_a_system_fallback_plan() {
        let Ok(provider) = super::SystemFontProvider::load() else {
            return;
        };
        let embedded = EmbeddedFont::with_data(
            "ASSF Embedded Test".to_owned(),
            include_bytes!("../../tests/fixtures/embedded_font.ttf").to_vec(),
        );
        let request = StyleFontRequest {
            style_name: "Default".to_owned(),
            family: "ASSF Embedded Test".to_owned(),
            bold: false,
            italic: false,
            encoding: 1,
            usage: 1,
            chars: BTreeSet::from(['A', '中']),
            char_order: vec!['A', '中'],
            sample: String::new(),
        };
        let result = provider.lookup(&request, &[embedded]);
        assert_eq!(result.status, LookupStatus::Embedded);
        assert!(result.coverage.missing.contains(&'中'));
        assert_ne!(result.glyph_plan.fallbacks, Vec::new());
    }

    #[test]
    fn coverage_reports_completeness() {
        let coverage = Coverage {
            requested: 2,
            missing: vec!['b'],
        };
        assert!(!coverage.is_complete());
        assert_eq!(coverage.missing_count(), 1);
    }

    #[test]
    fn analyze_uses_the_provider_for_each_style() {
        let doc = crate::core::model::SubtitleDoc {
            path: std::path::PathBuf::from("demo.ass"),
            file_name: "demo.ass".to_owned(),
            styles: vec![StyleFontRequest {
                style_name: "Default".to_owned(),
                family: "Arial".to_owned(),
                bold: false,
                italic: false,
                encoding: 1,
                usage: 1,
                chars: BTreeSet::new(),
                char_order: Vec::new(),
                sample: String::new(),
            }],
            dialogue_count: 1,
            embedded_fonts: Vec::new(),
            source_encoding: crate::core::model::SourceEncoding::UTF_8,
        };
        let results = super::analyze_doc(&FakeProvider, &doc);
        assert_eq!(results.len(), 1);
        assert_eq!(
            results.first().map(|result| result.status),
            Some(LookupStatus::Installed)
        );
    }
}
