//! Main table rendering: summary, header, rows and the compact empty card.
//!
//! Split from the shell so the row layout and the inspector can evolve
//! without growing the shell module.

use nsh_core::prelude::*;

use super::{
    theme::Theme,
    tokens::{Layout, MONO_FAMILY, size as token_size, stroke},
    widgets::icon,
};
use crate::core::font::LookupStatus;
use crate::ui::model::TableRow;

pub(super) fn table_summary(theme: Memo<Theme>, aggregate: Signal<bool>) -> impl IntoElement {
    view()
        .h(px(token_size::SUMMARY))
        .flex_row()
        .items_center()
        .px(px(16.0))
        .bg(move || theme.get().sidebar)
        .border_b(px(stroke::HAIRLINE))
        .border_b_color(move || theme.get().border_strong)
        .child(
            text(move || {
                if aggregate.get() {
                    "全部文件中的字体"
                } else {
                    "字幕中的字体"
                }
            })
            .text_size(px(14.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(move || theme.get().text),
        )
}

pub(super) fn table_view(
    rows: Memo<Vec<TableRow>>,
    aggregate: Signal<bool>,
    selected: Signal<Option<String>>,
    theme: Memo<Theme>,
    layout: Layout,
) -> impl IntoElement {
    let table_body = move || {
        view()
            .flex_1()
            .flex_col()
            .child(table_header(aggregate, theme, layout))
            .child(scroll().flex_1().child(view().flex_col().child(each(
                rows,
                |row| row.key.clone(),
                move |row, _| table_row(row.get(), aggregate.get(), selected, theme, layout),
            ))))
    };
    view().flex_1().flex_col().child(
        when(move || rows.get().is_empty(), move || empty_table(theme)).otherwise(table_body),
    )
}

fn table_header(aggregate: Signal<bool>, theme: Memo<Theme>, layout: Layout) -> impl IntoElement {
    let columns = layout.columns(true);
    let single = layout.columns(false);
    view()
        .h(px(token_size::TABLE_HEAD))
        .flex_row()
        .items_center()
        .px(px(16.0))
        .bg(move || theme.get().sidebar)
        .border_b(px(stroke::INK))
        .border_b_color(move || theme.get().ink)
        .child(
            view().w(px(single.name)).child(
                text("字体")
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme.get().text_secondary),
            ),
        )
        .child(
            view().w(px(single.status)).child(
                text("检查结果")
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme.get().text_secondary),
            ),
        )
        .child(
            view().flex_1().child(
                text("字体文件")
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme.get().text_secondary),
            ),
        )
        .child(
            when(
                move || aggregate.get(),
                move || {
                    view().w(px(columns.used)).child(
                        text("用于")
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme.get().text_secondary),
                    )
                },
            )
            .otherwise(|| ()),
        )
}

#[allow(
    clippy::too_many_lines,
    reason = "one declarative table row: selection strip, name, result, file, copy action and used-in cell"
)]
fn table_row(
    row: TableRow,
    aggregate: bool,
    selected: Signal<Option<String>>,
    theme: Memo<Theme>,
    layout: Layout,
) -> impl IntoElement {
    let columns = layout.columns(aggregate);
    let key = row.key.clone();
    let key_for_bg = row.key.clone();
    let key_for_strip = row.key.clone();
    let selected_bg = selected;
    let used_tooltip = row.used_tooltip();
    let used_label = format!("{} 个", row.used_count());
    let copy_path = row.path.as_ref().map(|path| path.display().to_string());
    let copy_path_for_button = copy_path.clone();
    view()
        .relative()
        .h(px(layout.row))
        .flex_row()
        .items_center()
        .px(px(16.0))
        .py(px(10.0))
        .border_b(px(stroke::HAIRLINE))
        .border_b_color(move || theme.get().border)
        .bg(move || {
            if selected_bg.get().as_deref() == Some(&key_for_bg) {
                theme.get().accent_weak
            } else {
                theme.get().panel
            }
        })
        .on_press(move || selected.set(Some(key.clone())))
        .child(when(
            move || selected_bg.get().as_deref() == Some(&key_for_strip),
            move || {
                view()
                    .absolute()
                    .left(px(0.0))
                    .top(px(0.0))
                    .bottom(px(0.0))
                    .w(px(3.0))
                    .bg(move || theme.get().accent)
            },
        ))
        .child(
            view()
                .w(px(columns.name))
                .flex_col()
                .gap(px(2.0))
                .child(
                    text(row.family)
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text)
                        .truncate(),
                )
                .child(
                    text(row.meta)
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted)
                        .truncate(),
                ),
        )
        .child(
            view()
                .w(px(columns.status))
                .flex_col()
                .gap(px(2.0))
                .child(status_view(row.status, theme))
                .child(
                    text(row.reason)
                        .text_size(px(14.0))
                        .text_color(move || status_reason_color(row.status, theme))
                        .truncate(),
                ),
        )
        .child(
            view()
                .flex_1()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    view()
                        .flex_1()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            text(row.file_name)
                                .text_size(px(14.0))
                                .text_color(move || theme.get().text)
                                .truncate(),
                        )
                        .child(
                            text(row.dir)
                                .font_family(MONO_FAMILY)
                                .text_size(px(14.0))
                                .text_color(move || theme.get().text_muted)
                                .truncate(),
                        ),
                )
                .child(when(copy_path.is_some(), move || {
                    let path = copy_path_for_button.clone();
                    view()
                        .w(px(26.0))
                        .h(px(26.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(4.0))
                        .border(px(stroke::HAIRLINE))
                        .border_color(move || theme.get().border)
                        .bg(move || theme.get().panel)
                        .hover(move |style| style.bg(theme.get().inset))
                        .on_press(move || {
                            if let Some(path) = path.clone() {
                                drop(spawn(async move {
                                    let _ = set_clipboard(path).await;
                                }));
                            }
                        })
                        .child(icon(icon::COPY, 14.0, theme.get().text_muted))
                        .label("复制完整路径")
                })),
        )
        .child(
            when(
                move || aggregate,
                move || {
                    let tooltip = used_tooltip.clone();
                    let label = used_label.clone();
                    view().w(px(columns.used)).child(
                        view().tooltip(text(tooltip)).child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(4.0))
                                .child(icon(icon::FILES, 14.0, theme.get().text_muted))
                                .child(
                                    text(label)
                                        .text_size(px(14.0))
                                        .text_color(move || theme.get().text_muted),
                                ),
                        ),
                    )
                },
            )
            .otherwise(|| ()),
        )
}

fn status_reason_color(status: LookupStatus, theme: Memo<Theme>) -> Rgba {
    if matches!(status, LookupStatus::Glyph | LookupStatus::Missing) {
        theme.get().orange
    } else {
        theme.get().text_muted
    }
}

pub(super) fn status_view(status: LookupStatus, theme: Memo<Theme>) -> impl IntoElement {
    let color = move || status_color_for_status(status, theme);
    view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(view().w(px(6.0)).h(px(6.0)).rounded_full().bg(color))
        .child(
            text(status.label())
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color),
        )
}

fn empty_table(theme: Memo<Theme>) -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .child(
            view()
                .w(px(360.0))
                .items_center()
                .gap(px(4.0))
                .p(px(24.0))
                .rounded(px(12.0))
                .border_1()
                .border_dashed()
                .border_color(move || theme.get().border_strong)
                .bg(move || theme.get().sidebar)
                .child(
                    text("没有符合条件的字体")
                        .text_size(px(16.0))
                        .text_color(move || theme.get().text_secondary),
                )
                .child(
                    text("清除搜索或切换筛选条件")
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                ),
        )
}

pub(super) fn status_color_for_status(status: LookupStatus, theme: Memo<Theme>) -> Rgba {
    let theme = theme.get();
    match status {
        LookupStatus::Installed => theme.green,
        LookupStatus::Alias => theme.blue,
        LookupStatus::Fallback => theme.amber,
        LookupStatus::Missing => theme.red,
        LookupStatus::Glyph => theme.orange,
        LookupStatus::Embedded => theme.purple,
    }
}
