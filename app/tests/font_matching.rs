//! Golden-table checks against the real system index (invariants across
//! Windows font sets; CJK faces probed only when present).

#![cfg(target_os = "windows")]

use std::collections::BTreeSet;

use nsh_app_assf::core::{
    font::{LookupStatus, SystemFontProvider},
    model::StyleFontRequest,
    platform::{Backend, ProviderSet},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn request(family: &str, bold: bool, italic: bool, chars: &str) -> StyleFontRequest {
    StyleFontRequest {
        style_name: "Default".to_owned(),
        family: family.to_owned(),
        bold,
        italic,
        encoding: 1,
        usage: 1,
        chars: chars.chars().collect::<BTreeSet<_>>(),
        char_order: chars.chars().collect(),
        sample: chars.to_owned(),
    }
}

#[test]
fn arial_is_installed_with_a_real_file() -> TestResult {
    let provider = SystemFontProvider::load()?;
    assert!(provider.face_count() > 0);
    let result = provider.lookup(&request("Arial", false, false, "Hello"), &[]);
    assert_eq!(result.status, LookupStatus::Installed, "{result:?}");
    assert!(result.face.family.eq_ignore_ascii_case("Arial"));
    let path = result.face.path.ok_or("Arial has no file path")?;
    assert!(
        path.exists(),
        "Arial path does not exist: {}",
        path.display()
    );
    Ok(())
}

#[test]
fn bold_request_prefers_a_heavier_face() -> TestResult {
    let provider = SystemFontProvider::load()?;
    let regular = provider.lookup(&request("Arial", false, false, "Hello"), &[]);
    let bold = provider.lookup(&request("Arial", true, false, "Hello"), &[]);
    assert_eq!(regular.status, LookupStatus::Installed);
    assert_eq!(bold.status, LookupStatus::Installed);
    assert!(
        bold.face.weight >= regular.face.weight,
        "bold weight {} should be >= regular weight {}",
        bold.face.weight,
        regular.face.weight
    );
    Ok(())
}

#[test]
fn arial_glyph_gap_reports_missing_and_fallback() -> TestResult {
    let provider = SystemFontProvider::load()?;
    // Arial has no Han glyphs, so a Han phrase must be reported as missing and
    // a CJK-covering fallback should be found.
    let result = provider.lookup(&request("Arial", false, false, "你好世界"), &[]);
    assert_eq!(result.status, LookupStatus::Glyph, "{result:?}");
    assert!(
        result.coverage.missing_count() > 0,
        "expected missing Han glyphs in Arial"
    );
    assert_eq!(result.coverage.requested, 4);
    assert!(result.fallback.is_some(), "expected a CJK fallback face");
    Ok(())
}

#[test]
fn ttc_second_face_resolves_by_its_own_family() -> TestResult {
    let provider = SystemFontProvider::load()?;
    // msyh.ttc exposes "Microsoft YaHei" (index 0) and "Microsoft YaHei UI"
    // (index 1). A UI request must resolve to the UI face, not face 0.
    let result = provider.lookup(&request("Microsoft YaHei UI", false, false, "Hello"), &[]);
    if result.status == LookupStatus::Installed {
        assert_eq!(result.face.family, "Microsoft YaHei UI");
        assert!(result.face.path.is_some());
    }
    Ok(())
}

#[test]
fn unknown_family_is_not_installed() -> TestResult {
    let provider = SystemFontProvider::load()?;
    let result = provider.lookup(
        &request("ZZZ Definitely Not A Font 9000", false, false, "abc"),
        &[],
    );
    assert_ne!(result.status, LookupStatus::Installed);
    Ok(())
}

#[test]
fn fontdb_full_name_request_finds_the_bold_face() -> TestResult {
    let provider = SystemFontProvider::load()?;
    // `Arial Bold` is a full name, not a family. fontdb's FaceInfo has no full
    // name, so this only works through the name-table index built at load.
    let result = provider.lookup(&request("Arial Bold", false, false, "Bold"), &[]);
    assert_eq!(result.status, LookupStatus::Installed, "{result:?}");
    assert!(result.face.weight >= 700, "{result:?}");
    assert!(result.face.path.is_some());
    Ok(())
}

#[test]
fn fontdb_localized_family_matches() -> TestResult {
    let provider = SystemFontProvider::load()?;
    // SimHei's Chinese family name is 黑体; fontdb keeps localized families.
    let result = provider.lookup(&request("黑体", false, false, "中文"), &[]);
    if result.status == LookupStatus::Installed {
        assert!(
            result.face.family.eq_ignore_ascii_case("SimHei")
                || result.face.family.eq_ignore_ascii_case("黑体"),
            "{result:?}"
        );
    }
    Ok(())
}

#[test]
fn platform_vertical_prefix_resolves_the_same_face() -> TestResult {
    let mut provider = ProviderSet::load()?;
    assert!(provider.set_backend(Backend::Platform));
    let upright = provider.lookup(&request("SimHei", false, false, "中文"), &[]);
    let vertical = provider.lookup(&request("@SimHei", false, false, "中文"), &[]);
    assert_eq!(
        upright.status, vertical.status,
        "{upright:?} vs {vertical:?}"
    );
    assert_eq!(upright.face.path, vertical.face.path);
    assert_eq!(upright.face.face_index, vertical.face.face_index);
    Ok(())
}

#[test]
fn gdi_vertical_prefix_resolves_the_same_face() -> TestResult {
    let mut provider = ProviderSet::load()?;
    assert!(provider.set_backend(Backend::Gdi));
    let upright = provider.lookup(&request("SimHei", false, false, "中文"), &[]);
    let vertical = provider.lookup(&request("@SimHei", false, false, "中文"), &[]);
    assert_eq!(
        upright.status, vertical.status,
        "{upright:?} vs {vertical:?}"
    );
    assert_eq!(upright.face.path, vertical.face.path);
    assert_eq!(upright.face.face_index, vertical.face.face_index);
    Ok(())
}

#[test]
fn fontdb_vertical_prefix_resolves_the_same_face() -> TestResult {
    let provider = SystemFontProvider::load()?;
    let upright = provider.lookup(&request("SimHei", false, false, "中文"), &[]);
    let vertical = provider.lookup(&request("@SimHei", false, false, "中文"), &[]);
    assert_eq!(
        upright.status, vertical.status,
        "{upright:?} vs {vertical:?}"
    );
    assert_eq!(upright.face.path, vertical.face.path);
    assert_eq!(upright.face.face_index, vertical.face.face_index);
    Ok(())
}

#[test]
fn fontdb_glyph_fallback_is_bounded_and_ordered() -> TestResult {
    let provider = SystemFontProvider::load()?;
    let result = provider.lookup(&request("Arial", false, false, "中😀한"), &[]);
    assert_eq!(result.status, LookupStatus::Glyph, "{result:?}");
    assert!(
        result.glyph_plan.fallbacks.len() <= 9,
        "fontdb fallback exceeded libass's ten-face limit"
    );
    assert_ne!(result.glyph_plan.fallbacks, Vec::new());
    Ok(())
}
