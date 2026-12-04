//! Design tokens measured from `design/preview.html` and mirrored by
//! `src/ui/theme.ts`.
//!
//! The numbers here are the design contract, not preferences: change them only
//! together with a fresh `app/tests/visual/contract/tokens.json`, which
//! `tests/visual_contract.rs` checks. Views compose these tokens instead of
//! writing their own colors, gaps, radii or shadows.

use nsh_core::prelude::{BoxShadow, Points, Rgba, rgb, rgba};

/// The typography floor: no UI copy below this size (preview §7.1).
pub const MIN_FONT: f32 = 14.0;

/// The monospace family for paths.
#[cfg(target_os = "windows")]
pub const MONO_FAMILY: &str = "Consolas";
/// The monospace family for paths.
#[cfg(target_os = "macos")]
pub const MONO_FAMILY: &str = "SF Mono";
/// The monospace family for paths.
#[cfg(target_os = "linux")]
pub const MONO_FAMILY: &str = "DejaVu Sans Mono";
/// The monospace family for paths.
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
pub const MONO_FAMILY: &str = "monospace";

/// The operating system name shown in the status bar.
#[must_use]
pub const fn os_label() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Windows"
    }
    #[cfg(target_os = "macos")]
    {
        "macOS"
    }
    #[cfg(target_os = "linux")]
    {
        "Linux"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        "Desktop"
    }
}

/// Layout heights, widths and paddings.
pub mod size {
    /// Native title bar row.
    pub const TITLE_BAR: f32 = 50.0;
    /// Toolbar row.
    pub const TOOL_BAR: f32 = 64.0;
    /// Summary row above the table.
    pub const SUMMARY: f32 = 44.0;
    /// Sticky table header.
    pub const TABLE_HEAD: f32 = 40.0;
    /// Table row at the default density.
    pub const ROW: f32 = 68.0;
    /// Bottom status strip.
    pub const STATUS_BAR: f32 = 36.0;
    /// Wide-window sidebar.
    pub const SIDEBAR: f32 = 236.0;
    /// Wide-window inspector.
    pub const INSPECTOR: f32 = 372.0;
    /// Workspace padding on a wide window.
    pub const WORKSPACE_PAD_Y: f32 = 12.0;
    /// Workspace horizontal padding on a wide window.
    pub const WORKSPACE_PAD_X: f32 = 14.0;
    /// Gap between workspace panes on a wide window.
    pub const WORKSPACE_GAP: f32 = 12.0;
    /// Search field on a wide window.
    pub const SEARCH: f32 = 250.0;
    /// Toolbar control height.
    pub const CONTROL: f32 = 36.0;
    /// Keycap height (toolbar).
    pub const KEY: f32 = 36.0;
    /// Preview surface.
    pub const PREVIEW: f32 = 170.0;
    /// Inspector tab row.
    pub const TAB: f32 = 36.0;
    /// Compact row used from the title bar's deep/shallow switch.
    pub const SWITCH_W: f32 = 190.0;
    /// Switch housing height.
    pub const SWITCH_H: f32 = 76.0;
}

/// Corner radii (preview §7.3 / `theme.ts` `radius`).
pub mod radius {
    /// Keycap.
    pub const KEY: f32 = 10.0;
    /// Keycap face (one pixel inside the rim).
    pub const KEY_INNER: f32 = 9.0;
    /// Panel cards.
    pub const PANEL: f32 = 16.0;
    /// Wells and inset groups.
    pub const WELL: f32 = 14.0;
    /// Switch housing.
    pub const SWITCH: f32 = 26.0;
    /// Switch cap.
    pub const SWITCH_FACE: f32 = 18.0;
    /// Pills (counts).
    pub const PILL: f32 = 999.0;
}

/// Border widths (preview §7.3).
pub mod stroke {
    /// Hairline separators.
    pub const HAIRLINE: f32 = 1.0;
    /// Ink outline around panels and dialogs.
    pub const INK: f32 = 2.0;
    /// Keycap rim.
    pub const RIM: f32 = 1.0;
}

/// Soft panel and dialog shadows, and the hard keycap shadow.
pub mod shadow {
    use super::{BoxShadow, Points, Rgba, rgba};

    const fn layer(
        offset_x: f32,
        offset_y: f32,
        blur: f32,
        spread: f32,
        color: u32,
        inset: bool,
    ) -> BoxShadow {
        BoxShadow {
            offset_x: Points(offset_x),
            offset_y: Points(offset_y),
            blur: Points(blur),
            spread: Points(spread),
            color: rgba(color).to_packed(),
            inset,
        }
    }

    /// Paper panels: a 4 px hard lip plus ambient depth.
    pub const PANEL: [BoxShadow; 2] = [
        layer(0.0, 4.0, 0.0, 0.0, 0x1019_4024, false),
        layer(0.0, 12.0, 30.0, 0.0, 0x1019_401a, false),
    ];

    /// The native window card (preview `.window`): 10 px lip and 26 px halo.
    pub const WINDOW: [BoxShadow; 2] = [
        layer(0.0, 10.0, 0.0, 0.0, 0x1019_401a, false),
        layer(0.0, 26.0, 70.0, 0.0, 0x1019_4038, false),
    ];

    /// Menus, tooltips and dialogs.
    pub const OVERLAY: [BoxShadow; 2] = [
        layer(0.0, 6.0, 0.0, 0.0, 0x1019_401f, false),
        layer(0.0, 20.0, 50.0, 0.0, 0x1019_4038, false),
    ];

    /// The white hairline highlight inside a keycap face.
    pub const KEY_HIGHLIGHT: [BoxShadow; 1] = [layer(0.0, 1.0, 0.0, 0.0, 0xffff_ff80, true)];

    /// A keycap's two layers: the inner highlight and the hard base lip.
    #[must_use]
    pub const fn key(base: Rgba) -> [BoxShadow; 2] {
        [
            BoxShadow {
                offset_x: Points(0.0),
                offset_y: Points(1.0),
                blur: Points(0.0),
                spread: Points(0.0),
                color: rgba(0xFFFF_FF80).to_packed(),
                inset: true,
            },
            BoxShadow {
                offset_x: Points(0.0),
                offset_y: Points(3.0),
                blur: Points(0.0),
                spread: Points(0.0),
                color: base.to_packed(),
                inset: false,
            },
        ]
    }
}

/// Which tactile keycap to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyVariant {
    /// Saturated blue hardware: the primary action.
    Primary,
    /// Pale blue paper: the default toolbar action.
    Secondary,
    /// Paper with an ink rim: neutral actions.
    Outline,
    /// Text-only navigation.
    Ghost,
}

/// The layered colors of one keycap, resolved for light or dark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeySkin {
    /// Rim gradient start.
    pub edge: Rgba,
    /// Rim gradient end, also the hard bottom shadow.
    pub base: Rgba,
    /// Face gradient start.
    pub face_top: Rgba,
    /// Face gradient end.
    pub face: Rgba,
    /// Label and icon color.
    pub label: Rgba,
}

const fn skin(edge: u32, base: u32, face_top: u32, face: u32, label: u32) -> KeySkin {
    KeySkin {
        edge: rgb(edge),
        base: rgb(base),
        face_top: rgb(face_top),
        face: rgb(face),
        label: rgb(label),
    }
}

/// Resolves a keycap skin for the current appearance.
#[must_use]
pub const fn key_skin(variant: KeyVariant, dark: bool) -> KeySkin {
    match (variant, dark) {
        (KeyVariant::Primary, false) => skin(
            0x0017_4DA3,
            0x0012_458E,
            0x0034_74C8,
            0x0019_57B7,
            0x00FF_FFFF,
        ),
        (KeyVariant::Primary, true) => skin(
            0x007B_9DC2,
            0x0049_6888,
            0x00C0_D7F1,
            0x008B_AED3,
            0x0013_263C,
        ),
        (KeyVariant::Secondary, false) => skin(
            0x009B_B6E0,
            0x00A7_C0E3,
            0x00F0_F5FF,
            0x00DB_E7FB,
            0x0019_4C9D,
        ),
        (KeyVariant::Secondary, true) => skin(
            0x0060_7E9E,
            0x001B_2B3E,
            0x003B_5470,
            0x0029_3E56,
            0x00E3_EFFF,
        ),
        (KeyVariant::Outline, false) => skin(
            0x009B_AECB,
            0x00B5_C3D8,
            0x00FD_FDFF,
            0x00EE_F2F9,
            0x001C_263B,
        ),
        (KeyVariant::Outline, true) => skin(
            0x0068_7C91,
            0x0017_212B,
            0x0034_4351,
            0x0025_2F3A,
            0x00EE_F3FC,
        ),
        (KeyVariant::Ghost, false) => skin(
            0x0000_0000,
            0x0000_0000,
            0x0000_0000,
            0x0000_0000,
            0x0025_549C,
        ),
        (KeyVariant::Ghost, true) => skin(
            0x0000_0000,
            0x0000_0000,
            0x0000_0000,
            0x0000_0000,
            0x00AD_C8EC,
        ),
    }
}

/// Table column widths for one viewport band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    /// Font / style column.
    pub name: f32,
    /// Result column.
    pub status: f32,
    /// “Used in” column in aggregate mode.
    pub used: f32,
}

/// The responsive layout resolved from the window size (preview §8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// Sidebar width; zero hides it.
    pub sidebar: f32,
    /// Inspector width; zero hides it.
    pub inspector: f32,
    /// Workspace padding (vertical).
    pub pad_y: f32,
    /// Workspace padding (horizontal).
    pub pad_x: f32,
    /// Gap between the workspace panes.
    pub gap: f32,
    /// Search field width; zero hides it.
    pub search: f32,
    /// Row height.
    pub row: f32,
    /// Columns in single-file mode.
    pub single: Columns,
    /// Columns in aggregate mode (includes `used`).
    pub aggregate: Columns,
}

impl Layout {
    /// Resolves the layout for a window size in points.
    #[must_use]
    pub const fn for_window(width: f32, height: f32) -> Self {
        let row = if height <= 840.0 { 64.0 } else { size::ROW };
        if width > 1360.0 {
            Self {
                sidebar: size::SIDEBAR,
                inspector: size::INSPECTOR,
                pad_y: size::WORKSPACE_PAD_Y,
                pad_x: size::WORKSPACE_PAD_X,
                gap: size::WORKSPACE_GAP,
                search: size::SEARCH,
                row,
                single: Columns {
                    name: 190.0,
                    status: 210.0,
                    used: 0.0,
                },
                aggregate: Columns {
                    name: 180.0,
                    status: 200.0,
                    used: 84.0,
                },
            }
        } else if width > 1100.0 {
            Self {
                sidebar: 214.0,
                inspector: 330.0,
                pad_y: 10.0,
                pad_x: 10.0,
                gap: 10.0,
                search: 210.0,
                row,
                single: Columns {
                    name: 175.0,
                    status: 195.0,
                    used: 0.0,
                },
                aggregate: Columns {
                    name: 160.0,
                    status: 185.0,
                    used: 76.0,
                },
            }
        } else if width > 820.0 {
            Self {
                sidebar: 214.0,
                inspector: 0.0,
                pad_y: 10.0,
                pad_x: 10.0,
                gap: 10.0,
                search: 210.0,
                row,
                single: Columns {
                    name: 190.0,
                    status: 220.0,
                    used: 0.0,
                },
                aggregate: Columns {
                    name: 180.0,
                    status: 200.0,
                    used: 76.0,
                },
            }
        } else {
            Self {
                sidebar: 0.0,
                inspector: 0.0,
                pad_y: 10.0,
                pad_x: 10.0,
                gap: 10.0,
                search: 0.0,
                row,
                single: Columns {
                    name: 150.0,
                    status: 180.0,
                    used: 0.0,
                },
                aggregate: Columns {
                    name: 145.0,
                    status: 170.0,
                    used: 68.0,
                },
            }
        }
    }

    /// Whether the sidebar fits.
    #[must_use]
    pub const fn shows_sidebar(&self) -> bool {
        self.sidebar > 0.0
    }

    /// Whether the inspector fits.
    #[must_use]
    pub const fn shows_inspector(&self) -> bool {
        self.inspector > 0.0
    }

    /// The table columns for a mode.
    #[must_use]
    pub const fn columns(&self, aggregate: bool) -> Columns {
        if aggregate {
            self.aggregate
        } else {
            self.single
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{KeyVariant, Layout, key_skin};
    use nsh_core::prelude::rgb;

    #[test]
    fn wide_window_matches_the_contract() {
        let layout = Layout::for_window(1440.0, 900.0);
        assert_eq!(layout.sidebar, 236.0);
        assert_eq!(layout.inspector, 372.0);
        assert_eq!(layout.pad_x, 14.0);
        assert_eq!(layout.search, 250.0);
        assert_eq!(layout.row, 68.0);
        assert_eq!(layout.single.name, 190.0);
        assert_eq!(layout.aggregate.used, 84.0);
    }

    #[test]
    fn medium_window_narrows_the_panes() {
        let layout = Layout::for_window(1200.0, 800.0);
        assert_eq!(layout.sidebar, 214.0);
        assert_eq!(layout.inspector, 330.0);
        assert_eq!(layout.pad_x, 10.0);
        assert_eq!(layout.search, 210.0);
        assert_eq!(layout.row, 64.0);
        assert_eq!(layout.aggregate.name, 160.0);
    }

    #[test]
    fn narrow_window_hides_the_inspector_and_then_the_sidebar() {
        let hidden_inspector = Layout::for_window(1000.0, 800.0);
        assert!(hidden_inspector.shows_sidebar());
        assert!(!hidden_inspector.shows_inspector());
        assert_eq!(hidden_inspector.single.name, 190.0);

        let narrow = Layout::for_window(800.0, 800.0);
        assert!(!narrow.shows_sidebar());
        assert_eq!(narrow.search, 0.0);
        assert_eq!(narrow.single.name, 150.0);
    }

    #[test]
    fn primary_key_skins_carry_the_design_layers() {
        let light = key_skin(KeyVariant::Primary, false);
        assert_eq!(light.edge, rgb(0x0017_4DA3));
        assert_eq!(light.base, rgb(0x0012_458E));
        assert_eq!(light.face_top, rgb(0x0034_74C8));
        assert_eq!(light.face, rgb(0x0019_57B7));
        assert_eq!(light.label, rgb(0x00FF_FFFF));

        let dark = key_skin(KeyVariant::Primary, true);
        assert_eq!(dark.face, rgb(0x008B_AED3));
        assert_eq!(dark.label, rgb(0x0013_263C));
    }
}
