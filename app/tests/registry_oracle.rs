//! Cross-check reverse lookup against the Windows font registry.
//!
//! The registry records the label(s) the installer used for each font file.
//! `tests/oracle/collect_registry.ps1` dumps both HKLM and HKCU entries; this
//! test checks that DirectWrite's resolved file for representative families
//! is the same file the registry names.

#![cfg(target_os = "windows")]

use std::io::Write as _;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use nsh_app_assf::core::{
    model::StyleFontRequest,
    platform::{Backend, ProviderSet},
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Entry {
    label: String,
    file: String,
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn directwrite_paths_agree_with_registry() -> TestResult {
    let entries: Vec<Entry> = serde_json::from_slice(&fs::read(
        manifest_dir().join("tests/golden/registry/fonts.json"),
    )?)?;
    let mut provider = ProviderSet::load()?;
    assert!(provider.set_backend(Backend::Platform));
    let cases = [
        ("Arial", &["arial"][..]),
        ("SimHei", &["simhei", "黑体"][..]),
        ("Microsoft YaHei UI", &["msyh", "yahei"][..]),
    ];
    for (family, needles) in cases {
        let Some(expected) = entries.iter().find(|entry| {
            let label = entry.label.to_lowercase();
            needles
                .iter()
                .any(|needle| label.contains(&needle.to_lowercase()))
                && !label.contains("black")
                && !label.contains("narrow")
        }) else {
            let _ = writeln!(std::io::stderr(), "skip {family}: not in registry golden");
            continue;
        };
        let request = StyleFontRequest {
            style_name: "Default".to_owned(),
            family: family.to_owned(),
            bold: false,
            italic: false,
            encoding: 1,
            usage: 1,
            chars: BTreeSet::from(['A']),
            char_order: vec!['A'],
            sample: String::new(),
        };
        let result = provider.lookup(&request, &[]);
        let path = result
            .face
            .path
            .as_ref()
            .ok_or_else(|| format!("{family} resolved without a file"))?;
        let app_file = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or_default();
        let registry_file = Path::new(&expected.file)
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or(&expected.file);
        assert_eq!(
            app_file.to_lowercase(),
            registry_file.to_lowercase(),
            "{family}: app {path:?} vs registry label {:?} file {:?}",
            expected.label,
            expected.file
        );
    }
    Ok(())
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
