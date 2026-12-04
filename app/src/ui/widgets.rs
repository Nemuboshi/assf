//! Shared tactile widgets: inline SVG icons and the layered keycap used by
//! every toolbar action.
//!
//! The keycap is the preview's `theme.ts` button: a rim gradient, a face
//! gradient, a white inner highlight and a hard 3 px base lip. Views pass a
//! [`KeySkin`] resolved from [`crate::ui::tokens::key_skin`] and never write
//! their own gradients or shadows.

use nsh_core::{
    element::{ImageSrc, svg},
    prelude::*,
};

use super::tokens::{KeySkin, radius, shadow};

/// Lucide-style icons from `design/preview.html`, drawn with `currentColor`.
pub mod icon {
    /// Plus.
    pub const PLUS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"#;
    /// Two arrows in a circle.
    pub const REFRESH: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/></svg>"#;
    /// Magnifier.
    pub const SEARCH: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="11" cy="11" r="6.5"/><path d="M16 16l4 4"/></svg>"#;
    /// Chevron pointing down.
    pub const CHEVRON_DOWN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg>"#;
    /// A shipping box.
    pub const BOX: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8l-9-5-9 5 9 5 9-5z"/><path d="M3 8v8l9 5 9-5V8"/><path d="M12 13v8"/></svg>"#;
    /// Crescent moon.
    pub const MOON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5z"/></svg>"#;
    /// Sun.
    pub const SUN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.4 1.4M17.6 17.6L19 19M19 5l-1.4 1.4M6.4 17.6L5 19"/></svg>"#;
    /// A document.
    pub const FILE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/><path d="M9 13h6M9 17h4"/></svg>"#;
    /// Two stacked documents.
    pub const FILES: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M9 3h7l4 4v11H9z"/><path d="M9 7h4"/><path d="M5 7v12a2 2 0 0 0 2 2h10"/></svg>"#;
    /// Close cross.
    pub const CLOSE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"#;
    /// Copy.
    pub const COPY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/></svg>"#;
    /// Folder.
    pub const FOLDER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>"#;
    /// Check mark.
    pub const CHECK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7"/></svg>"#;
    /// A serif A.
    pub const FONT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M5 19l6-14 6 14"/><path d="M7.5 14h9"/><path d="M4 19h4M16 19h4"/></svg>"#;
    /// Upload arrow into a tray.
    pub const UPLOAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V4"/><path d="M7 9l5-5 5 5"/><path d="M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/></svg>"#;
    /// Checkerboard.
    pub const GRID: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><rect x="4" y="4" width="7" height="7"/><rect x="13" y="4" width="7" height="7"/><rect x="4" y="13" width="7" height="7"/><rect x="13" y="13" width="7" height="7"/></svg>"#;
    /// Arrow up.
    pub const SORT_ASC: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5M6 11l6-6 6 6"/></svg>"#;
    /// Arrow down.
    pub const SORT_DESC: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14M6 13l6 6 6-6"/></svg>"#;
    /// Right arrow.
    pub const ARROW: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h13M14 7l5 5-5 5"/></svg>"#;
    /// External link.
    pub const EXTERNAL: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4h6v6"/><path d="M20 4l-9 9"/><path d="M19 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h5"/></svg>"#;
    /// Shield with a check.
    pub const SHIELD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/><path d="M9 12l2 2 4-4"/></svg>"#;
    /// Information circle.
    pub const INFO: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 8.2v.1"/></svg>"#;
    /// Warning triangle.
    pub const ALERT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4l9 16H3z"/><path d="M12 9v5M12 17.2v.1"/></svg>"#;
}

/// An inline SVG icon at `size` points, painted in `color`.
#[must_use]
pub fn icon(markup: &'static str, size: f32, color: Rgba) -> impl IntoElement {
    svg(ImageSrc::svg_markup(markup))
        .w(px(size))
        .h(px(size))
        .flex_shrink(0.0)
        .text_color(color)
}

/// A toolbar keycap: rim gradient, face gradient, inner highlight and a hard
/// base lip, with an optional leading icon.
pub fn keycap(
    label: &'static str,
    icon_markup: Option<&'static str>,
    skin: KeySkin,
    height: f32,
    horizontal_padding: f32,
    on_press: impl Fn() + 'static,
) -> View {
    let mut face = view()
        .flex_1()
        .h_full()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .px(px(horizontal_padding))
        .rounded(px(radius::KEY_INNER))
        .bg_linear(deg(150.0))
        .gradient_from(skin.face_top)
        .gradient_to(skin.face)
        .shadow(shadow::KEY_HIGHLIGHT);
    if let Some(markup) = icon_markup {
        face = face.child(icon(markup, 16.0, skin.label));
    }
    let face = face.child(
        text(label)
            .text_size(px(14.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(skin.label),
    );
    view()
        .h(px(height))
        .p(px(1.0))
        .rounded(px(radius::KEY))
        .bg_linear(deg(145.0))
        .gradient_from(skin.edge)
        .gradient_to(skin.base)
        .shadow(shadow::key(skin.base))
        .hover(|style| style.brightness(1.035))
        .active(|style| style.translate_y(px(3.0)))
        .on_press(on_press)
        .child(face)
}

/// A square icon-only keycap (titlebar actions).
pub fn icon_button(
    markup: &'static str,
    label: &'static str,
    skin: KeySkin,
    on_press: impl Fn() + 'static,
) -> View {
    view()
        .w(px(32.0))
        .h(px(32.0))
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .hover(|style| style.bg(skin.face))
        .on_press(on_press)
        .child(icon(markup, 16.0, skin.label))
        .label(label)
}
