//! Metadata read directly from the selected font file with `ttf-parser`.

use std::path::PathBuf;

use thiserror::Error;
use ttf_parser::{Face, Permissions, name_id};

use crate::core::face::FontFace;

/// One variation axis from a variable font.
#[derive(Debug, Clone, PartialEq)]
pub struct FontAxis {
    /// Four-byte axis tag (`wght`, `wdth`, …).
    pub tag: String,
    /// Localized axis name when the font provides one.
    pub name: String,
    /// Minimum value.
    pub min: f32,
    /// Default value.
    pub default: f32,
    /// Maximum value.
    pub max: f32,
}

/// Full metadata for one face in a font file.
#[derive(Debug, Clone, PartialEq)]
pub struct FontMetadata {
    /// Family name.
    pub family: String,
    /// Subfamily name.
    pub subfamily: String,
    /// Full name.
    pub full_name: String,
    /// PostScript name.
    pub postscript_name: String,
    /// OS/2 weight class (100–900).
    pub weight: u16,
    /// Whether the face is a variable font (`fvar`).
    pub is_variable: bool,
    /// Variation axes, in `fvar` order.
    pub axes: Vec<FontAxis>,
    /// Whether the face carries color outlines (`COLR`/`CPAL`).
    pub color_font: bool,
    /// Writing systems the face has glyphs for, as Chinese labels.
    pub scripts: Vec<String>,
    /// Version string from the name table.
    pub version: String,
    /// Designer.
    pub designer: String,
    /// Manufacturer.
    pub manufacturer: String,
    /// Copyright notice.
    pub copyright: String,
    /// License description.
    pub license: String,
    /// OS/2 embedding permission.
    pub fs_type: String,
    /// Outline format.
    pub format: String,
    /// Number of glyphs.
    pub glyph_count: u16,
    /// Units per em.
    pub units_per_em: u16,
    /// Ascender.
    pub ascender: i16,
    /// Descender.
    pub descender: i16,
    /// Face index in the file.
    pub face_index: u32,
    /// Number of faces in the file.
    pub face_count: u32,
}

/// Failure reading a face's metadata.
#[derive(Debug, Error)]
pub enum MetadataError {
    /// Embedded or virtual faces have no file to parse.
    #[error("embedded or missing face has no font file")]
    NoFile,
    /// The font file could not be read.
    #[error("cannot read {path}: {source}")]
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// The font data could not be parsed.
    #[error("cannot parse font face: {0}")]
    Parse(String),
}

/// Reads metadata for a resolved system face.
///
/// # Errors
///
/// Returns [`MetadataError`] for missing files or invalid font data.
pub fn read_metadata(face: &FontFace) -> Result<FontMetadata, MetadataError> {
    let path = face.path.as_ref().ok_or(MetadataError::NoFile)?;
    let bytes = std::fs::read(path).map_err(|source| MetadataError::Io {
        path: path.clone(),
        source,
    })?;
    let parsed = Face::parse(&bytes, face.face_index)
        .map_err(|error| MetadataError::Parse(error.to_string()))?;
    let name = |id: u16| {
        parsed
            .names()
            .into_iter()
            .find(|entry| entry.name_id == id && entry.is_unicode())
            .and_then(|entry| entry.to_string())
            .unwrap_or_default()
    };
    let face_count = ttf_parser::fonts_in_collection(&bytes).unwrap_or(1);
    let is_variable = parsed.is_variable();
    let axes = parsed.tables().fvar.map_or_else(Vec::new, |fvar| {
        fvar.axes
            .into_iter()
            .map(|axis| FontAxis {
                tag: axis.tag.to_string(),
                name: if axis.name_id == 0 {
                    String::new()
                } else {
                    name(axis.name_id)
                },
                min: axis.min_value,
                default: axis.def_value,
                max: axis.max_value,
            })
            .collect()
    });
    let color_font = parsed.tables().colr.is_some();
    let weight = parsed.weight().to_number();
    let scripts = detect_scripts(&parsed);
    let fs_type = parsed
        .tables()
        .os2
        .and_then(|os2| os2.permissions())
        .map_or_else(|| "未知".to_owned(), permission_label);
    let format = if parsed.tables().glyf.is_some() {
        "TrueType"
    } else if parsed.tables().cff.is_some() {
        "CFF"
    } else if parsed.tables().cff2.is_some() {
        "CFF2"
    } else {
        "未知"
    };
    Ok(FontMetadata {
        family: name(name_id::FAMILY),
        subfamily: name(name_id::SUBFAMILY),
        full_name: name(name_id::FULL_NAME),
        postscript_name: name(name_id::POST_SCRIPT_NAME),
        weight,
        is_variable,
        axes,
        color_font,
        scripts,
        version: name(name_id::VERSION),
        designer: name(name_id::DESIGNER),
        manufacturer: name(name_id::MANUFACTURER),
        copyright: name(name_id::COPYRIGHT_NOTICE),
        license: name(name_id::LICENSE),
        fs_type,
        format: format.to_owned(),
        glyph_count: parsed.number_of_glyphs(),
        units_per_em: parsed.units_per_em(),
        ascender: parsed.ascender(),
        descender: parsed.descender(),
        face_index: face.face_index,
        face_count,
    })
}

fn permission_label(permission: Permissions) -> String {
    let label = match permission {
        Permissions::Installable => "可安装",
        Permissions::Restricted => "受限",
        Permissions::PreviewAndPrint => "仅预览/打印",
        Permissions::Editable => "可编辑",
    };
    label.to_owned()
}

/// One representative character per writing system, paired with its label.
const SCRIPT_SAMPLES: [(char, &str); 7] = [
    ('A', "拉丁字母"),
    ('永', "汉字"),
    ('あ', "日文假名"),
    ('ア', "日文假名"),
    ('가', "韩文"),
    ('Ω', "希腊字母"),
    ('Ж', "西里尔字母"),
];

fn detect_scripts(face: &Face<'_>) -> Vec<String> {
    let mut scripts: Vec<String> = Vec::new();
    for (sample, label) in SCRIPT_SAMPLES {
        if face.glyph_index(sample).is_some() && !scripts.iter().any(|seen| seen == label) {
            scripts.push(label.to_owned());
        }
    }
    scripts
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{MetadataError, permission_label, read_metadata};
    use crate::core::face::FontFace;
    use crate::core::model::StyleFontRequest;
    use ttf_parser::Permissions;

    #[test]
    fn missing_faces_have_no_metadata() {
        let request = StyleFontRequest {
            style_name: "Default".to_owned(),
            family: "Missing".to_owned(),
            bold: false,
            italic: false,
            encoding: 1,
            usage: 0,
            chars: BTreeSet::new(),
            char_order: Vec::new(),
            sample: String::new(),
        };
        let face = FontFace::missing(&request);
        assert!(matches!(read_metadata(&face), Err(MetadataError::NoFile)));
    }

    #[test]
    fn permissions_have_labels() {
        assert_eq!(permission_label(Permissions::Installable), "可安装");
        assert_eq!(permission_label(Permissions::Restricted), "受限");
    }
}
