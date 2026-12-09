//! Cross-check reverse lookup against the Windows registry
//! (`tests/oracle/collect_registry.ps1`).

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
        // Windows CI images keep the SimHei registry entry without the
        // font file, so DirectWrite substitutes Arial there; only assert
        // when the registered file exists on this machine.
        let expected_path = Path::new(&expected.file);
        let file_name = expected_path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or_default();
        let font_dir =
            Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned()))
                .join("Fonts");
        if !font_dir.join(file_name).exists() {
            let _ = writeln!(std::io::stderr(), "skip {family}: font file absent");
            continue;
        }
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
