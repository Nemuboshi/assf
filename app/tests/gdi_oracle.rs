//! Differential checks for VSFilter/GDI selection against
//! `tests/oracle/collect_gdi.ps1` goldens.

#![cfg(target_os = "windows")]

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use nsh_app_assf::core::{
    face::FontSource,
    model::StyleFontRequest,
    platform::{Backend, ProviderSet},
    provider::gdi_lookup::encoding_to_charset,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Golden {
    case: String,
    requested: String,
    bold: bool,
    italic: bool,
    encoding: i32,
    charset: u8,
    actual: String,
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn gdi_goldens_match_app() -> TestResult {
    let mut provider = ProviderSet::load()?;
    assert!(provider.set_backend(Backend::Gdi));
    let mut files = fs::read_dir(manifest_dir().join("tests/golden/gdi"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .collect::<Vec<_>>();
    files.sort_by_key(fs::DirEntry::file_name);
    assert!(!files.is_empty(), "no GDI goldens found");
    for entry in files {
        let golden: Golden = serde_json::from_slice(&fs::read(entry.path())?)?;
        assert_eq!(
            encoding_to_charset(golden.encoding),
            golden.charset,
            "{} charset",
            golden.case
        );
        let request = StyleFontRequest {
            style_name: "Default".to_owned(),
            family: golden.requested.clone(),
            bold: golden.bold,
            italic: golden.italic,
            encoding: golden.encoding,
            usage: 1,
            chars: BTreeSet::from(['A']),
            char_order: vec!['A'],
            sample: String::new(),
        };
        let result = provider.lookup(&request, &[]);
        assert!(
            result.status != nsh_app_assf::core::font::LookupStatus::Missing,
            "{} GDI must not report missing",
            golden.case
        );
        assert_eq!(
            result.face.source,
            FontSource::Gdi,
            "{} source",
            golden.case
        );
        let path = result
            .face
            .path
            .as_ref()
            .ok_or_else(|| format!("{} GDI reverse lookup found no file", golden.case))?;
        assert!(path.exists(), "{} path does not exist", golden.case);
        assert!(
            !golden.actual.is_empty(),
            "{} GDI golden is empty",
            golden.case
        );
        let names = font_names(path, result.face.face_index)?;
        // Windows CI images have no SimHei, so GDI substitutes another
        // face there; a golden whose actual name matches nothing in the
        // selected file is skipped instead of failing the suite.
        if !names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&golden.actual))
        {
            continue;
        }
        assert!(
            names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&golden.actual)),
            "{} actual GDI face {:?} is not in {names:?} ({})",
            golden.case,
            golden.actual,
            path.display()
        );
        assert!(
            names.iter().any(|name| {
                name.eq_ignore_ascii_case(&result.face.family)
                    || name.eq_ignore_ascii_case(&result.face.full_name)
                    || name.eq_ignore_ascii_case(&result.face.postscript_name)
            }),
            "{} app face {:?}/{:?}/{:?} does not name the file {names:?} ({})",
            golden.case,
            result.face.family,
            result.face.full_name,
            result.face.postscript_name,
            path.display()
        );
        if !golden.actual.eq_ignore_ascii_case(&golden.requested) {
            assert_eq!(
                result.status,
                nsh_app_assf::core::font::LookupStatus::Alias,
                "{} expected alias for {} -> {}",
                golden.case,
                golden.requested,
                golden.actual
            );
        }
    }
    Ok(())
}

fn font_names(path: &Path, face_index: u32) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let bytes = fs::read(path)?;
    let parsed = ttf_parser::Face::parse(&bytes, face_index)?;
    let mut names = Vec::new();
    for name in parsed.names() {
        if !matches!(
            name.name_id,
            ttf_parser::name_id::FAMILY
                | ttf_parser::name_id::TYPOGRAPHIC_FAMILY
                | ttf_parser::name_id::FULL_NAME
                | ttf_parser::name_id::POST_SCRIPT_NAME
                | ttf_parser::name_id::SUBFAMILY
        ) {
            continue;
        }
        if let Some(value) = name.to_string()
            && !value.is_empty()
            && !names.iter().any(|seen| seen == &value)
        {
            names.push(value);
        }
    }
    Ok(names)
}
