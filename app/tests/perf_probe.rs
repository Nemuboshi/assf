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
fn report_platform_call_costs() -> Result<(), Box<dyn std::error::Error>> {
    use std::collections::BTreeSet;
    let mut out = std::io::stderr();

    let start = Instant::now();
    let family = font_kit::source::SystemSource::new()
        .select_family_by_name("Arial")
        .map_err(|error| error.to_string())?;
    let handles = family.fonts().to_vec();
    writeln!(
        out,
        "font-kit Arial family: {:?} ({} handles)",
        start.elapsed(),
        handles.len()
    )?;

    let start = Instant::now();
    let bytes = std::fs::read("C:/Windows/Fonts/arial.ttf")?;
    writeln!(
        out,
        "arial.ttf read: {:?} ({} bytes)",
        start.elapsed(),
        bytes.len()
    )?;
    for _ in 0..3 {
        let start = Instant::now();
        let parsed = ttf_parser::Face::parse(&bytes, 0)?;
        let glyph = parsed.glyph_index('A');
        writeln!(
            out,
            "arial.ttf parse + glyph: {:?} ({glyph:?})",
            start.elapsed()
        )?;
    }
    let parsed = ttf_parser::Face::parse(&bytes, 0)?;
    let mut codepoints = 0_usize;
    for subtable in parsed.tables().cmap.ok_or("no cmap")?.subtables {
        if subtable.is_unicode() {
            subtable.codepoints(|_| codepoints = codepoints.saturating_add(1));
        }
    }
    writeln!(out, "arial cmap codepoints: {codepoints}")?;

    let mut fallback = Vec::new();
    for character in ['中', '永', 'あ', '한', '😀', 'Ω', 'Ж'] {
        let start = Instant::now();
        let family = gdi_font::probe::fallback_family(character);
        fallback.push(start.elapsed());
        writeln!(
            out,
            "fallback {character:?}: {:?} -> {family:?}",
            start.elapsed()
        )?;
    }
    fallback.sort_unstable();
    writeln!(
        out,
        "fallback min/median: {:?}",
        first_and_median(&fallback)
    )?;

    let start = Instant::now();
    let selection = gdi_font::probe::select_face("Arial", 1, 400, false)?;
    writeln!(
        out,
        "gdi select Arial: {:?} -> {}",
        start.elapsed(),
        selection.actual
    )?;
    let chars: Vec<char> = "的一是不了人我在有他这为之大来以个中上们到说国和地也子时道出而要于就下得可你年生自会那后能对着事其里所去行过家十用发天如然作方成者多日都三小军二无同么经法当起与好看学进种将还分此心前面又定见只主没公从".chars().collect();
    let start = Instant::now();
    let covered = gdi_font::probe::covered_chars("Arial", 1, 400, false, &chars)?;
    writeln!(
        out,
        "gdi covered_chars {} chars: {:?} ({} covered)",
        chars.len(),
        start.elapsed(),
        covered.iter().filter(|(_, present)| *present).count()
    )?;

    let start = Instant::now();
    let source = font_kit::source::SystemSource::new();
    let _ = source.select_family_by_name("Microsoft YaHei UI")?;
    writeln!(out, "font-kit YaHei UI family: {:?}", start.elapsed())?;

    let mut provider = ProviderSet::load()?;
    let _ = provider.set_backend(nsh_app_assf::core::platform::Backend::Gdi);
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
    let _ = provider.lookup(&request, &[]);
    writeln!(out, "provider set gdi lookup: {:?}", start.elapsed())?;
    Ok(())
}

#[test]
#[ignore = "manual timing probe"]
fn report_charset_build_costs() -> Result<(), Box<dyn std::error::Error>> {
    use nsh_app_assf::core::charset::CharSet;
    let mut out = std::io::stderr();
    for (path, index) in [
        ("C:/Windows/Fonts/arial.ttf", 0_u32),
        ("C:/Windows/Fonts/times.ttf", 0),
        ("C:/Windows/Fonts/simhei.ttf", 0),
        ("C:/Windows/Fonts/msyh.ttc", 1),
        ("C:/Windows/Fonts/seguiemj.ttf", 0),
    ] {
        let start = Instant::now();
        let bytes = std::fs::read(path)?;
        let read = start.elapsed();
        let start = Instant::now();
        let face = ttf_parser::Face::parse(&bytes, index)?;
        let parse = start.elapsed();
        let mut codes = 0_usize;
        if let Some(cmap) = face.tables().cmap {
            for subtable in cmap.subtables {
                if subtable.is_unicode() {
                    subtable.codepoints(|_| codes = codes.saturating_add(1));
                }
            }
        }
        let start = Instant::now();
        let charset = CharSet::from_face(&face);
        let build = start.elapsed();
        writeln!(
            out,
            "{path} face {index}: read {read:?}, parse {parse:?}, {codes} cmap codes, charset {build:?}",
        )?;
        let _ = (charset.contains('A'), charset.contains('中'));
    }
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
