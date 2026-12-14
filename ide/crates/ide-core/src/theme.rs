//! The design system's tokens (plan, section 6): colours for light and dark, density, motion. The only place a colour or a
//! size is written; the UI maps these to its toolkit.

use serde::{Deserialize, Serialize};

/// A colour token of section 6.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Token {
    Frame,
    Island,
    Canvas,
    Raised,
    Hover,
    Sel,
    SelActive,
    Line,
    LineStrong,
    Ink,
    Ink2,
    Ink3,
    Disabled,
    Accent,
    AccentHover,
    AccentSoft,
    OnAccent,
    Ok,
    OkTint,
    Bad,
    BadTint,
    Human,
    HumanTint,
    Blocked,
    BlockedTint,
    NotRun,
    L0,
    L1,
    L2,
    L3,
    L4,
    Ios,
    Android,
}

impl Token {
    pub const ALL: [Token; 33] = [
        Token::Frame,
        Token::Island,
        Token::Canvas,
        Token::Raised,
        Token::Hover,
        Token::Sel,
        Token::SelActive,
        Token::Line,
        Token::LineStrong,
        Token::Ink,
        Token::Ink2,
        Token::Ink3,
        Token::Disabled,
        Token::Accent,
        Token::AccentHover,
        Token::AccentSoft,
        Token::OnAccent,
        Token::Ok,
        Token::OkTint,
        Token::Bad,
        Token::BadTint,
        Token::Human,
        Token::HumanTint,
        Token::Blocked,
        Token::BlockedTint,
        Token::NotRun,
        Token::L0,
        Token::L1,
        Token::L2,
        Token::L3,
        Token::L4,
        Token::Ios,
        Token::Android,
    ];

    /// `(light, dark)` as `0xRRGGBB`, the table of section 6.1.
    pub const fn values(self) -> (u32, u32) {
        match self {
            Token::Frame => (0xE8EBE8, 0x232624),
            Token::Island => (0xF6F7F5, 0x1A1C1B),
            Token::Canvas => (0xFFFFFF, 0x171918),
            Token::Raised => (0xFFFFFF, 0x2C302E),
            Token::Hover => (0xEDF0ED, 0x262A28),
            Token::Sel => (0xDFE5E1, 0x2F3532),
            Token::SelActive => (0xD5E2E8, 0x283A45),
            Token::Line => (0xD6DCD7, 0x303532),
            Token::LineStrong => (0x737D77, 0x808A85),
            Token::Ink => (0x1A1F1C, 0xE6EAE7),
            Token::Ink2 => (0x454E49, 0xB3BBB6),
            Token::Ink3 => (0x5C6560, 0xA1AAA5),
            Token::Disabled => (0xA0A8A3, 0x646C68),
            Token::Accent => (0x0A6496, 0x72B8EA),
            Token::AccentHover => (0x08547F, 0x8CC7F0),
            Token::AccentSoft => (0xDAE5EA, 0x28353C),
            Token::OnAccent => (0xFFFFFF, 0x0D1B24),
            Token::Ok => (0x176B3F, 0x5FCB92),
            Token::OkTint => (0xDBE6DF, 0x25382E),
            Token::Bad => (0xAE2F26, 0xF5877E),
            Token::BadTint => (0xEDDFDC, 0x3D2D2B),
            Token::Human => (0x805800, 0xE3B651),
            Token::HumanTint => (0xE8E4D8, 0x3A3524),
            Token::Blocked => (0x59635E, 0xAEB7B2),
            Token::BlockedTint => (0xE3E5E3, 0x323533),
            Token::NotRun => (0x727C76, 0x8A948F),
            Token::L0 => (0x5C6560, 0xA1AAA5),
            Token::L1 => (0x725C69, 0xC4B3BD),
            Token::L2 => (0x8B4C72, 0xD9A0C1),
            Token::L3 => (0x973172, 0xEA8ABC),
            Token::L4 => (0x930F64, 0xF879BB),
            Token::Ios => (0x94491A, 0xE59C66),
            Token::Android => (0x5944C6, 0xAE9FF7),
        }
    }
}

/// What the person chose; `System` follows the platform's appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

/// The appearance in effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn appearance(self, system_is_dark: bool) -> Appearance {
        match self {
            ThemeMode::Light => Appearance::Light,
            ThemeMode::Dark => Appearance::Dark,
            ThemeMode::System if system_is_dark => Appearance::Dark,
            ThemeMode::System => Appearance::Light,
        }
    }

    /// The next mode, for the View menu: light → dark → system → light.
    pub fn next(self) -> Self {
        match self {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
            ThemeMode::System => ThemeMode::Light,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            ThemeMode::Light => "Limestone (light)",
            ThemeMode::Dark => "Granite (dark)",
            ThemeMode::System => "Follow system",
        }
    }
}

/// The colours of one appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette(pub Appearance);

impl Palette {
    pub fn rgb(self, token: Token) -> u32 {
        let (light, dark) = token.values();
        match self.0 {
            Appearance::Light => light,
            Appearance::Dark => dark,
        }
    }
}

/// Row height and padding (section 6.2), remembered per person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Compact,
    #[default]
    Regular,
    Comfortable,
}

impl Density {
    /// `(row height, padding)` in pixels.
    pub fn metrics(self) -> (f32, f32) {
        match self {
            Density::Compact => (24.0, 8.0),
            Density::Regular => (28.0, 12.0),
            Density::Comfortable => (32.0, 16.0),
        }
    }

    pub fn next(self) -> Self {
        match self {
            Density::Compact => Density::Regular,
            Density::Regular => Density::Comfortable,
            Density::Comfortable => Density::Compact,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Density::Compact => "Compact",
            Density::Regular => "Regular",
            Density::Comfortable => "Comfortable",
        }
    }
}

/// Type sizes of section 6.2 and the shell's geometry of the design alignment brief (section 2, I10).
pub mod size {
    pub const UI_TEXT: f32 = 13.0;
    pub const UI_LINE: f32 = 20.0;
    pub const CODE_TEXT: f32 = 12.0;
    pub const SMALL_TEXT: f32 = 11.0;
    /// Versions and IDs beside a name, in mono.
    pub const MONO_SMALL: f32 = 11.5;
    /// Section headers of the inspector.
    pub const SECTION_TEXT: f32 = 11.5;
    pub const CARD_HEADING: f32 = 16.0;
    pub const PAGE_HEADING: f32 = 21.0;
    pub const ICON: f32 = 16.0;
    pub const GLYPH: f32 = 14.0;
    /// A navigator row at Regular density (the Density metrics scale it).
    pub const ROW: f32 = 28.0;
    pub const DRAWER: f32 = 336.0;
    pub const NAVIGATOR: f32 = 280.0;
    pub const INSPECTOR: f32 = 320.0;
    pub const TITLE_BAR: f32 = 44.0;
    pub const PIPELINE_BAR: f32 = 42.0;
    pub const RAIL: f32 = 40.0;
    pub const RAIL_BUTTON: f32 = 32.0;
    pub const TABS: f32 = 38.0;
    pub const TAB_UNDERLINE: f32 = 2.0;
    pub const STATUS_BAR: f32 = 26.0;
    pub const STATUS_TEXT: f32 = 12.0;
    pub const BOTTOM_PANEL: f32 = 180.0;
    /// Islands: navigator, editor, inspector and panel on the `frame` ground.
    pub const ISLAND_RADIUS: f32 = 12.0;
    pub const ISLAND_GAP: f32 = 6.0;
    /// The title bar's search field and primary action.
    pub const FIELD_HEIGHT: f32 = 28.0;
    pub const SEARCH_WIDTH: f32 = 330.0;
    /// The title bar's mark.
    pub const MARK: f32 = 18.0;
    /// The state chip (brief section 3): height, radius, padding right and left.
    pub const CHIP: f32 = 24.0;
    pub const CHIP_RADIUS: f32 = 12.0;
    pub const CHIP_PAD: (f32, f32) = (9.0, 7.0);
    pub const STATION: f32 = 26.0;
    pub const TREE_CHIP: f32 = 19.0;
    /// Below this window width the pipeline bar collapses to one chip.
    pub const PIPELINE_COLLAPSE: f32 = 1100.0;
}

/// Where everything of the shell sits, from its geometry: what the layout test of brief section 6 measures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShellGeometry {
    pub title_bar: f32,
    pub pipeline_bar: f32,
    pub rail: f32,
    pub status_bar: f32,
    pub tabs: f32,
    pub island_radius: f32,
    pub island_gap: f32,
    pub drawer: f32,
    pub row: f32,
    /// The editor island's width in a window of the given width, with the navigator and inspector open.
    pub editor: f32,
}

impl ShellGeometry {
    pub fn of(window_width: f32, density: Density) -> Self {
        let gaps = size::ISLAND_GAP * 4.0;
        ShellGeometry {
            title_bar: size::TITLE_BAR,
            pipeline_bar: size::PIPELINE_BAR,
            rail: size::RAIL,
            status_bar: size::STATUS_BAR,
            tabs: size::TABS,
            island_radius: size::ISLAND_RADIUS,
            island_gap: size::ISLAND_GAP,
            drawer: size::DRAWER,
            row: density.metrics().0,
            editor: window_width - size::RAIL - size::NAVIGATOR - size::INSPECTOR - gaps,
        }
    }
}

/// What a control of the shell is, for the rule that theme, density and motion are never toolbar buttons (brief 1.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    TitleBar,
    PipelineBar,
    Rail,
    StatusBar,
    Settings,
    ViewMenu,
}

/// Where the theme, density and motion controls are: Settings and the View menu only.
pub const APPEARANCE_CONTROLS: [Place; 2] = [Place::Settings, Place::ViewMenu];

/// Durations and curves of section 6.2; zero when motion is reduced.
pub mod motion {
    pub const DRAWER_MS: u64 = 280;
    pub const ENTER: [f32; 4] = [0.16, 1.0, 0.3, 1.0];
    pub const CAMERA: [f32; 4] = [0.65, 0.0, 0.35, 1.0];
    pub const EXIT: [f32; 4] = [0.5, 0.0, 0.75, 0.0];
}

/// WCAG 2 contrast ratio of two colours.
pub fn contrast(a: u32, b: u32) -> f64 {
    fn luminance(c: u32) -> f64 {
        let channel = |v: u32| {
            let s = f64::from(v & 0xFF) / 255.0;
            if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(c >> 16) + 0.7152 * channel(c >> 8) + 0.0722 * channel(c)
    }
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUNDS: [Token; 7] = [Token::Frame, Token::Island, Token::Canvas, Token::Raised, Token::Hover, Token::Sel, Token::SelActive];

    /// Section 6.2: at least WCAG AA for text and for state glyphs on their tints, in both themes. `disabled` is exempt
    /// (WCAG 1.4.3 exempts inactive controls).
    #[test]
    fn the_tokens_meet_wcag_aa() {
        let text = [
            Token::Ink,
            Token::Ink2,
            Token::Ink3,
            Token::Accent,
            Token::Ok,
            Token::Bad,
            Token::Human,
            Token::Blocked,
            Token::L0,
            Token::L1,
            Token::L2,
            Token::L3,
            Token::L4,
            Token::Ios,
            Token::Android,
        ];
        // Not text: marks and control borders, held to 3:1 (WCAG 1.4.11).
        let graphics = [Token::NotRun, Token::LineStrong];
        let pairs = [
            (Token::Ok, Token::OkTint),
            (Token::Bad, Token::BadTint),
            (Token::Human, Token::HumanTint),
            (Token::Blocked, Token::BlockedTint),
            (Token::OnAccent, Token::Accent),
            (Token::OnAccent, Token::AccentHover),
            (Token::Accent, Token::AccentSoft),
            (Token::Ink, Token::AccentSoft),
        ];
        let mut failures = Vec::new();
        for appearance in [Appearance::Light, Appearance::Dark] {
            let p = Palette(appearance);
            for ground in GROUNDS {
                for fg in text {
                    let r = contrast(p.rgb(fg), p.rgb(ground));
                    if r < 4.5 {
                        failures.push(format!("{appearance:?} {fg:?} on {ground:?}: {r:.2}"));
                    }
                }
                for fg in graphics {
                    let r = contrast(p.rgb(fg), p.rgb(ground));
                    if r < 3.0 {
                        failures.push(format!("{appearance:?} {fg:?} on {ground:?}: {r:.2}"));
                    }
                }
            }
            for (fg, ground) in pairs {
                let r = contrast(p.rgb(fg), p.rgb(ground));
                if r < 4.5 {
                    failures.push(format!("{appearance:?} {fg:?} on {ground:?}: {r:.2}"));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn contrast_of_black_and_white() {
        assert!((contrast(0x000000, 0xFFFFFF) - 21.0).abs() < 1e-9);
        assert!((contrast(0x777777, 0x777777) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn modes_and_densities() {
        assert_eq!(ThemeMode::System.appearance(true), Appearance::Dark);
        assert_eq!(ThemeMode::Light.appearance(true), Appearance::Light);
        assert_eq!(ThemeMode::Light.next().next().next(), ThemeMode::Light);
        assert_eq!(Density::Compact.metrics(), (24.0, 8.0));
        assert_eq!(Density::default().metrics(), (28.0, 12.0));
        assert_eq!(Palette(Appearance::Dark).rgb(Token::Accent), 0x72B8EA);
    }

    /// Brief section 6.3: the measured geometry of the shell and the type scale.
    #[test]
    fn the_shell_geometry_matches_the_brief() {
        let g = ShellGeometry::of(1440.0, Density::Regular);
        assert_eq!((size::UI_TEXT, size::UI_LINE), (13.0, 20.0));
        assert_eq!(g.row, 28.0);
        assert_eq!((g.title_bar, g.pipeline_bar, g.rail, g.status_bar, g.tabs), (44.0, 42.0, 40.0, 26.0, 38.0));
        assert_eq!((g.island_radius, g.island_gap), (12.0, 6.0));
        assert_eq!(g.drawer, 336.0);
        assert!((260.0..=300.0).contains(&size::NAVIGATOR) && (300.0..=340.0).contains(&size::INSPECTOR));
        assert_eq!(g.editor, 1440.0 - 40.0 - 280.0 - 320.0 - 24.0);
        assert_eq!(ShellGeometry::of(1440.0, Density::Compact).row, 24.0);
        assert_eq!((size::CHIP, size::CHIP_RADIUS, size::STATION), (24.0, 12.0, 26.0));
    }

    /// Brief 1.15: theme, density and motion live in Settings and the View menu, never in a bar.
    #[test]
    fn no_bar_holds_an_appearance_control() {
        for bar in [Place::TitleBar, Place::PipelineBar, Place::Rail, Place::StatusBar] {
            assert!(!APPEARANCE_CONTROLS.contains(&bar), "{bar:?}");
        }
    }
}
