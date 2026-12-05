//! Shell chrome: title bar, toolbar controls, sidebar rows and the drop zone.
//!
//! These are the app's decorative layer over nsh primitives; state and
//! actions stay in the shell module.

use nsh_core::{element::input, prelude::*};
use std::rc::Rc;

use super::{
    theme::Theme,
    tokens::{KeyVariant, key_skin, radius, shadow, size as token_size, stroke},
    widgets::{icon, keycap},
};
use crate::core::{font::LookupStatus, platform::Backend};
use crate::ui::model::{Counts, Filter, LoadedDoc};

pub(super) fn brand_mark(theme: Memo<Theme>, dark: Signal<bool>) -> impl IntoElement {
    dynamic(move || {
        let skin = key_skin(KeyVariant::Primary, dark.get());
        view()
            .w(px(26.0))
            .h(px(26.0))
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .bg_linear(deg(150.0))
            .gradient_from(skin.face_top)
            .gradient_to(skin.face)
            .border(px(stroke::INK))
            .border_color(move || theme.get().ink)
            .shadow(shadow::key(skin.base))
            .child(icon(icon::FONT, 14.0, skin.label))
            .into_element()
    })
}

pub(super) fn toggle_theme_button(
    dark: Signal<bool>,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let press = Rc::new(on_press);
    view()
        .w(px(32.0))
        .h(px(32.0))
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .hover(move |style| style.bg(theme.get().accent_weak))
        .active(move |style| style.bg(theme.get().inset))
        .on_press(move || press())
        .child(dynamic(move || {
            let markup = if dark.get() { icon::SUN } else { icon::MOON };
            icon(markup, 16.0, theme.get().text_secondary).into_element()
        }))
        .label("切换浅色/深色")
        .test_id("theme-toggle")
}

pub(super) fn reactive_key_button(
    label: &'static str,
    icon_markup: Option<&'static str>,
    variant: KeyVariant,
    dark: Signal<bool>,
    enabled: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let enabled = Rc::new(enabled);
    let press = Rc::new(on_press);
    dynamic(move || {
        let available = enabled();
        let skin = key_skin(variant, dark.get());
        let press = Rc::clone(&press);
        keycap(label, icon_markup, skin, token_size::KEY, 14.0, move || {
            press();
        })
        .disabled(!available)
        .opacity(if available { 1.0 } else { 0.5 })
        .test_id(label)
        .into_element()
    })
}

pub(super) fn search_field(
    query: Signal<String>,
    theme: Memo<Theme>,
    width: f32,
) -> impl IntoElement {
    view()
        .w(px(width))
        .h(px(token_size::CONTROL))
        .flex_row()
        .items_center()
        .gap(px(7.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .border(px(stroke::HAIRLINE))
        .border_color(move || theme.get().border_strong)
        .bg(move || theme.get().panel)
        .child(icon(icon::SEARCH, 16.0, theme.get().text_muted))
        .child(
            input()
                .flex_1()
                .h_full()
                .border(px(0.0))
                .bg(move || theme.get().panel)
                .text_size(px(14.0))
                .text_color(move || theme.get().text)
                .value(move || query.get())
                .placeholder("搜索字体或文件")
                .test_id("search")
                .on_change(move |value: &str| query.set(value.to_owned())),
        )
}

const fn backend_copy(backend: Backend) -> (&'static str, &'static str, &'static str) {
    match backend {
        Backend::Platform => (
            "按 libass 查找",
            "与 mpv、PotPlayer 等播放器一致，按字幕实际用字逐字回退",
            "推荐",
        ),
        Backend::Gdi => (
            "按 VSFilter（GDI）查找",
            "模拟 DirectVobSub / xy-VSFilter：按编码选字，缺字体时静默替换",
            "仅 Windows",
        ),
        Backend::FontDb => (
            "只使用 fontdb",
            "便携字体索引，不依赖系统 provider，找不到时不回退",
            "通用",
        ),
    }
}

pub(super) fn backend_picker(
    backend: Signal<Backend>,
    dark: Signal<bool>,
    theme: Memo<Theme>,
    open: Signal<bool>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let press = Rc::new(on_press);
    dynamic(move || {
        let skin = key_skin(KeyVariant::Outline, dark.get());
        let press = Rc::clone(&press);
        view()
            .h(px(token_size::KEY))
            .p(px(1.0))
            .rounded(px(radius::KEY))
            .bg_linear(deg(145.0))
            .gradient_from(skin.edge)
            .gradient_to(skin.base)
            .shadow(shadow::key(skin.base))
            .hover(|style| style.brightness(1.035))
            .active(|style| style.translate_y(px(3.0)))
            .on_press(move || press())
            .child(
                view()
                    .h_full()
                    .px(px(12.0))
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .rounded(px(radius::KEY_INNER))
                    .bg_linear(deg(150.0))
                    .gradient_from(skin.face_top)
                    .gradient_to(skin.face)
                    .child(
                        text(backend.get().display_label())
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(skin.label),
                    )
                    .child(icon(icon::CHEVRON_DOWN, 12.0, theme.get().text_muted)),
            )
            .label(if open.get() {
                "关闭查找方式菜单"
            } else {
                "选择查找方式"
            })
            .test_id("backend-picker")
            .into_element()
    })
}

pub(super) fn backend_menu_item(
    item: Backend,
    current: Signal<Backend>,
    available: Signal<bool>,
    theme: Memo<Theme>,
    on_pick: impl Fn(Backend) + 'static,
) -> impl IntoElement {
    let pick = Rc::new(on_pick);
    dynamic(move || {
        let active = current.get() == item;
        let enabled = item == Backend::FontDb || available.get();
        let (title, description, hint) = backend_copy(item);
        let pick = Rc::clone(&pick);
        view()
            .p(px(10.0))
            .flex_row()
            .gap(px(10.0))
            .rounded(px(8.0))
            .bg(move || {
                if active {
                    theme.get().accent_weak
                } else {
                    theme.get().panel
                }
            })
            .hover(move |style| style.bg(theme.get().inset))
            .opacity(if enabled { 1.0 } else { 0.42 })
            .disabled(!enabled)
            .on_press(move || {
                if enabled {
                    pick(item);
                }
            })
            .child(
                view()
                    .w(px(16.0))
                    .h(px(16.0))
                    .mt(px(2.0))
                    .rounded(px(8.0))
                    .border(px(stroke::HAIRLINE))
                    .border_color(move || theme.get().border_strong)
                    .items_center()
                    .justify_center()
                    .bg(move || {
                        if active {
                            theme.get().accent
                        } else {
                            theme.get().panel
                        }
                    })
                    .child(when(
                        move || active,
                        move || {
                            view()
                                .w(px(5.0))
                                .h(px(5.0))
                                .rounded(px(3.0))
                                .bg(move || theme.get().panel)
                        },
                    )),
            )
            .child(
                view()
                    .flex_1()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                text(title)
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme.get().text),
                            )
                            .child(
                                text(hint)
                                    .text_size(px(14.0))
                                    .text_color(move || theme.get().text_muted),
                            ),
                    )
                    .child(
                        text(description)
                            .text_size(px(14.0))
                            .text_color(move || theme.get().text_muted),
                    ),
            )
            .child(dynamic(move || {
                let color = if active {
                    theme.get().accent_text
                } else {
                    theme.get().text_muted
                };
                text(if active { "当前" } else { "" })
                    .text_size(px(14.0))
                    .text_color(color)
                    .into_element()
            }))
            .into_element()
    })
}

/// The backend chooser popover: a full-window scrim with the list at the
/// toolbar's right edge. It closes on a scrim press or after a pick.
pub(super) fn backend_menu(
    backend: Signal<Backend>,
    platform_available: Signal<bool>,
    gdi_available: Signal<bool>,
    theme: Memo<Theme>,
    on_pick: impl Fn(Backend) + 'static,
    on_close: impl Fn() + 'static,
) -> impl IntoElement {
    let pick = Rc::new(on_pick);
    let close = Rc::new(on_close);
    view().absolute().inset_0().on_press(move || close()).child(
        view()
            .absolute()
            .top(px(122.0))
            .right(px(16.0))
            .w(px(440.0))
            .p(px(6.0))
            .flex_col()
            .rounded(px(14.0))
            .border(px(stroke::INK))
            .border_color(move || theme.get().ink)
            .bg(move || theme.get().panel)
            .shadow(shadow::OVERLAY)
            .child(
                text("查找方式")
                    .px(px(10.0))
                    .py(px(8.0))
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme.get().text_secondary),
            )
            .child(backend_menu_item(
                Backend::Platform,
                backend,
                platform_available,
                theme,
                {
                    let pick = Rc::clone(&pick);
                    move |backend| pick(backend)
                },
            ))
            .child(backend_menu_item(
                Backend::Gdi,
                backend,
                gdi_available,
                theme,
                {
                    let pick = Rc::clone(&pick);
                    move |backend| pick(backend)
                },
            ))
            .child(backend_menu_item(
                Backend::FontDb,
                backend,
                platform_available,
                theme,
                move |backend| pick(backend),
            ))
            .child(
                text("切换只影响检查结果，不修改字幕文件。")
                    .px(px(10.0))
                    .py(px(8.0))
                    .text_size(px(14.0))
                    .text_color(move || theme.get().text_muted),
            ),
    )
}

pub(super) fn mode_button(
    label: &'static str,
    all: bool,
    aggregate: Signal<bool>,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .h(px(24.0))
        .px(px(8.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(move || {
            if aggregate.get() == all {
                theme.get().panel
            } else {
                theme.get().inset
            }
        })
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if aggregate.get() == all {
                        theme.get().text
                    } else {
                        theme.get().text_muted
                    }
                }),
        )
}

pub(super) fn aggregate_row(
    docs: Signal<Vec<LoadedDoc>>,
    aggregate: Signal<bool>,
    counts: Memo<Counts>,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .p(px(10.0))
        .flex_col()
        .gap(px(4.0))
        .rounded(px(12.0))
        .border(px(2.0))
        .border_color(move || {
            if aggregate.get() {
                theme.get().accent
            } else {
                theme.get().border_strong
            }
        })
        .bg(move || theme.get().panel)
        .on_press(on_press)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(icon(icon::FILES, 16.0, theme.get().accent_text))
                .child(
                    text("全部文件")
                        .flex_1()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text),
                )
                .child(
                    text(move || docs.get().len().to_string())
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                ),
        )
        .child(
            text(move || {
                let counts = counts.get();
                if counts.fallback == 0 && counts.glyph == 0 {
                    format!("{} 个字体 · 全部已安装", counts.all)
                } else {
                    format!(
                        "{} 个字体 · {} 个未安装 · {} 个缺字",
                        counts.all, counts.fallback, counts.glyph
                    )
                }
            })
            .text_size(px(14.0))
            .text_color(move || theme.get().text_muted),
        )
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "the Ui is a cheap cloneable handle that each reactive row captures for its own press handler"
)]
pub(super) fn doc_row(
    loaded: LoadedDoc,
    index: usize,
    aggregate: Signal<bool>,
    active: Signal<Option<usize>>,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let is_active = computed(move || !aggregate.get() && active.get() == Some(index));
    let title = loaded.doc.file_name.clone();
    let total = loaded.results.len();
    let missing = loaded
        .results
        .iter()
        .filter(|result| {
            matches!(
                result.status,
                LookupStatus::Fallback | LookupStatus::Missing
            )
        })
        .count();
    let glyph = loaded
        .results
        .iter()
        .filter(|result| result.status == LookupStatus::Glyph)
        .count();
    let meta = if missing == 0 && glyph == 0 {
        format!("{total} 个字体 · 全部已安装")
    } else {
        let mut bits = vec![format!("{total} 个字体")];
        if missing > 0 {
            bits.push(format!("{missing} 个未安装"));
        }
        if glyph > 0 {
            bits.push(format!("{glyph} 个缺字"));
        }
        bits.join(" · ")
    };
    let test_id = format!("doc-{index}");
    view()
        .p(px(10.0))
        .flex_col()
        .gap(px(4.0))
        .rounded(px(12.0))
        .border(px(2.0))
        .border_color(move || {
            if is_active.get() {
                theme.get().accent
            } else {
                theme.get().sidebar
            }
        })
        .bg(move || {
            if is_active.get() {
                theme.get().panel
            } else {
                theme.get().sidebar
            }
        })
        .test_id(&test_id)
        .on_press(on_press)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(icon(icon::FILE, 16.0, theme.get().text_muted))
                .child(
                    text(title)
                        .flex_1()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text)
                        .truncate(),
                ),
        )
        .child(
            text(meta)
                .text_size(px(14.0))
                .text_color(move || theme.get().text_muted),
        )
}

pub(super) fn filter_button(
    filter: Filter,
    current: Signal<Filter>,
    counts: Memo<Counts>,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .h(px(32.0))
        .px(px(10.0))
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .rounded(px(8.0))
        .bg(move || {
            if current.get() == filter {
                theme.get().accent_weak
            } else {
                theme.get().sidebar
            }
        })
        .test_id(filter.label())
        .on_press(on_press)
        .child(
            view()
                .w(px(6.0))
                .h(px(6.0))
                .rounded_full()
                .bg(move || status_color(filter, theme)),
        )
        .child(
            text(filter.label())
                .text_size(px(14.0))
                .text_color(move || {
                    if current.get() == filter {
                        theme.get().accent_text
                    } else {
                        theme.get().text_secondary
                    }
                }),
        )
        .child(view().flex_1())
        .child(
            text(move || counts.get().for_filter(filter).to_string())
                .text_size(px(14.0))
                .text_color(move || theme.get().text_muted),
        )
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "the Ui is a cheap cloneable handle that the drop zone and its button each capture"
)]
pub(super) fn drop_zone(
    theme: Memo<Theme>,
    dark: Signal<bool>,
    on_zone: impl Fn() + 'static,
    on_button: impl Fn() + 'static,
    on_demo: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p(px(28.0))
        .child(
            view()
                .w_full()
                .max_w(px(680.0))
                .items_center()
                .gap(px(9.0))
                .px(px(24.0))
                .py(px(38.0))
                .rounded(px(radius::PANEL))
                .border(px(2.0))
                .border_dashed()
                .border_color(move || theme.get().border_strong)
                .bg(move || theme.get().panel)
                .shadow(shadow::PANEL)
                .hover(move |style| style.border_color(theme.get().accent))
                .on_press(on_zone)
                .child(
                    view()
                        .w(px(64.0))
                        .h(px(64.0))
                        .mb(px(2.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(16.0))
                        .bg_linear(deg(150.0))
                        .gradient_from(key_skin(KeyVariant::Secondary, false).face_top)
                        .gradient_to(key_skin(KeyVariant::Secondary, false).face)
                        .border(px(stroke::INK))
                        .border_color(move || theme.get().ink)
                        .shadow(shadow::key(key_skin(KeyVariant::Secondary, false).base))
                        .child(icon(icon::UPLOAD, 27.0, theme.get().accent_text)),
                )
                .child(
                    text("拖入字幕，检查字体")
                        .text_size(px(24.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text),
                )
                .child(
                    text("支持 .ass / .ssa")
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                )
                .child(view().mt(px(4.0)).child(reactive_key_button(
                    "选择字幕文件",
                    None,
                    KeyVariant::Primary,
                    dark,
                    || true,
                    on_button,
                )))
                .child(
                    view()
                        .px(px(4.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .hover(move |style| style.bg(theme.get().accent_weak))
                        .on_press(on_demo)
                        .child(
                            text("没有字幕？打开示例")
                                .text_size(px(14.0))
                                .text_color(move || theme.get().accent_text),
                        ),
                ),
        )
}

pub(super) fn status_color(filter: Filter, theme: Memo<Theme>) -> Rgba {
    let theme = theme.get();
    match filter {
        Filter::All => theme.text_muted,
        Filter::Installed => theme.green,
        Filter::Alias => theme.blue,
        Filter::Fallback => theme.amber,
        Filter::Glyph => theme.orange,
        Filter::Embedded => theme.purple,
    }
}
