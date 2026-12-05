//! The inspector's type-preview card: sample text, size and background.
//!
//! The card is one narrow widget: it owns the preview signals and the
//! controls that change them, so the inspector composes it without knowing
//! how the sample is drawn.

use nsh_core::{element::input, prelude::*};

use super::{
    theme::Theme,
    tokens::{size as token_size, stroke},
    widgets::icon,
};
use crate::core::metadata::FontMetadata;

/// Preview background choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewBg {
    Light,
    Dark,
    Grid,
}

impl PreviewBg {
    const fn next(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Grid,
            Self::Grid => Self::Light,
        }
    }
}

/// The preview card's state. The writable fields are shared with the shell's
/// detail effects; size and background stay private to this module.
#[derive(Clone, Copy)]
pub(super) struct PreviewState {
    pub(super) family: Signal<String>,
    pub(super) error: Signal<String>,
    pub(super) note: Signal<String>,
    pub(super) text: Signal<String>,
    size: Signal<f32>,
    bg: Signal<PreviewBg>,
    pub(super) metadata: Signal<Option<FontMetadata>>,
    pub(super) metadata_error: Signal<String>,
}

impl PreviewState {
    pub(super) fn new() -> Self {
        Self {
            family: signal(String::new()),
            error: signal(String::new()),
            note: signal(String::new()),
            text: signal(String::from("Aa 永字八法 123")),
            size: signal(28.0_f32),
            bg: signal(PreviewBg::Light),
            metadata: signal(None::<FontMetadata>),
            metadata_error: signal(String::new()),
        }
    }
}

/// The sample card: the preview surface and its text/size/background bar.
pub(super) fn card(preview: PreviewState, theme: Memo<Theme>) -> impl IntoElement {
    view()
        .mx(px(18.0))
        .mt(px(12.0))
        .rounded(px(12.0))
        .border(px(stroke::HAIRLINE))
        .border_color(move || theme.get().border_strong)
        .overflow_hidden()
        .bg(move || theme.get().inset)
        .child(
            view()
                .h(px(token_size::PREVIEW))
                .w_full()
                .relative()
                .overflow_hidden()
                .items_center()
                .justify_center()
                .p(px(16.0))
                .bg(move || preview_bg_color(preview.bg.get(), theme))
                .child(when(
                    move || preview.bg.get() == PreviewBg::Grid,
                    move || checker_background(theme),
                ))
                .child(
                    text(move || preview.text.get())
                        .text_size(move || px(preview.size.get()))
                        .font_family(move || SharedString::from(preview.family.get()))
                        .text_color(move || preview_fg_color(preview.bg.get(), theme)),
                ),
        )
        .child(
            view()
                .h(px(44.0))
                .px(px(10.0))
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .border_t(px(stroke::HAIRLINE))
                .border_t_color(move || theme.get().border)
                .bg(move || theme.get().panel)
                .child(
                    input()
                        .flex_1()
                        .h_full()
                        .border(px(0.0))
                        .bg(move || theme.get().panel)
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text)
                        .value(move || preview.text.get())
                        .placeholder("预览文字")
                        .on_change(move |value: &str| preview.text.set(value.to_owned())),
                )
                .child(size_button("−", -4.0_f32, preview, theme))
                .child(
                    text(move || format!("{:.0}", preview.size.get()))
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                )
                .child(size_button("+", 4.0_f32, preview, theme))
                .child(view().flex_1())
                .child(bg_cycle_button(preview, theme)),
        )
}

fn size_button(
    label: &'static str,
    delta: f32,
    preview: PreviewState,
    theme: Memo<Theme>,
) -> impl IntoElement {
    view()
        .w(px(28.0))
        .h(px(28.0))
        .items_center()
        .justify_center()
        .rounded(px(7.0))
        .border_1()
        .border_color(move || theme.get().border_strong)
        .on_press(move || {
            preview.size.update(|value| {
                *value = (*value + delta).clamp(16.0, 64.0);
            });
        })
        .child(
            text(label)
                .text_size(px(14.0))
                .text_color(move || theme.get().text),
        )
}

fn bg_cycle_button(preview: PreviewState, theme: Memo<Theme>) -> impl IntoElement {
    view()
        .w(px(26.0))
        .h(px(26.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .hover(move |style| style.bg(theme.get().inset))
        .on_press(move || {
            let next = preview.bg.get().next();
            preview.bg.set(next);
        })
        .child(dynamic(move || {
            let markup = match preview.bg.get() {
                PreviewBg::Light => icon::GRID,
                PreviewBg::Dark => icon::SUN,
                PreviewBg::Grid => icon::MOON,
            };
            icon(markup, 15.0, theme.get().text_muted).into_element()
        }))
        .label("切换预览背景")
}

fn checker_background(theme: Memo<Theme>) -> impl IntoElement {
    view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .w_full()
        .h_full()
        .children((0..5).map(move |row| {
            view().flex_row().children((0..10).map(move |col| {
                let dark = ((row ^ col) & 1) == 1;
                view().w(px(40.0)).h(px(30.0)).bg(move || {
                    if dark {
                        theme.get().inset
                    } else {
                        theme.get().panel
                    }
                })
            }))
        }))
}

fn preview_bg_color(bg: PreviewBg, theme: Memo<Theme>) -> Rgba {
    let theme = theme.get();
    match bg {
        PreviewBg::Light | PreviewBg::Grid => theme.panel,
        PreviewBg::Dark => theme.text,
    }
}

fn preview_fg_color(bg: PreviewBg, theme: Memo<Theme>) -> Rgba {
    let theme = theme.get();
    match bg {
        PreviewBg::Light | PreviewBg::Grid => theme.text,
        PreviewBg::Dark => theme.panel,
    }
}
