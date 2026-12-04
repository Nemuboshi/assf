//! The executable design contract: `src/ui/theme.rs` and `src/ui/tokens.rs`
//! must match what `design/preview.html` actually renders.
//!
//! `app/tests/visual/contract/tokens.json` is generated from the preview by
//! `app/tests/visual/capture.mjs`. When the preview changes, regenerate it;
//! this test then fails until the Rust tokens are updated too.

use std::error::Error;

use nsh_app_assf::ui::{
    theme::Theme,
    tokens::{Layout, radius, size, stroke},
};
use nsh_core::prelude::Rgba;
use serde_json::Value;

fn value<'a>(root: &'a Value, path: &[&str]) -> Result<&'a Value, Box<dyn Error>> {
    let mut current = root;
    for key in path {
        current = current.get(*key).ok_or_else(|| format!("missing {key}"))?;
    }
    Ok(current)
}

fn text<'a>(root: &'a Value, path: &[&str]) -> Result<&'a str, Box<dyn Error>> {
    Ok(value(root, path)?
        .as_str()
        .ok_or_else(|| format!("{} is not a string", path.join(".")))?)
}

fn number(root: &Value, path: &[&str]) -> Result<f64, Box<dyn Error>> {
    Ok(value(root, path)?
        .as_f64()
        .ok_or_else(|| format!("{} is not a number", path.join(".")))?)
}

fn hex(color: Rgba) -> String {
    format!("#{:06x}", color.to_packed().0 >> 8)
}

fn px(value: &str) -> Result<f32, Box<dyn Error>> {
    value
        .trim_end_matches("px")
        .parse::<f32>()
        .map_err(Into::into)
}

#[test]
fn theme_colors_match_the_preview_tokens() -> Result<(), Box<dyn Error>> {
    let tokens: Value = serde_json::from_str(include_str!("visual/contract/tokens.json"))?;
    let light = Theme::light();
    let dark = Theme::dark();

    let light_pairs = [
        ("--ink", light.ink),
        ("--bg", light.background),
        ("--panel", light.panel),
        ("--sidebar", light.sidebar),
        ("--inset", light.inset),
        ("--border", light.border),
        ("--border-strong", light.border_strong),
        ("--text", light.text),
        ("--text-2", light.text_secondary),
        ("--text-3", light.text_muted),
        ("--accent", light.accent),
        ("--accent-text", light.accent_text),
        ("--accent-weak", light.accent_weak),
        ("--green", light.green),
        ("--blue", light.blue),
        ("--amber", light.amber),
        ("--red", light.red),
        ("--orange", light.orange),
        ("--purple", light.purple),
    ];
    for (variable, color) in light_pairs {
        let expected = text(&tokens, &["cssVars", "light", variable])?;
        assert_eq!(expected, hex(color), "light {variable}");
    }

    let dark_pairs = [
        ("--ink", dark.ink),
        ("--bg", dark.background),
        ("--panel", dark.panel),
        ("--sidebar", dark.sidebar),
        ("--inset", dark.inset),
        ("--border", dark.border),
        ("--border-strong", dark.border_strong),
        ("--text", dark.text),
        ("--text-2", dark.text_secondary),
        ("--text-3", dark.text_muted),
        ("--accent", dark.accent),
        ("--accent-text", dark.accent_text),
        ("--accent-weak", dark.accent_weak),
        ("--green", dark.green),
        ("--blue", dark.blue),
        ("--amber", dark.amber),
        ("--red", dark.red),
        ("--orange", dark.orange),
        ("--purple", dark.purple),
    ];
    for (variable, color) in dark_pairs {
        let expected = text(&tokens, &["cssVars", "dark", variable])?;
        assert_eq!(expected, hex(color), "dark {variable}");
    }
    Ok(())
}

#[test]
fn layout_sizes_match_the_measured_breakpoints() -> Result<(), Box<dyn Error>> {
    let tokens: Value = serde_json::from_str(include_str!("visual/contract/tokens.json"))?;

    let wide = Layout::for_window(1440.0, 900.0);
    assert_eq!(
        number(
            &tokens,
            &["geometryByViewport", "1440x900", "titlebarHeight"]
        )?,
        f64::from(size::TITLE_BAR)
    );
    assert_eq!(
        number(
            &tokens,
            &["geometryByViewport", "1440x900", "toolbarHeight"]
        )?,
        f64::from(size::TOOL_BAR)
    );
    assert_eq!(
        number(
            &tokens,
            &["geometryByViewport", "1440x900", "summaryHeight"]
        )?,
        f64::from(size::SUMMARY)
    );
    assert_eq!(
        number(
            &tokens,
            &["geometryByViewport", "1440x900", "tableHeaderHeight"]
        )?,
        f64::from(size::TABLE_HEAD)
    );
    assert_eq!(
        number(
            &tokens,
            &["geometryByViewport", "1440x900", "statusbarHeight"]
        )?,
        f64::from(size::STATUS_BAR)
    );
    assert_eq!(
        number(&tokens, &["geometryByViewport", "1440x900", "sidebarWidth"])?,
        f64::from(wide.sidebar)
    );
    assert_eq!(
        number(
            &tokens,
            &["geometryByViewport", "1440x900", "inspectorWidth"]
        )?,
        f64::from(wide.inspector)
    );
    assert_eq!(
        number(&tokens, &["geometryByViewport", "1440x900", "searchWidth"])?,
        f64::from(wide.search)
    );
    assert_eq!(
        number(&tokens, &["geometryByViewport", "1440x900", "rowHeight"])?.round(),
        f64::from(wide.row)
    );

    let single = text(
        &tokens,
        &["geometryByViewport", "1440x900", "singleColumns"],
    )?;
    let aggregate = text(
        &tokens,
        &["geometryByViewport", "1440x900", "aggregateColumns"],
    )?;
    let single_parts = single.split_whitespace().collect::<Vec<_>>();
    let aggregate_parts = aggregate.split_whitespace().collect::<Vec<_>>();
    assert_eq!(
        px(single_parts.first().copied().unwrap_or("0"))?,
        wide.single.name
    );
    assert_eq!(
        px(single_parts.get(1).copied().unwrap_or("0"))?,
        wide.single.status
    );
    assert_eq!(
        px(aggregate_parts.first().copied().unwrap_or("0"))?,
        wide.aggregate.name
    );
    assert_eq!(
        px(aggregate_parts.get(1).copied().unwrap_or("0"))?,
        wide.aggregate.status
    );
    assert_eq!(
        px(aggregate_parts.last().copied().unwrap_or("0"))?,
        wide.aggregate.used
    );
    Ok(())
}

#[test]
fn responsive_layout_matches_the_measured_breakpoints() -> Result<(), Box<dyn Error>> {
    let tokens: Value = serde_json::from_str(include_str!("visual/contract/tokens.json"))?;

    let medium = Layout::for_window(1200.0, 800.0);
    assert_eq!(
        number(&tokens, &["geometryByViewport", "1200x800", "sidebarWidth"])?,
        f64::from(medium.sidebar)
    );
    assert_eq!(
        number(
            &tokens,
            &["geometryByViewport", "1200x800", "inspectorWidth"]
        )?,
        f64::from(medium.inspector)
    );
    assert_eq!(medium.row, 64.0);
    assert_eq!(
        text(&tokens, &["geometryByViewport", "1200x800", "rowMinHeight"])?,
        "64px"
    );

    let narrow = Layout::for_window(900.0, 800.0);
    assert!(!narrow.shows_inspector());
    assert!(narrow.shows_sidebar());
    assert_eq!(
        number(&tokens, &["geometryByViewport", "900x800", "sidebarWidth"])?,
        f64::from(narrow.sidebar)
    );

    assert_eq!(
        px(text(
            &tokens,
            &["geometryByViewport", "1440x900", "panelBorderWidth"]
        )?)?,
        stroke::INK
    );
    assert_eq!(
        text(&tokens, &["geometryByViewport", "1440x900", "panelRadius"])?,
        format!("{}px", radius::PANEL)
    );
    Ok(())
}
