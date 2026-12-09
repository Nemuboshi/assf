//! Cross-check DirectWrite with `fc-match` (independent matchers via
//! `tests/oracle/collect_fontconfig.ps1`).

#![cfg(target_os = "windows")]

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use nsh_app_assf::core::{
    font::LookupStatus,
    model::StyleFontRequest,
    platform::{Backend, ProviderSet},
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Entry {
    requested: String,
    file: String,
    index: u32,
    family: String,
    postscript: String,
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn directwrite_faces_agree_with_fc_match() -> TestResult {
    // Windows CI images carry Arial/Times/Courier/YaHei but not SimHei.
    // Only the guaranteed set is asserted here; a golden whose face is
    // absent on this machine is skipped instead of failing the suite.
    const GUARANTEED: [&str; 4] = [
        "Arial",
        "Times New Roman",
        "Courier New",
        "Microsoft YaHei UI",
    ];
    let entries: Vec<Entry> = serde_json::from_slice(&fs::read(
        manifest_dir().join("tests/golden/fontconfig/matches.json"),
    )?)?;
    assert!(!entries.is_empty(), "no fc-match goldens");
    let mut provider = ProviderSet::load()?;
    assert!(provider.set_backend(Backend::Platform));
    for entry in entries {
        let request = StyleFontRequest {
            style_name: "Default".to_owned(),
            family: entry.requested.clone(),
            bold: false,
            italic: false,
            encoding: 1,
            usage: 1,
            chars: BTreeSet::from(['A']),
            char_order: vec!['A'],
            sample: String::new(),
        };
        let result = provider.lookup(&request, &[]);
        if result.status != LookupStatus::Installed
            && !GUARANTEED.contains(&entry.requested.as_str())
        {
            continue;
        }
        assert_eq!(
            result.status,
            LookupStatus::Installed,
            "{} should be a direct family hit",
            entry.requested
        );
        let path = result
            .face
            .path
            .as_ref()
            .ok_or_else(|| format!("{} has no path", entry.requested))?;
        let app_file = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or_default()
            .to_lowercase();
        let fc_file = Path::new(&entry.file)
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or(&entry.file)
            .to_lowercase();
        assert_eq!(app_file, fc_file, "{} file", entry.requested);
        assert_eq!(
            result.face.face_index, entry.index,
            "{} face index",
            entry.requested
        );
        assert!(
            entry
                .family
                .split(',')
                .any(|name| name.trim().eq_ignore_ascii_case(&result.face.family)),
            "{} family {:?} not in fc-match family {:?}",
            entry.requested,
            result.face.family,
            entry.family
        );
        if !result.face.postscript_name.is_empty() && !entry.postscript.is_empty() {
            assert_eq!(
                result.face.postscript_name.to_lowercase(),
                entry.postscript.to_lowercase(),
                "{} postscript",
                entry.requested
            );
        }
    }
    Ok(())
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
