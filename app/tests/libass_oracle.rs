//! Differential oracle for libass font selection.
//!
//! Golden files under `tests/golden/libass/` are captured from the libass
//! bundled with the local ffmpeg (DirectWrite provider on Windows):
//!
//! ```text
//! cargo test --test libass_oracle collect_libass_goldens -- --ignored --nocapture
//! ```
//!
//! The normal test never runs ffmpeg: it parses the fixtures, asks ASSF's
//! platform provider for the same style, and compares the initial face and
//! every appended glyph face with the golden.

#![cfg(target_os = "windows")]

use std::io::Write as _;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use nsh_app_assf::core::{
    ass::parse_ass,
    encoding::decode_subtitle,
    face::FontFace,
    model::SubtitleDoc,
    platform::{Backend, ProviderSet},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
struct Golden {
    case: String,
    fixture: String,
    ffmpeg: String,
    libass: String,
    styles: Vec<StyleGolden>,
}

#[derive(Debug, Serialize, Deserialize)]
struct StyleGolden {
    family: String,
    bold: bool,
    italic: bool,
    encoding: i32,
    initial: FaceGolden,
    fallbacks: Vec<FallbackGolden>,
    #[serde(default)]
    unresolved: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FaceGolden {
    face: String,
    index: u32,
    postscript: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct FallbackGolden {
    codepoint: u32,
    face: FaceGolden,
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_dir() -> PathBuf {
    manifest_dir().join("tests/fixtures/oracle")
}

fn golden_dir() -> PathBuf {
    manifest_dir().join("tests/golden/libass")
}

fn load_fixture(path: &Path) -> Result<SubtitleDoc, Box<dyn std::error::Error>> {
    let bytes = fs::read(path)?;
    let decoded = decode_subtitle(&bytes)?;
    Ok(parse_ass(
        &decoded.text,
        path.to_path_buf(),
        decoded.encoding,
    )?)
}

#[test]
#[ignore = "captures goldens from the local ffmpeg/libass; normal tests read them"]
#[allow(
    clippy::too_many_lines,
    reason = "the ignored collector follows one ffmpeg log line by line into one golden; splitting it would hide the log-to-golden contract"
)]
fn collect_libass_goldens() -> TestResult {
    let ffmpeg_version = Command::new("ffmpeg").arg("-version").output()?;
    let ffmpeg = String::from_utf8_lossy(&ffmpeg_version.stdout)
        .lines()
        .next()
        .unwrap_or("ffmpeg (unknown)")
        .to_owned();
    fs::create_dir_all(golden_dir())?;
    let mut entries = fs::read_dir(fixture_dir())?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "ass"))
        .collect::<Vec<_>>();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .ok_or("fixture has no UTF-8 name")?;
        if name == "embedded_font.ass" {
            // Included as a parser fixture; the oracle copy is embedded_oracle.ass.
            continue;
        }
        let relative = format!("tests/fixtures/oracle/{name}");
        let output = Command::new("ffmpeg")
            .current_dir(manifest_dir())
            .args([
                "-hide_banner",
                "-loglevel",
                "info",
                "-f",
                "lavfi",
                "-i",
                "color=black:s=640x360:d=1",
                "-vf",
                &format!("ass={relative}"),
                "-frames:v",
                "1",
                "-y",
                &format!("{}\\assf-oracle.png", std::env::temp_dir().display()),
            ])
            .output()?;
        if !output.status.success() {
            return Err(format!(
                "ffmpeg failed for {name}: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let mut initial = None;
        let mut fallbacks = Vec::new();
        let mut unresolved = Vec::new();
        let mut pending = None;
        let mut libass = String::new();
        for line in stderr.lines() {
            if let Some((_, value)) = line.split_once("libass source:") {
                libass = value.trim().to_owned();
            }
            if let Some((_, selection)) = line.split_once("fontselect: ") {
                if let Some(face) = parse_selection(selection) {
                    if let Some(codepoint) = pending.take() {
                        fallbacks.push(FallbackGolden { codepoint, face });
                    } else if initial.is_none() {
                        initial = Some(face);
                    }
                }
                continue;
            }
            if let Some(index) = line.find("Glyph 0x") {
                let hex = line
                    .get(index.saturating_add(8)..)
                    .unwrap_or_default()
                    .split_whitespace()
                    .next()
                    .unwrap_or_default();
                if let Some(previous) = pending.take()
                    && !unresolved.contains(&previous)
                {
                    unresolved.push(previous);
                }
                pending = u32::from_str_radix(hex, 16).ok();
            }
        }
        if let Some(last) = pending
            && !unresolved.contains(&last)
        {
            unresolved.push(last);
        }
        let Some(initial) = initial else {
            return Err(format!("libass logged no font selection for {name}").into());
        };
        let doc = load_fixture(&path)?;
        let styles = doc
            .styles
            .iter()
            .map(|style| StyleGolden {
                family: style.family.clone(),
                bold: style.bold,
                italic: style.italic,
                encoding: style.encoding,
                initial: initial.clone(),
                fallbacks: fallbacks
                    .iter()
                    .map(|fallback| FallbackGolden {
                        codepoint: fallback.codepoint,
                        face: fallback.face.clone(),
                    })
                    .collect(),
                unresolved: unresolved.clone(),
            })
            .collect::<Vec<_>>();
        let golden = Golden {
            case: path
                .file_stem()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or(name)
                .to_owned(),
            fixture: relative,
            ffmpeg: ffmpeg.clone(),
            libass,
            styles,
        };
        let target = golden_dir().join(format!("{}.json", golden.case));
        fs::write(&target, serde_json::to_string_pretty(&golden)?)?;
        let _ = writeln!(std::io::stderr(), "wrote {}", target.display());
    }
    Ok(())
}

fn parse_selection(selection: &str) -> Option<FaceGolden> {
    let (_, right) = selection.split_once(" -> ")?;
    let mut parts = right.rsplitn(3, ',');
    let postscript = parts.next()?.trim().to_owned();
    let index = parts.next()?.trim().parse::<u32>().ok()?;
    let face = parts.next()?.trim().to_owned();
    Some(FaceGolden {
        face,
        index,
        postscript,
    })
}

#[test]
fn libass_goldens_match_platform_provider() -> TestResult {
    let mut provider = ProviderSet::load()?;
    assert!(provider.set_backend(Backend::Platform));
    let mut files = fs::read_dir(golden_dir())?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .collect::<Vec<_>>();
    files.sort_by_key(fs::DirEntry::file_name);
    assert!(!files.is_empty(), "no libass golden files found");
    for entry in files {
        let bytes = fs::read(entry.path())?;
        let golden: Golden = serde_json::from_slice(&bytes)?;
        let path = manifest_dir().join(&golden.fixture);
        let doc = load_fixture(&path)?;
        assert_eq!(
            doc.styles.len(),
            golden.styles.len(),
            "{} style count",
            golden.case
        );
        for (style, expected) in doc.styles.iter().zip(&golden.styles) {
            assert_eq!(style.family, expected.family);
            assert_eq!(style.bold, expected.bold);
            assert_eq!(style.italic, expected.italic);
            assert_eq!(style.encoding, expected.encoding);
            let result = provider.lookup(style, &doc.embedded_fonts);
            assert!(
                same_face(&result.face, &expected.initial),
                "{} initial face: app {:?} vs libass {:?}",
                golden.case,
                identity(&result.face),
                expected.initial
            );
            let mut app_faces = Vec::new();
            for fallback in &result.glyph_plan.fallbacks {
                for codepoint in &fallback.chars {
                    app_faces.push((*codepoint, &fallback.face));
                }
            }
            for fallback in &expected.fallbacks {
                let character =
                    char::from_u32(fallback.codepoint).ok_or("golden codepoint is not a char")?;
                let app = app_faces
                    .iter()
                    .find(|(codepoint, _)| *codepoint == character)
                    .map(|(_, face)| *face);
                assert!(
                    app.is_some(),
                    "{} app has no fallback face for U+{:04X} (libass {:?})",
                    golden.case,
                    fallback.codepoint,
                    fallback.face
                );
                if let Some(app) = app {
                    assert!(
                        same_face(app, &fallback.face),
                        "{} U+{:04X}: app {:?} vs libass {:?}",
                        golden.case,
                        fallback.codepoint,
                        identity(app),
                        fallback.face
                    );
                }
            }
            assert!(
                result.glyph_plan.fallbacks.len() <= 9,
                "{} app exceeded libass's ten-face limit",
                golden.case
            );
            assert!(
                expected.fallbacks.len() <= 9,
                "{} libass golden exceeded ten faces",
                golden.case
            );
            let app_unresolved = &result.glyph_plan.unresolved;
            for codepoint in &expected.unresolved {
                let character = char::from_u32(*codepoint)
                    .ok_or("golden unresolved codepoint is not a char")?;
                assert!(
                    app_unresolved.contains(&character),
                    "{} libass left U+{:04X} unresolved but app resolved it",
                    golden.case,
                    codepoint
                );
            }
        }
    }
    Ok(())
}

fn same_face(app: &FontFace, golden: &FaceGolden) -> bool {
    if app.face_index != golden.index {
        return false;
    }
    let app_ps = app.postscript_name.to_lowercase();
    let golden_face = golden.face.to_lowercase();
    let golden_ps = golden.postscript.to_lowercase();
    let postscript_match = !app_ps.is_empty()
        && (app_ps == golden_face || (!golden_ps.is_empty() && app_ps == golden_ps));
    postscript_match
        || app.family.eq_ignore_ascii_case(&golden.face)
        || (!golden.postscript.is_empty() && app.family.eq_ignore_ascii_case(&golden.postscript))
}

fn identity(face: &FontFace) -> String {
    format!(
        "{} [{}] index {} path {}",
        face.family,
        face.postscript_name,
        face.face_index,
        face.display_path()
    )
}
