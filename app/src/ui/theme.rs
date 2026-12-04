//! The application palette: paper panels, ink outlines, blue keycaps and
//! status colors, with a dark counterpart.

use nsh_core::prelude::{Rgba, rgb};

/// One resolved color set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// App background.
    pub background: Rgba,
    /// Card and table surface.
    pub panel: Rgba,
    /// Sidebar surface.
    pub sidebar: Rgba,
    /// A subtle inset surface.
    pub inset: Rgba,
    /// Primary ink text.
    pub text: Rgba,
    /// Ink outline used by panel and dialog borders.
    pub ink: Rgba,
    /// Dark status strip background.
    pub status_bar: Rgba,
    /// Muted text on the dark status strip.
    pub status_bar_text: Rgba,
    /// Secondary text.
    pub text_secondary: Rgba,
    /// Muted text.
    pub text_muted: Rgba,
    /// Hairline border.
    pub border: Rgba,
    /// Strong panel border.
    pub border_strong: Rgba,
    /// Accent surface.
    pub accent: Rgba,
    /// Accent text.
    pub accent_text: Rgba,
    /// Accent-tinted background.
    pub accent_weak: Rgba,
    /// Success / installed.
    pub green: Rgba,
    /// Alias blue.
    pub blue: Rgba,
    /// Fallback amber.
    pub amber: Rgba,
    /// Missing / error red.
    pub red: Rgba,
    /// Glyph orange.
    pub orange: Rgba,
    /// Embedded purple.
    pub purple: Rgba,
    /// Text on a filled accent button.
    pub on_accent: Rgba,
}

const LIGHT: Theme = Theme {
    background: rgb(0x00EE_F2F9),
    panel: rgb(0x00FF_FFFF),
    sidebar: rgb(0x00EE_F2F9),
    inset: rgb(0x00E8_ECF7),
    text: rgb(0x0010_1940),
    ink: rgb(0x0010_1940),
    status_bar: rgb(0x0010_1940),
    status_bar_text: rgb(0x00A8_B3CF),
    text_secondary: rgb(0x0038_445C),
    text_muted: rgb(0x0087_91A8),
    border: rgb(0x00DB_E0ED),
    border_strong: rgb(0x00BE_C5D5),
    accent: rgb(0x0019_57B7),
    accent_text: rgb(0x0019_4C9D),
    accent_weak: rgb(0x00DB_E7FB),
    green: rgb(0x0011_5739),
    blue: rgb(0x0019_4C9D),
    amber: rgb(0x0096_6400),
    red: rgb(0x0096_272F),
    orange: rgb(0x00B5_4708),
    purple: rgb(0x005B_3F9E),
    on_accent: rgb(0x00FF_FFFF),
};

const DARK: Theme = Theme {
    background: rgb(0x0010_141D),
    panel: rgb(0x001D_2433),
    sidebar: rgb(0x0017_1D2A),
    inset: rgb(0x0025_2F3A),
    text: rgb(0x00EE_F3FC),
    ink: rgb(0x0046_5269),
    status_bar: rgb(0x000B_1230),
    status_bar_text: rgb(0x0087_91A8),
    text_secondary: rgb(0x00A0_AEC7),
    text_muted: rgb(0x0064_738D),
    border: rgb(0x0034_3F55),
    border_strong: rgb(0x0046_5269),
    accent: rgb(0x008B_AED3),
    accent_text: rgb(0x00E3_EFFF),
    accent_weak: rgb(0x0029_3E56),
    green: rgb(0x0071_C19A),
    blue: rgb(0x009B_B9DD),
    amber: rgb(0x00F0_C264),
    red: rgb(0x00F8_B7BA),
    orange: rgb(0x00FF_A06A),
    purple: rgb(0x00C3_A6FF),
    on_accent: rgb(0x0013_263C),
};

impl Theme {
    /// The light paper palette.
    #[must_use]
    pub const fn light() -> Self {
        LIGHT
    }

    /// The dark instrument palette.
    #[must_use]
    pub const fn dark() -> Self {
        DARK
    }

    /// Returns the palette for a dark-mode flag.
    #[must_use]
    pub const fn for_dark(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }
}
