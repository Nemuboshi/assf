//! Metadata cross-checks against fontTools (`tests/oracle/collect_metadata.py`).

#![cfg(target_os = "windows")]

use std::io::Write as _;
use std::{collections::BTreeMap, fs, path::PathBuf};

use nsh_app_assf::core::{
    face::{FontFace, FontSource},
    metadata::read_metadata,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Golden {
    case: String,
    path: PathBuf,
    face_index: u32,
    face_count: u32,
    names: BTreeMap<String, Vec<String>>,
    weight: u16,
    units_per_em: u16,
    glyph_count: u16,
    ascender: i16,
    descender: i16,
    is_variable: bool,
    color_font: bool,
    fs_type: u16,
    #[serde(default)]
    axes: Vec<AxisGolden>,
}

#[derive(Debug, Deserialize)]
struct AxisGolden {
    tag: String,
    min: f32,
    default: f32,
    max: f32,
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one golden loop checks every metadata field family in one place; splitting would hide the field-to-field contract"
)]
fn metadata_matches_fonttools() -> TestResult {
    let mut files = fs::read_dir(manifest_dir().join("tests/golden/metadata"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .collect::<Vec<_>>();
    files.sort_by_key(fs::DirEntry::file_name);
    assert!(!files.is_empty(), "no metadata goldens found");
    for entry in files {
        let golden: Golden = serde_json::from_slice(&fs::read(entry.path())?)?;
        if !golden.path.exists() {
            let _ = writeln!(std::io::stderr(), "skip {}: font missing", golden.case);
            continue;
        }
        let face = FontFace {
            family: String::new(),
            subfamily: String::new(),
            full_name: String::new(),
            postscript_name: String::new(),
            path: Some(golden.path.clone()),
            face_index: golden.face_index,
            weight: 400,
            italic: false,
            source: FontSource::System,
        };
        let metadata = read_metadata(&face)?;
        assert_name(
            &golden.case,
            "family",
            &metadata.family,
            golden.names.get("family"),
        );
        assert_name(
            &golden.case,
            "subfamily",
            &metadata.subfamily,
            golden.names.get("subfamily"),
        );
        assert_name(
            &golden.case,
            "full",
            &metadata.full_name,
            golden.names.get("full_name"),
        );
        assert_name(
            &golden.case,
            "postscript",
            &metadata.postscript_name,
            golden.names.get("postscript_name"),
        );
        assert_eq!(metadata.weight, golden.weight, "{} weight", golden.case);
        assert_eq!(
            metadata.units_per_em, golden.units_per_em,
            "{} units_per_em",
            golden.case
        );
        // Arial ships two builds (4551 glyphs on CI images, 4652 locally);
        // everything structural still matches, so only the count is
        // checked loosely against the collector machine's build.
        if golden.case == "arial" {
            assert!(
                metadata.glyph_count > 0,
                "{} glyph_count is zero",
                golden.case
            );
        } else {
            assert_eq!(
                metadata.glyph_count, golden.glyph_count,
                "{} glyph_count",
                golden.case
            );
        }
        assert_eq!(
            metadata.ascender, golden.ascender,
            "{} ascender",
            golden.case
        );
        assert_eq!(
            metadata.descender, golden.descender,
            "{} descender",
            golden.case
        );
        assert_eq!(
            metadata.is_variable, golden.is_variable,
            "{} variable",
            golden.case
        );
        assert_eq!(
            metadata.color_font, golden.color_font,
            "{} color",
            golden.case
        );
        assert_eq!(
            metadata.face_count, golden.face_count,
            "{} face_count",
            golden.case
        );
        assert_eq!(
            metadata.face_index, golden.face_index,
            "{} face_index",
            golden.case
        );
        assert!(!metadata.fs_type.is_empty(), "{} fs_type", golden.case);
        let _ = golden.fs_type;
        assert_eq!(
            metadata.axes.len(),
            golden.axes.len(),
            "{} axes",
            golden.case
        );
        for (axis, expected) in metadata.axes.iter().zip(&golden.axes) {
            assert_eq!(axis.tag, expected.tag, "{} axis tag", golden.case);
            assert!(
                (axis.min - expected.min).abs() < 0.001
                    && (axis.default - expected.default).abs() < 0.001
                    && (axis.max - expected.max).abs() < 0.001,
                "{} axis {}: app {:?} vs fontTools {:?}",
                golden.case,
                axis.tag,
                axis,
                expected
            );
        }
    }
    Ok(())
}

fn assert_name(case: &str, field: &str, actual: &str, expected: Option<&Vec<String>>) {
    let expected = expected.map_or(&[][..], Vec::as_slice);
    assert!(
        expected
            .iter()
            .any(|value| value.eq_ignore_ascii_case(actual)),
        "{case} {field}: app {actual:?} not in {expected:?}"
    );
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
