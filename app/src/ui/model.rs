//! UI-facing rows: single-document and aggregate views, filters, counts and
//! the “used in which subtitle” list.

use std::{collections::BTreeSet, path::PathBuf};

use crate::core::{
    face::{Coverage, FontFace},
    font::{LookupResult, LookupStatus},
    model::{StyleFontRequest, SubtitleDoc},
};

/// A parsed document and its resolved rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedDoc {
    /// Parsed subtitle.
    pub doc: SubtitleDoc,
    /// One result per style, in style order.
    pub results: Vec<LookupResult>,
}

impl LoadedDoc {
    /// Creates a loaded document.
    #[must_use]
    pub const fn new(doc: SubtitleDoc, results: Vec<LookupResult>) -> Self {
        Self { doc, results }
    }
}

/// Which rows the main table shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Every row.
    All,
    /// Installed and fully covered.
    Installed,
    /// Name aliases.
    Alias,
    /// Fallback or missing.
    Fallback,
    /// Missing glyphs.
    Glyph,
    /// Embedded in the subtitle.
    Embedded,
}

impl Filter {
    /// All filters in display order.
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Installed,
        Self::Alias,
        Self::Fallback,
        Self::Glyph,
        Self::Embedded,
    ];

    /// Chinese label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Installed => "已安装",
            Self::Alias => "别名",
            Self::Fallback => "未安装",
            Self::Glyph => "缺字",
            Self::Embedded => "字幕内嵌",
        }
    }

    /// Whether a status belongs to this filter.
    #[must_use]
    pub const fn matches(self, status: LookupStatus) -> bool {
        match self {
            Self::All => true,
            Self::Installed => matches!(status, LookupStatus::Installed),
            Self::Alias => matches!(status, LookupStatus::Alias),
            Self::Fallback => matches!(status, LookupStatus::Fallback | LookupStatus::Missing),
            Self::Glyph => matches!(status, LookupStatus::Glyph),
            Self::Embedded => matches!(status, LookupStatus::Embedded),
        }
    }
}

/// Counts shown beside the filter labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// Every row.
    pub all: usize,
    /// Installed rows.
    pub installed: usize,
    /// Alias rows.
    pub alias: usize,
    /// Fallback and missing rows.
    pub fallback: usize,
    /// Glyph rows.
    pub glyph: usize,
    /// Embedded rows.
    pub embedded: usize,
}

impl Counts {
    /// Counts every row once.
    #[must_use]
    pub fn from_rows(rows: &[TableRow]) -> Self {
        let mut counts = Self::default();
        for row in rows {
            counts.all = counts.all.saturating_add(1);
            match row.status {
                LookupStatus::Installed => {
                    counts.installed = counts.installed.saturating_add(1);
                }
                LookupStatus::Alias => {
                    counts.alias = counts.alias.saturating_add(1);
                }
                LookupStatus::Fallback | LookupStatus::Missing => {
                    counts.fallback = counts.fallback.saturating_add(1);
                }
                LookupStatus::Glyph => {
                    counts.glyph = counts.glyph.saturating_add(1);
                }
                LookupStatus::Embedded => {
                    counts.embedded = counts.embedded.saturating_add(1);
                }
            }
        }
        counts
    }

    /// Number shown for a filter.
    #[must_use]
    pub const fn for_filter(self, filter: Filter) -> usize {
        match filter {
            Filter::All => self.all,
            Filter::Installed => self.installed,
            Filter::Alias => self.alias,
            Filter::Fallback => self.fallback,
            Filter::Glyph => self.glyph,
            Filter::Embedded => self.embedded,
        }
    }
}

/// One row rendered in the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    /// Stable key for `each` and selection.
    pub key: String,
    /// Requested family.
    pub family: String,
    /// The original style request that produced this row.
    pub request: StyleFontRequest,
    /// The characters the style's dialogue text uses.
    pub chars: BTreeSet<char>,
    /// Style name, flags and encoding.
    pub meta: String,
    /// Resolved face.
    pub face: FontFace,
    /// Combined status.
    pub status: LookupStatus,
    /// One-line reason.
    pub reason: String,
    /// Resolved file name.
    pub file_name: String,
    /// Resolved directory.
    pub dir: String,
    /// Full path, when there is one.
    pub path: Option<PathBuf>,
    /// Subtitle files where this row is used.
    pub used: Vec<String>,
    /// Dialogue usage sum.
    pub usage: usize,
    /// Requested characters and missing characters.
    pub coverage: Coverage,
    /// Faces libass would append for missing glyphs.
    pub glyph_fallbacks: Vec<crate::core::fallback::GlyphFallback>,
    /// Characters no face covers before the ten-face limit.
    pub unresolved: Vec<char>,
    /// Owning document index (first document for aggregate rows).
    pub doc_index: usize,
    /// Owning style index (first document for aggregate rows).
    pub style_index: usize,
}

impl TableRow {
    /// Number of subtitle files where the row is used.
    #[must_use]
    pub const fn used_count(&self) -> usize {
        self.used.len()
    }

    /// Tooltip text listing the subtitle files.
    #[must_use]
    pub fn used_tooltip(&self) -> String {
        self.used.join("\n")
    }
}

/// Rows plus counts for the current mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableModel {
    /// Rows after the current filter and search.
    pub rows: Vec<TableRow>,
    /// Every row before the filter and search; the selection resolves here so
    /// a search with no hits does not clear the inspector.
    pub all_rows: Vec<TableRow>,
    /// Counts before the current filter and search.
    pub counts: Counts,
}

/// Builds the table model for the active mode and filter.
#[must_use]
pub fn build_table(
    docs: &[LoadedDoc],
    active: Option<usize>,
    aggregate: bool,
    filter: Filter,
    query: &str,
) -> TableModel {
    let all_rows = if aggregate && docs.len() > 1 {
        aggregate_rows(docs)
    } else {
        single_rows(docs, active)
    };
    let counts = Counts::from_rows(&all_rows);
    let all_rows_copy = all_rows.clone();
    let needle = query.trim().to_lowercase();
    let mut rows = all_rows
        .into_iter()
        .filter(|row| filter.matches(row.status))
        .filter(|row| {
            if needle.is_empty() {
                return true;
            }
            let hay = [
                row.family.as_str(),
                row.meta.as_str(),
                row.file_name.as_str(),
                row.dir.as_str(),
                &row.used.join(" "),
            ]
            .join(" ")
            .to_lowercase();
            hay.contains(&needle)
        })
        .collect::<Vec<_>>();
    rows.sort_by(|left, right| {
        right
            .usage
            .cmp(&left.usage)
            .then_with(|| left.family.cmp(&right.family))
            .then_with(|| left.key.cmp(&right.key))
    });
    TableModel {
        rows,
        all_rows: all_rows_copy,
        counts,
    }
}

fn single_rows(docs: &[LoadedDoc], active: Option<usize>) -> Vec<TableRow> {
    let Some(document_index) = active else {
        return Vec::new();
    };
    let Some(loaded) = docs.get(document_index) else {
        return Vec::new();
    };
    loaded
        .results
        .iter()
        .enumerate()
        .map(|(style_index, result)| {
            TableRow::from_result(
                result,
                document_index,
                style_index,
                vec![loaded.doc.file_name.clone()],
            )
        })
        .collect()
}

fn aggregate_rows(docs: &[LoadedDoc]) -> Vec<TableRow> {
    let mut rows: Vec<TableRow> = Vec::new();
    for (document_index, loaded) in docs.iter().enumerate() {
        for (style_index, result) in loaded.results.iter().enumerate() {
            let key = format!("agg:{}", style_key(&result.style));
            if let Some(row) = rows.iter_mut().find(|row| row.key == key) {
                row.usage = row.usage.saturating_add(result.style.usage);
                if !row.used.contains(&loaded.doc.file_name) {
                    row.used.push(loaded.doc.file_name.clone());
                }
                row.chars.extend(result.style.chars.iter().copied());
                if result.status.priority() < row.status.priority() {
                    row.status = result.status;
                    row.face.clone_from(&result.face);
                    row.reason.clone_from(&result.reason);
                    row.file_name = result
                        .face
                        .path
                        .as_ref()
                        .map_or_else(|| result.face.display_path(), |path| file_name(path));
                    row.dir = result
                        .face
                        .path
                        .as_ref()
                        .map_or_else(String::new, |path| dir_name(path));
                    row.path.clone_from(&result.face.path);
                    row.coverage.clone_from(&result.coverage);
                    row.glyph_fallbacks.clone_from(&result.glyph_plan.fallbacks);
                    row.unresolved.clone_from(&result.glyph_plan.unresolved);
                    row.family.clone_from(&result.style.family);
                    row.meta = style_meta(&result.style);
                    row.doc_index = document_index;
                    row.style_index = style_index;
                }
            } else {
                let mut row = TableRow::from_result(
                    result,
                    document_index,
                    style_index,
                    vec![loaded.doc.file_name.clone()],
                );
                row.key = key;
                rows.push(row);
            }
        }
    }
    rows
}

fn style_key(style: &StyleFontRequest) -> String {
    format!(
        "{}|{}|{}|{}|{}",
        style.family,
        style.style_name,
        style.encoding,
        u8::from(style.bold),
        u8::from(style.italic)
    )
}

fn style_meta(style: &StyleFontRequest) -> String {
    let flags = if style.bold && style.italic {
        "粗斜体"
    } else if style.bold {
        "粗体"
    } else if style.italic {
        "斜体"
    } else {
        "常规"
    };
    let encoding = if style.encoding < 0 {
        "自动".to_owned()
    } else {
        style.encoding.to_string()
    };
    format!("{} · {flags} · 编码 {encoding}", style.style_name)
}

impl TableRow {
    fn from_result(
        result: &LookupResult,
        doc_index: usize,
        style_index: usize,
        used: Vec<String>,
    ) -> Self {
        let face = &result.face;
        Self {
            key: format!("doc:{doc_index}:style:{style_index}"),
            family: result.style.family.clone(),
            request: result.style.clone(),
            chars: result.style.chars.clone(),
            meta: style_meta(&result.style),
            face: face.clone(),
            status: result.status,
            reason: result.reason.clone(),
            file_name: face
                .path
                .as_ref()
                .map_or_else(|| face.display_path(), |path| file_name(path)),
            dir: face
                .path
                .as_ref()
                .map_or_else(String::new, |path| dir_name(path)),
            path: face.path.clone(),
            used,
            usage: result.style.usage,
            coverage: result.coverage.clone(),
            glyph_fallbacks: result.glyph_plan.fallbacks.clone(),
            unresolved: result.glyph_plan.unresolved.clone(),
            doc_index,
            style_index,
        }
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(std::ffi::OsStr::to_str)
        .map_or_else(|| path.display().to_string(), ToOwned::to_owned)
}

fn dir_name(path: &std::path::Path) -> String {
    path.parent()
        .map_or_else(String::new, |parent| parent.display().to_string())
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, path::PathBuf};

    use crate::core::{
        face::{Coverage, FontFace, FontSource},
        font::{LookupResult, LookupStatus},
        model::{SourceEncoding, StyleFontRequest, SubtitleDoc},
    };

    use super::{Counts, Filter, LoadedDoc, build_table};

    fn style(name: &str, family: &str, usage: usize) -> StyleFontRequest {
        StyleFontRequest {
            style_name: name.to_owned(),
            family: family.to_owned(),
            bold: false,
            italic: false,
            encoding: 1,
            usage,
            chars: BTreeSet::new(),
            char_order: Vec::new(),
            sample: String::new(),
        }
    }

    fn result(style: &StyleFontRequest, status: LookupStatus) -> LookupResult {
        LookupResult {
            style: style.clone(),
            status,
            face: FontFace {
                family: style.family.clone(),
                subfamily: "Regular".to_owned(),
                full_name: style.family.clone(),
                postscript_name: String::new(),
                path: Some(PathBuf::from("/fonts/demo.ttf")),
                face_index: 0,
                weight: 400,
                italic: false,
                source: FontSource::System,
            },
            fallback: None,
            glyph_plan: crate::core::fallback::GlyphPlan::default(),
            reason: status.label().to_owned(),
            coverage: Coverage::complete(style.chars.len()),
        }
    }

    fn doc(name: &str, styles: Vec<StyleFontRequest>) -> LoadedDoc {
        let results = styles
            .iter()
            .map(|style| result(style, LookupStatus::Installed))
            .collect();
        LoadedDoc::new(
            SubtitleDoc {
                path: PathBuf::from(name),
                file_name: name.to_owned(),
                styles,
                dialogue_count: 1,
                embedded_fonts: Vec::new(),
                source_encoding: SourceEncoding::UTF_8,
            },
            results,
        )
    }

    #[test]
    fn single_mode_uses_active_document() {
        let docs = vec![doc("a.ass", vec![style("Default", "Arial", 2)])];
        let table = build_table(&docs, Some(0), false, Filter::All, "");
        assert_eq!(table.rows.len(), 1);
        assert_eq!(table.counts.installed, 1);
    }

    #[test]
    fn aggregate_groups_and_counts_used_files() {
        let docs = vec![
            doc("a.ass", vec![style("Default", "Arial", 2)]),
            doc("b.ass", vec![style("Default", "Arial", 1)]),
        ];
        let table = build_table(&docs, Some(0), true, Filter::All, "b.ass");
        assert_eq!(table.rows.len(), 1);
        assert_eq!(table.rows.first().map(super::TableRow::used_count), Some(2));
        assert_eq!(table.rows.first().map(|row| row.usage), Some(3));
    }

    #[test]
    fn counts_follow_statuses() {
        let table = Counts {
            all: 4,
            installed: 1,
            alias: 1,
            fallback: 1,
            glyph: 1,
            embedded: 0,
        };
        assert_eq!(table.for_filter(Filter::Glyph), 1);
        assert_eq!(table.for_filter(Filter::Embedded), 0);
    }
}
