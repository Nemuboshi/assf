//! Local timing probes for the font index. Run with:
//! `cargo test --test perf_probe -- --ignored --nocapture`.

#![cfg(target_os = "windows")]

use std::{collections::BTreeSet, io::Write as _, time::Instant};

use nsh_app_assf::core::{
    font::{FontProvider, SystemFontProvider},
    model::StyleFontRequest,
    pack::{ConflictPolicy, PackFont, PackMode, PackRequest, pack},
    platform::{PlatformProvider, ProviderSet},
};

fn first_and_median(
    sorted: &[std::time::Duration],
) -> Option<(std::time::Duration, std::time::Duration)> {
    let median = sorted.get(sorted.len().div_ceil(2))?;
    Some((*sorted.first()?, *median))
}

#[test]
#[ignore = "manual timing probe"]
fn report_glyph_probe_costs() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = std::io::stderr();
    let provider = PlatformProvider::load()?;
    let request = StyleFontRequest {
        style_name: "Default".to_owned(),
        family: "Arial".to_owned(),
        bold: false,
        italic: false,
        encoding: 1,
        usage: 1,
        chars: BTreeSet::from(['A', '永']),
        char_order: vec!['A', '永'],
        sample: String::new(),
    };
    // Cold lookup: a fresh provider each round, so every round pays the
    // uncached cost. Warm: the same provider, so caches are already filled.
    let mut cold = Vec::new();
    for _ in 0..8 {
        let provider = PlatformProvider::load()?;
        let start = Instant::now();
        let _ = provider.lookup(&request, &[]);
        cold.push(start.elapsed());
    }
    cold.sort_unstable();
    writeln!(
        out,
        "platform lookup cold min/median: {:?}",
        first_and_median(&cold)
    )?;
    let mut warm = Vec::new();
    for _ in 0..8 {
        let start = Instant::now();
        let _ = provider.lookup(&request, &[]);
        warm.push(start.elapsed());
    }
    warm.sort_unstable();
    writeln!(
        out,
        "platform lookup warm min/median: {:?}",
        first_and_median(&warm)
    )?;
    Ok(())
}

#[test]
#[ignore = "manual timing probe"]
fn report_font_index_timings() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = std::io::stderr();
    let start = Instant::now();
    let fontdb = SystemFontProvider::load()?;
    writeln!(
        out,
        "fontdb load: {:?} ({} faces)",
        start.elapsed(),
        fontdb.face_count()
    )?;

    let start = Instant::now();
    let platform = PlatformProvider::load()?;
    writeln!(
        out,
        "platform load: {:?} ({} faces)",
        start.elapsed(),
        platform.face_count()
    )?;

    let start = Instant::now();
    let mut providers = ProviderSet::load()?;
    writeln!(out, "provider set load: {:?}", start.elapsed())?;

    let request = StyleFontRequest {
        style_name: "Default".to_owned(),
        family: "Arial".to_owned(),
        bold: false,
        italic: false,
        encoding: 1,
        usage: 1,
        chars: BTreeSet::from(['A', '永']),
        char_order: vec!['A', '永'],
        sample: String::new(),
    };
    let start = Instant::now();
    let result = providers.lookup(&request, &[]);
    writeln!(
        out,
        "platform lookup Arial + 永: {:?} -> {:?}, fallbacks {}",
        start.elapsed(),
        result.status,
        result.glyph_plan.fallbacks.len()
    )?;

    let start = Instant::now();
    let _ = providers.set_backend(nsh_app_assf::core::platform::Backend::Gdi);
    let result = providers.lookup(&request, &[]);
    writeln!(
        out,
        "gdi lookup Arial + 永: {:?} -> {:?}, face {}",
        start.elapsed(),
        result.status,
        result.face.display_path()
    )?;
    Ok(())
}

#[test]
#[ignore = "manual timing probe"]
fn report_pack_timings() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let mut fonts = Vec::new();
    let payload = vec![0_u8; 1_048_576];
    for index in 0..20 {
        let path = temp.path().join(format!("font-{index:02}.ttf"));
        std::fs::write(&path, &payload)?;
        fonts.push(PackFont::file(path, 0, vec!["Default".to_owned()]));
    }
    let mut out = std::io::stderr();
    for mode in [PackMode::Copy, PackMode::Zip] {
        let start = Instant::now();
        let output = match mode {
            PackMode::Copy => temp.path().join("fonts"),
            PackMode::Zip => temp.path().join("fonts.zip"),
        };
        let request = PackRequest {
            subtitle: "perf.ass".to_owned(),
            backend: "libass/directwrite".to_owned(),
            output,
            mode,
            conflict: ConflictPolicy::Skip,
            manifest: true,
            generated_at: "2026-12-01T00:00:00+08:00".to_owned(),
            fonts: fonts.clone(),
        };
        let report = pack(&request)?;
        writeln!(
            out,
            "pack {:?}: {:?} for {} files ({} bytes each)",
            mode,
            start.elapsed(),
            report.files,
            payload.len()
        )?;
    }
    Ok(())
}

#[test]
#[ignore = "manual reverse-lookup experiment"]
fn report_reverse_lookup_timings() -> Result<(), Box<dyn std::error::Error>> {
    use std::{collections::BTreeSet, path::Path};
    let mut out = std::io::stderr();
    let golden_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/gdi");
    let mut goldens = Vec::new();
    for entry in std::fs::read_dir(&golden_dir)? {
        let entry = entry?;
        if entry.path().extension().is_some_and(|ext| ext == "json") {
            let value: serde_json::Value = serde_json::from_slice(&std::fs::read(entry.path())?)?;
            goldens.push((
                value
                    .get("requested")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                value
                    .get("actual")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            ));
        }
    }
    let registry: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/registry/fonts.json"),
    )?)?;
    let start = Instant::now();
    let mut registry_found = 0_usize;
    for (_, actual) in &goldens {
        for entry in &registry {
            let label = entry["label"].as_str().unwrap_or_default();
            let file = entry["file"].as_str().unwrap_or_default();
            let names = label
                .split(" & ")
                .map(|name| name.split(" (").next().unwrap_or(name).trim());
            if !names
                .into_iter()
                .any(|name| name.eq_ignore_ascii_case(actual))
            {
                continue;
            }
            let path = if Path::new(file).is_absolute() {
                std::path::PathBuf::from(file)
            } else {
                std::path::PathBuf::from("C:/Windows/Fonts").join(file)
            };
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let faces = ttf_parser::fonts_in_collection(&bytes).unwrap_or(1);
            let found = (0..faces).any(|index| {
                ttf_parser::Face::parse(&bytes, index).is_ok_and(|parsed| {
                    parsed.names().into_iter().any(|name| {
                        name.to_string()
                            .is_some_and(|value| value.eq_ignore_ascii_case(actual))
                    })
                })
            });
            if found {
                registry_found = registry_found.saturating_add(1);
                break;
            }
        }
    }
    let registry_time = start.elapsed();

    let mut provider = ProviderSet::load()?;
    let _ = provider.set_backend(nsh_app_assf::core::platform::Backend::Gdi);
    let start = Instant::now();
    let mut directwrite_found = 0_usize;
    for (requested, _) in &goldens {
        let request = StyleFontRequest {
            style_name: "Default".to_owned(),
            family: requested.clone(),
            bold: false,
            italic: false,
            encoding: 1,
            usage: 1,
            chars: BTreeSet::from(['A']),
            char_order: vec!['A'],
            sample: String::new(),
        };
        let result = provider.lookup(&request, &[]);
        if result.face.path.is_some() {
            directwrite_found = directwrite_found.saturating_add(1);
        }
    }
    let directwrite_time = start.elapsed();
    writeln!(
        out,
        "reverse lookup: DirectWrite {directwrite_found}/{} in {:?}; registry+ttf-parser {registry_found}/{} in {:?}",
        goldens.len(),
        directwrite_time,
        goldens.len(),
        registry_time
    )?;
    Ok(())
}
