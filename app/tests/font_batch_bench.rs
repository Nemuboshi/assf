//! Batch benchmark. Run:
//! `cargo test --release --test font_batch_bench -- --ignored --nocapture`

#![cfg(target_os = "windows")]

use std::{
    collections::BTreeSet,
    hash::{Hash as _, Hasher as _},
    io::Write as _,
    time::Instant,
};

use nsh_app_assf::core::{
    font::{LookupStatus, analyze_doc},
    model::{SourceEncoding, StyleFontRequest, SubtitleDoc},
    platform::{Backend, ProviderSet},
};

type BenchResult = Result<(), Box<dyn std::error::Error>>;

const DOCUMENTS: usize = 16;
const STYLES_PER_DOCUMENT: usize = 12;

fn style_template(index: usize, serial: usize) -> StyleFontRequest {
    let (family, bold, italic) = match index % STYLES_PER_DOCUMENT {
        0 => ("Arial".to_owned(), false, false),
        1 => ("Arial".to_owned(), true, false),
        2 => ("Arial".to_owned(), false, true),
        3 => ("Microsoft YaHei UI".to_owned(), false, false),
        4 => ("SimHei".to_owned(), false, false),
        5 => ("黑体".to_owned(), false, false),
        6 => ("Times New Roman".to_owned(), false, false),
        7 => ("Courier New".to_owned(), true, false),
        8 => ("Segoe UI".to_owned(), false, false),
        9 => ("ZZZ Not An Installed Font".to_owned(), false, false),
        10 => ("@SimHei".to_owned(), false, false),
        _ => ("Microsoft YaHei".to_owned(), true, true),
    };
    let text = sample_text(serial);
    let chars: BTreeSet<char> = text.chars().collect();
    StyleFontRequest {
        style_name: format!("Style{index:02}"),
        family,
        bold,
        italic,
        encoding: 1,
        usage: 1,
        chars,
        char_order: text.chars().collect(),
        sample: text,
    }
}

fn sample_text(serial: usize) -> String {
    const POOLS: [&str; 6] = [
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
        "的一是不了人我在有他这为之大来以个中上们到说国和地也子时道出而要于就下得可你年生自会那后能对着事其里所去行过家十用发天如然作方成者多日都三小军二无同么经法当起与好看学进种将还分此心前面又定见只主没公从",
        "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをんアイウエオカキクケコサシスセソタチツテトナニヌネノ",
        "가나다라마바사아자차카타파하거너더러머버서어저처커터퍼허고노도로모보소오조초코토포호",
        "ΩΔΘΛΞΠΣΦΨЖЗИЙКЛМНОПРСТУФХЦЧШЩЫЭЮЯ",
        "ءآأؤإئابةتثجحخدذرزسشصضطظعغفقكلمنهوي",
    ];
    const EXTRA: &str = "😀😁😂🤣😃😄😅😆😉😊😋😎😍😘🥰😗🙂🤗🤔😐😑😶🙄😏😣😥😮🤐😯😪😫🥱😴😌😛😜😝🤤😒😓😔😕🙃🫠🤫🤭🧐🤨😲😳🥺😦😧😨😰😱🥶🥵😡😠🤬😈👿💀💩🤡👹👺👻👽🤖😺😸😹😻😼😽🙀😿😾🙈🙉🙊💌💘💝💖💗💓💞💕💟❣💔❤🧡💛💚💙💜🤎🖤🤍💯💢💥💫💦💨🕳💣💬🗨🗯💭💤";
    let offset = serial.wrapping_mul(37);
    let mut text = String::new();
    for (index, pool) in POOLS.iter().enumerate() {
        let take = 28_usize.saturating_add(index.saturating_mul(2));
        let start = offset.checked_rem(pool.chars().count()).unwrap_or(0);
        text.extend(pool.chars().cycle().skip(start).take(take));
    }
    text.extend(EXTRA.chars().cycle().skip(offset).take(24));
    text
}

fn corpus() -> Vec<SubtitleDoc> {
    let mut serial = 0_usize;
    let mut documents = Vec::with_capacity(DOCUMENTS);
    for document_index in 0..DOCUMENTS {
        let styles = (0..STYLES_PER_DOCUMENT)
            .map(|style_index| {
                let style = style_template(style_index, serial);
                serial = serial.wrapping_add(1);
                style
            })
            .collect();
        documents.push(SubtitleDoc {
            path: std::path::PathBuf::from(format!("bench-{document_index:02}.ass")),
            file_name: format!("bench-{document_index:02}.ass"),
            styles,
            dialogue_count: STYLES_PER_DOCUMENT,
            embedded_fonts: Vec::new(),
            source_encoding: SourceEncoding::UTF_8,
        });
    }
    documents
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Summary {
    lookups: usize,
    requested: usize,
    missing: usize,
    fallbacks: usize,
    unresolved: usize,
    installed: usize,
    glyph: usize,
    fallback: usize,
    digests: u64,
    compat_digests: u64,
}

fn summarize(
    documents: &[SubtitleDoc],
    results: &[Vec<nsh_app_assf::core::font::LookupResult>],
) -> Summary {
    let mut summary = Summary::default();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut compat_hasher = std::collections::hash_map::DefaultHasher::new();
    for (document, rows) in documents.iter().zip(results) {
        document.file_name.hash(&mut hasher);
        document.file_name.hash(&mut compat_hasher);
        for row in rows {
            summary.lookups = summary.lookups.saturating_add(1);
            summary.requested = summary.requested.saturating_add(row.coverage.requested);
            summary.missing = summary.missing.saturating_add(row.coverage.missing_count());
            summary.fallbacks = summary
                .fallbacks
                .saturating_add(row.glyph_plan.fallbacks.len());
            summary.unresolved = summary.unresolved.saturating_add(row.unresolved().len());
            match row.status {
                LookupStatus::Installed => summary.installed = summary.installed.saturating_add(1),
                LookupStatus::Glyph => summary.glyph = summary.glyph.saturating_add(1),
                LookupStatus::Fallback | LookupStatus::Alias | LookupStatus::Missing => {
                    summary.fallback = summary.fallback.saturating_add(1);
                }
                LookupStatus::Embedded => {}
            }
            row.face.family.hash(&mut hasher);
            row.face.face_index.hash(&mut hasher);
            row.face.weight.hash(&mut hasher);
            row.status.label().hash(&mut hasher);
            for fallback in &row.glyph_plan.fallbacks {
                fallback.face.family.hash(&mut hasher);
                fallback.chars.len().hash(&mut hasher);
            }
            if !row.style.family.starts_with('@') {
                row.face.family.hash(&mut compat_hasher);
                row.face.face_index.hash(&mut compat_hasher);
                row.face.weight.hash(&mut compat_hasher);
                row.status.label().hash(&mut compat_hasher);
                for fallback in &row.glyph_plan.fallbacks {
                    fallback.face.family.hash(&mut compat_hasher);
                    fallback.chars.len().hash(&mut compat_hasher);
                }
            }
        }
    }
    summary.digests = hasher.finish();
    summary.compat_digests = compat_hasher.finish();
    summary
}

fn run_backend(
    provider: &mut ProviderSet,
    backend: Backend,
    documents: &[SubtitleDoc],
    label: &str,
) -> Result<Summary, Box<dyn std::error::Error>> {
    if !provider.set_backend(backend) {
        return Err(format!("{label} backend is unavailable").into());
    }
    let started = Instant::now();
    let results = documents
        .iter()
        .map(|doc| analyze_doc(provider, doc))
        .collect::<Vec<_>>();
    let elapsed = started.elapsed();
    let summary = summarize(documents, &results);
    let lookups = f64::from(u32::try_from(summary.lookups).unwrap_or(u32::MAX));
    let mut out = std::io::stderr();
    writeln!(
        out,
        "{label}: {} lookups, {} chars, {} rows with fallbacks, {} appended faces, {} unresolved in {:?} ({:.1} us/lookup)",
        summary.lookups,
        summary.requested,
        summary.glyph,
        summary.fallbacks,
        summary.unresolved,
        elapsed,
        elapsed.as_secs_f64() * 1_000_000.0 / lookups,
    )?;
    Ok(summary)
}

#[test]
#[ignore = "manual batch benchmark"]
fn report_batch_analysis() -> BenchResult {
    let mut out = std::io::stderr();
    let started = Instant::now();
    let mut provider = ProviderSet::load()?;
    writeln!(
        out,
        "provider load: {:?}; backend {}; faces {}",
        started.elapsed(),
        provider.backend().label(),
        provider.face_count()
    )?;
    let documents = corpus();
    let serials = documents
        .iter()
        .flat_map(|doc| doc.styles.iter())
        .map(|style| style.chars.len())
        .fold(0_usize, usize::saturating_add);
    writeln!(
        out,
        "corpus: {} documents, {} styles, {} requested characters",
        documents.len(),
        documents.len().saturating_mul(STYLES_PER_DOCUMENT),
        serials
    )?;

    let platform = run_backend(
        &mut provider,
        Backend::Platform,
        &documents,
        "libass/DirectWrite",
    )?;
    let gdi = run_backend(&mut provider, Backend::Gdi, &documents, "VSFilter/GDI")?;
    let fontdb = run_backend(&mut provider, Backend::FontDb, &documents, "fontdb")?;

    let second_platform = run_backend(
        &mut provider,
        Backend::Platform,
        &documents,
        "libass/DirectWrite warm",
    )?;
    let second_gdi = run_backend(&mut provider, Backend::Gdi, &documents, "VSFilter/GDI warm")?;
    let second_fontdb = run_backend(&mut provider, Backend::FontDb, &documents, "fontdb warm")?;

    assert_eq!(
        platform, second_platform,
        "platform warm pass changed results"
    );
    assert_eq!(gdi, second_gdi, "GDI warm pass changed results");
    assert_eq!(fontdb, second_fontdb, "fontdb warm pass changed results");
    assert_ne!(platform.lookups, 0);
    assert!(
        platform.requested > platform.lookups.saturating_mul(100),
        "corpus is too small: {} requested characters for {} lookups",
        platform.requested,
        platform.lookups
    );
    assert_ne!(platform.fallbacks, 0, "corpus never exercised fallback");
    writeln!(
        out,
        "digests: platform {:016x}, gdi {:016x}, fontdb {:016x}",
        platform.digests, gdi.digests, fontdb.digests
    )?;
    writeln!(
        out,
        "compat digests (vertical styles excluded): platform {:016x}, gdi {:016x}, fontdb {:016x}",
        platform.compat_digests, gdi.compat_digests, fontdb.compat_digests
    )?;
    Ok(())
}
