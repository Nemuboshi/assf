//! Real-fixture acceptance tests for decoding and `.ass`/`.ssa` parsing.
//!
//! Fixtures under `tests/fixtures/` are the actual bytes a user would drop on
//! the window: UTF-8/BOM, UTF-16LE BOM, GBK, Big5, Shift-JIS, V4 and V4+, a
//! dialogue text with commas, and a font name containing a comma.

use std::path::PathBuf;

use nsh_app_assf::core::{
    ass::parse_ass,
    encoding::decode_subtitle,
    model::{SourceEncoding, SubtitleDoc},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn load(bytes: &[u8], name: &str) -> Result<SubtitleDoc, Box<dyn std::error::Error>> {
    let decoded = decode_subtitle(bytes)?;
    let doc = parse_ass(&decoded.text, PathBuf::from(name), decoded.encoding)?;
    Ok(doc)
}

fn single_style(doc: &SubtitleDoc) -> Result<&nsh_app_assf::core::model::StyleFontRequest, String> {
    doc.styles
        .first()
        .ok_or_else(|| "expected at least one style".to_owned())
}

#[test]
fn utf8_bom_with_commas_in_text() -> TestResult {
    let bytes = include_bytes!("fixtures/utf8_bom.ass");
    let decoded = decode_subtitle(bytes)?;
    assert_eq!(decoded.encoding, SourceEncoding::UTF_8_BOM);
    assert!(decoded.had_bom);
    assert!(decoded.text.contains("逗号, 在文本里, 也应保留"));
    let doc = load(bytes, "utf8_bom.ass")?;
    let style = single_style(&doc)?;
    assert_eq!(style.family, "微软雅黑");
    assert!(style.chars.contains(&'逗'));
    assert!(style.chars.contains(&','));
    Ok(())
}

#[test]
fn utf16le_bom_decodes() -> TestResult {
    let bytes = include_bytes!("fixtures/utf16le_bom.ass");
    let decoded = decode_subtitle(bytes)?;
    assert_eq!(decoded.encoding, SourceEncoding::UTF_16_LE);
    assert!(decoded.text.contains("你好，世界"));
    let doc = load(bytes, "utf16le_bom.ass")?;
    assert_eq!(single_style(&doc)?.family, "微软雅黑");
    assert_eq!(doc.dialogue_count, 1);
    Ok(())
}

#[test]
fn gbk_legacy_fixture() -> TestResult {
    let bytes = include_bytes!("fixtures/gbk.ass");
    let decoded = decode_subtitle(bytes)?;
    assert!(
        decoded.text.contains("你好，世界"),
        "decoded: {:?}",
        decoded.text
    );
    let doc = load(bytes, "gbk.ass")?;
    let style = single_style(&doc)?;
    assert_eq!(style.family, "微软雅黑");
    assert_eq!(style.encoding, 134);
    assert!(style.chars.contains(&'你'));
    Ok(())
}

#[test]
fn big5_legacy_fixture() -> TestResult {
    let bytes = include_bytes!("fixtures/big5.ass");
    let decoded = decode_subtitle(bytes)?;
    assert!(
        decoded.text.contains("你好，世界"),
        "decoded: {:?}",
        decoded.text
    );
    let doc = load(bytes, "big5.ass")?;
    assert_eq!(single_style(&doc)?.family, "微軟正黑體");
    Ok(())
}

#[test]
fn shift_jis_legacy_fixture() -> TestResult {
    let bytes = include_bytes!("fixtures/shiftjis.ass");
    let decoded = decode_subtitle(bytes)?;
    assert!(
        decoded.text.contains("こんにちは、世界"),
        "decoded: {:?}",
        decoded.text
    );
    let doc = load(bytes, "shiftjis.ass")?;
    assert_eq!(single_style(&doc)?.family, "MS Gothic");
    Ok(())
}

#[test]
fn v4_ssa_fixture() -> TestResult {
    let bytes = include_bytes!("fixtures/v4.ssa");
    let doc = load(bytes, "v4.ssa")?;
    let style = single_style(&doc)?;
    assert_eq!(style.family, "SimHei");
    assert!(style.bold);
    assert!(!style.italic);
    assert_eq!(style.encoding, 134);
    assert_eq!(doc.dialogue_count, 1);
    assert!(style.chars.contains(&'中'));
    Ok(())
}

#[test]
fn embedded_font_fixture_decodes_uu_data() -> TestResult {
    let bytes = include_bytes!("fixtures/embedded_font.ass");
    let doc = load(bytes, "embedded_font.ass")?;
    let font = doc
        .embedded_fonts
        .first()
        .ok_or("expected an embedded font")?;
    assert_eq!(font.name, "ASSF Embedded Test");
    assert!(font.has_data());
    assert_eq!(
        font.data,
        include_bytes!("fixtures/embedded_font.ttf").to_vec()
    );
    assert!(font.decode_error.is_none());
    let parsed = ttf_parser::Face::parse(&font.data, 0)?;
    let family = parsed
        .names()
        .into_iter()
        .find(|name| name.name_id == ttf_parser::name_id::FAMILY && name.is_unicode())
        .and_then(|name| name.to_string())
        .ok_or("embedded font has no family name")?;
    assert_eq!(family, "ASSF Embedded Test");
    Ok(())
}

#[test]
fn malformed_embedded_data_is_reported_without_failing_the_document() -> TestResult {
    let text = "[V4+ Styles]\nFormat: Name, Fontname, Bold, Italic, Encoding\nStyle: Default,Arial,0,0,1\n[Fonts]\nfontname: Broken\n!\n";
    let doc = parse_ass(text, PathBuf::from("broken.ass"), SourceEncoding::UTF_8)?;
    let font = doc
        .embedded_fonts
        .first()
        .ok_or("expected an embedded font marker")?;
    assert!(!font.has_data());
    assert!(font.decode_error.is_some());
    Ok(())
}

#[test]
fn comma_in_fontname_fixture() -> TestResult {
    let bytes = include_bytes!("fixtures/comma_fontname.ass");
    let doc = load(bytes, "comma_fontname.ass")?;
    assert_eq!(single_style(&doc)?.family, "ACME, Inc. Sans");
    Ok(())
}
