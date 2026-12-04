//! Inspector view helpers: the right-panel tabs for metadata, character
//! coverage and engine comparison (§5.2–§5.4).
//!
//! Kept separate from the shell (`app.rs`) so each inspector tab is one
//! declarative builder with its own responsibility.

use std::collections::BTreeSet;

use nsh_core::prelude::*;

use super::theme::Theme;
use crate::core::{
    face::Coverage,
    metadata::FontMetadata,
    platform::{Backend, EngineOutcome},
    script::script_line,
};

/// Which right-inspector tab is shown (§5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InspectorTab {
    Meta,
    Glyph,
    Engines,
}

impl InspectorTab {
    const ALL: [Self; 3] = [Self::Meta, Self::Glyph, Self::Engines];

    const fn label(self) -> &'static str {
        match self {
            Self::Meta => "字体信息",
            Self::Glyph => "字符覆盖",
            Self::Engines => "查找对比",
        }
    }
}
pub(super) fn tab_bar(tab: Signal<InspectorTab>, theme: Memo<Theme>) -> impl IntoElement {
    view()
        .flex_row()
        .gap(px(2.0))
        .px(px(18.0))
        .border_b(px(1.0))
        .border_b_color(move || theme.get().border_strong)
        .children(
            InspectorTab::ALL
                .into_iter()
                .map(move |item| tab_button(item, tab, theme)),
        )
}

fn tab_button(
    item: InspectorTab,
    current: Signal<InspectorTab>,
    theme: Memo<Theme>,
) -> impl IntoElement {
    let active = move || current.get() == item;
    view()
        .h(px(36.0))
        .px(px(10.0))
        .items_center()
        .justify_center()
        .border_b(px(2.0))
        .border_b_color(move || {
            if active() {
                theme.get().accent
            } else {
                theme.get().panel
            }
        })
        .on_press(move || current.set(item))
        .test_id(item.label())
        .child(
            text(item.label())
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if active() {
                        theme.get().text
                    } else {
                        theme.get().text_muted
                    }
                }),
        )
}

pub(super) fn metadata_tab(
    metadata: Signal<Option<FontMetadata>>,
    error: Signal<String>,
    theme: Memo<Theme>,
) -> impl IntoElement {
    view().flex_col().gap(px(4.0)).child(dynamic(move || {
        if let Some(meta) = metadata.get() {
            metadata_groups(&meta, theme).into_element()
        } else {
            let message = error.get();
            if message.is_empty() {
                text("读取字体信息…")
                    .text_size(px(14.0))
                    .text_color(move || theme.get().text_muted)
                    .into_element()
            } else {
                text(message)
                    .text_size(px(14.0))
                    .text_color(move || theme.get().red)
                    .into_element()
            }
        }
    }))
}

fn meta_group(
    title: &'static str,
    rows: Vec<(&'static str, String)>,
    theme: Memo<Theme>,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(6.0))
        .child(
            text(title)
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme.get().text_secondary),
        )
        .child(
            view()
                .flex_col()
                .rounded(px(8.0))
                .border(px(1.0))
                .border_color(move || theme.get().border_strong)
                .overflow_hidden()
                .children(
                    rows.into_iter()
                        .map(move |(label, value)| meta_row(label, value, theme)),
                ),
        )
}

fn meta_row(label: &'static str, value: String, theme: Memo<Theme>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .border_b(px(1.0))
        .border_b_color(move || theme.get().border)
        .child(
            view()
                .w(px(124.0))
                .px(px(10.0))
                .py(px(7.0))
                .bg(move || theme.get().inset)
                .child(
                    text(label)
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                ),
        )
        .child(
            view().flex_1().px(px(10.0)).py(px(7.0)).child(
                text(value)
                    .text_size(px(14.0))
                    .text_color(move || theme.get().text_secondary),
            ),
        )
}

fn metadata_groups(meta: &FontMetadata, theme: Memo<Theme>) -> impl IntoElement {
    let mut name_rows: Vec<(&'static str, String)> = Vec::new();
    if !meta.subfamily.is_empty() && !meta.subfamily.eq_ignore_ascii_case("regular") {
        name_rows.push(("字体样式", meta.subfamily.clone()));
    }
    if !meta.full_name.is_empty() && meta.full_name != meta.family {
        name_rows.push(("完整名称", meta.full_name.clone()));
    }
    name_rows.push(("PostScript 名称", or_dash(&meta.postscript_name)));
    name_rows.push(("版本", or_dash(&meta.version)));
    name_rows.push(("设计师", or_dash(&meta.designer)));
    name_rows.push(("厂商", or_dash(&meta.manufacturer)));
    name_rows.push(("许可", or_dash(&meta.license)));
    name_rows.push(("版权", or_dash(&meta.copyright)));

    let weight = meta.weight;
    let face_line = if meta.face_count > 1 {
        format!(
            "第 {} 个，共 {} 个",
            meta.face_index.saturating_add(1),
            meta.face_count
        )
    } else {
        "单个字面".to_owned()
    };
    let font_rows = vec![
        ("字重", format!("{weight}（{}）", weight_cn(weight))),
        ("字形数量", meta.glyph_count.to_string()),
        ("每 em 单位", meta.units_per_em.to_string()),
        ("上伸部", meta.ascender.to_string()),
        ("下伸部", meta.descender.to_string()),
        ("嵌入权限", meta.fs_type.clone()),
        ("文件格式", meta.format.clone()),
        ("字面", face_line),
    ];

    let axes = if meta.axes.is_empty() {
        "—".to_owned()
    } else {
        meta.axes
            .iter()
            .map(|axis| {
                let name = if axis.name.is_empty() {
                    String::new()
                } else {
                    format!("（{}）", axis.name)
                };
                format!(
                    "{} {name}{}–{}（默认 {}）",
                    axis.tag, axis.min, axis.max, axis.default
                )
            })
            .collect::<Vec<_>>()
            .join("、")
    };
    let ext_rows = vec![
        (
            "可变字体",
            if meta.is_variable {
                "可变（fvar）".to_owned()
            } else {
                "静态".to_owned()
            },
        ),
        ("可变轴", axes),
        (
            "颜色字体",
            if meta.color_font {
                "是（COLR/CPAL）".to_owned()
            } else {
                "否".to_owned()
            },
        ),
        (
            "脚本覆盖",
            if meta.scripts.is_empty() {
                "—".to_owned()
            } else {
                meta.scripts.join("、")
            },
        ),
    ];

    view()
        .flex_col()
        .gap(px(8.0))
        .child(meta_group("名称", name_rows, theme))
        .child(meta_group("字体", font_rows, theme))
        .child(meta_group("扩展", ext_rows, theme))
        .child(
            text("信息读取自字体文件；集合字体显示当前字面。")
                .text_size(px(14.0))
                .text_color(move || theme.get().text_muted),
        )
}

#[allow(
    clippy::too_many_lines,
    reason = "one declarative coverage panel: summary, progress bar, missing chips and script line"
)]
pub(super) fn coverage_tab(
    coverage: &Coverage,
    chars: &BTreeSet<char>,
    usage: usize,
    fallbacks: &[crate::core::fallback::GlyphFallback],
    unresolved: &[char],
    theme: Memo<Theme>,
) -> impl IntoElement {
    let requested = coverage.requested;
    let missing = coverage.missing.clone();
    let missing_count = missing.len();
    let covered = requested.saturating_sub(missing_count);
    let percent = covered
        .saturating_mul(100)
        .checked_div(requested)
        .unwrap_or(0);
    let bar_width = f32::from(u16::try_from(percent).unwrap_or(0)) * 3.2;
    let complete = missing_count == 0;
    let scripts = script_line(chars);
    let shown = missing.iter().copied().take(60).collect::<Vec<_>>();
    let overflow = missing_count.saturating_sub(shown.len());
    let fallbacks = fallbacks.to_vec();
    let fallback_count = fallbacks.len();
    let fallback_chars = fallbacks
        .iter()
        .map(|fallback| fallback.chars.len())
        .fold(0_usize, usize::saturating_add);
    let unresolved = unresolved.to_vec();
    let unresolved_count = unresolved.len();
    view()
        .flex_col()
        .gap(px(8.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                    .child(
                        text(format!("主字体覆盖 {covered} / {requested} 个字符"))
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme.get().text),
                    )
                .child(
                    text(if complete {
                        "完整".to_owned()
                    } else {
                        format!("缺 {missing_count} 个")
                    })
                    .text_size(px(14.0))
                    .text_color(move || {
                        if complete {
                            theme.get().green
                        } else {
                            theme.get().orange
                        }
                    }),
                ),
        )
        .child(
            view()
                .h(px(6.0))
                .w_full()
                .rounded(px(3.0))
                .bg(move || theme.get().inset)
                .child(
                    view()
                        .h(px(6.0))
                        .w(px(bar_width))
                        .rounded(px(3.0))
                        .bg(move || {
                            if complete {
                                theme.get().green
                            } else {
                                theme.get().orange
                            }
                        }),
                ),
        )
        .child(when(
            move || !complete,
            move || {
                view()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        text(format!(
                            "逐字回退 {fallback_count} 个字面，补 {fallback_chars} 个字"
                        ))
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text_secondary),
                    )
                    .child(
                        text(if unresolved_count == 0 {
                            "libass 最多使用 10 个 face（含主字体）；当前缺失字已全部补足。"
                                .to_owned()
                        } else {
                            format!(
                                "libass 最多使用 10 个 face（含主字体）；仍有 {unresolved_count} 个字无法补足。"
                            )
                        })
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                    )
                    .child(
                        text("主字体缺失字符")
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme.get().text_secondary),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap(px(4.0))
                            .children(
                                shown
                                    .clone()
                                    .into_iter()
                                    .map(move |c| char_chip(c, theme.get().orange, theme)),
                            )
                            .child(when(
                                move || overflow > 0,
                                move || {
                                    text(format!("+{overflow}"))
                                        .text_size(px(14.0))
                                        .text_color(move || theme.get().text_muted)
                                },
                            )),
                    )
                    .children(fallbacks.clone().into_iter().enumerate().map({
                        let theme = theme;
                        move |(index, fallback)| fallback_block(index, &fallback, theme)
                    }))
                    .child({
                        let unresolved_chips = unresolved.clone();
                        when(
                            move || unresolved_count > 0,
                            move || {
                                let unresolved_chips = unresolved_chips.clone();
                                view()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        text("仍缺字符")
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(move || theme.get().red),
                                    )
                                    .child(
                                        view()
                                            .flex_row()
                                            .gap(px(4.0))
                                            .children(unresolved_chips.into_iter().map(move |c| {
                                                char_chip(c, theme.get().red, theme)
                                            })),
                                    )
                            },
                        )
                    })
            },
        ))
        .child(
            view()
                .flex_col()
                .gap(px(2.0))
                .child(
                    text("包含字符")
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text_secondary),
                )
                .child(
                    text(scripts)
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text),
                )
                .child(
                    text(format!(
                        "统计自该样式的 {usage} 条对白，已去除特效标签。只检查字体是否包含该字符，不检查连字与变体。"
                    ))
                    .text_size(px(14.0))
                    .text_color(move || theme.get().text_muted),
                ),
        )
}

fn char_chip(character: char, color: Rgba, theme: Memo<Theme>) -> impl IntoElement {
    let label = format!("U+{:04X}", u32::from(character));
    view()
        .min_w(px(26.0))
        .h(px(26.0))
        .px(px(6.0))
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .border(px(1.0))
        .border_color(move || theme.get().border)
        .bg(move || theme.get().panel)
        .tooltip(text(label))
        .child(
            text(character.to_string())
                .text_size(px(14.0))
                .text_color(color),
        )
}

fn fallback_block(
    index: usize,
    fallback: &crate::core::fallback::GlyphFallback,
    theme: Memo<Theme>,
) -> impl IntoElement + use<> {
    let family = fallback.face.family.clone();
    let path = fallback.face.display_path();
    let count = fallback.chars.len();
    let shown = fallback.chars.iter().copied().take(24);
    view()
        .flex_col()
        .gap(px(3.0))
        .child(
            text(format!(
                "{}. {family} · {count} 字",
                index.saturating_add(1)
            ))
            .text_size(px(14.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(move || theme.get().text_secondary),
        )
        .child(
            text(path)
                .text_size(px(14.0))
                .text_color(move || theme.get().text_muted),
        )
        .child(
            view().flex_row().gap(px(4.0)).children(
                shown
                    .into_iter()
                    .map(move |c| char_chip(c, theme.get().accent_text, theme)),
            ),
        )
}

pub(super) fn engines_tab(
    engines: Signal<Vec<EngineOutcome>>,
    backend: Signal<Backend>,
    theme: Memo<Theme>,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(6.0))
        .child(
            text("不同查找方式的结果")
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme.get().text_secondary),
        )
        .child(dynamic(move || {
            let current = backend.get();
            view()
                .flex_col()
                .rounded(px(8.0))
                .border(px(1.0))
                .border_color(move || theme.get().border_strong)
                .overflow_hidden()
                .children(engines.get().into_iter().map(move |engine| {
                    let is_current = (engine.label.starts_with("libass")
                        && current == Backend::Platform)
                        || (engine.label.starts_with("VSFilter") && current == Backend::Gdi)
                        || (engine.label.starts_with("fontdb") && current == Backend::FontDb);
                    engine_row(engine, is_current, theme)
                }))
        }))
        .child(
            text(
                "libass 按字体名称和实际用字查找；VSFilter 按编码交给系统，缺字体时可能悄悄换掉。",
            )
            .text_size(px(14.0))
            .text_color(move || theme.get().text_muted),
        )
}

fn engine_row(engine: EngineOutcome, current: bool, theme: Memo<Theme>) -> impl IntoElement {
    let available = engine.available;
    let label = engine.label;
    let note = engine.note;
    let (headline, detail) = if let Some(result) = engine.result {
        (
            format!("{} · {}", result.face.family, result.status.label()),
            result.reason,
        )
    } else if available {
        ("—".to_owned(), note)
    } else {
        ("当前平台不可用".to_owned(), note)
    };
    view()
        .flex_row()
        .items_start()
        .gap(px(10.0))
        .px(px(10.0))
        .py(px(10.0))
        .border_b(px(1.0))
        .border_b_color(move || theme.get().border)
        .bg(move || {
            if current {
                theme.get().accent_weak
            } else {
                theme.get().panel
            }
        })
        .opacity(if available { 1.0 } else { 0.42 })
        .child(
            view().w(px(140.0)).child(
                text(label)
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme.get().text_secondary),
            ),
        )
        .child(
            view()
                .flex_1()
                .flex_col()
                .gap(px(2.0))
                .child(
                    text(headline)
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text_secondary)
                        .truncate(),
                )
                .child(
                    text(detail)
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                ),
        )
        .child(
            view().w(px(40.0)).items_end().child(
                text(if current { "当前" } else { "" })
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme.get().accent_text),
            ),
        )
}

fn or_dash(value: &str) -> String {
    if value.trim().is_empty() {
        "—".to_owned()
    } else {
        value.to_owned()
    }
}

const fn weight_cn(weight: u16) -> &'static str {
    match weight {
        0..=149 => "极细",
        150..=249 => "细体",
        250..=349 => "偏细",
        350..=449 => "常规",
        450..=549 => "中等",
        550..=649 => "半粗",
        650..=749 => "粗体",
        750..=849 => "特粗",
        _ => "黑体",
    }
}
