//! The components of the design alignment brief (section 3), each built once: islands, the state chip, the gate
//! station, kind glyphs, labelled facts, the read-only strip, section headers, the mark, the bundled fonts (I10).
//! Presentation only: what they show comes from the view-models of `ide-core`.

use std::borrow::Cow;
use std::sync::Arc;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ide_core::activity::SegmentState;
use ide_core::theme::{Appearance, Token, size};
use ide_core::tree::Glyph;

use crate::colors::Colors;

/// The UI and code fonts (plan 6.2), bundled under the SIL OFL (`ide/assets/fonts/OFL.txt`).
pub const UI_FONT: &str = "Atkinson Hyperlegible Next";
pub const MONO_FONT: &str = "Atkinson Hyperlegible Mono";

pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../../assets/fonts/AtkinsonHyperlegibleNext.ttf")),
        Cow::Borrowed(include_bytes!("../../../assets/fonts/AtkinsonHyperlegibleMono.ttf")),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        ide_core::diag::log(format!("the bundled fonts were not loaded: {e}; the system fonts are used"));
    }
}

/// The mark (mountain, climber, sun) for the theme in effect, derived from the logo by `ide/xtask/logo.py`.
pub fn mark(appearance: Appearance, side: f32) -> Img {
    let bytes: &'static [u8] = match appearance {
        Appearance::Light => include_bytes!("../../../assets/logo/mark-light.png"),
        Appearance::Dark => include_bytes!("../../../assets/logo/mark-dark.png"),
    };
    img(Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))).w(px(side)).h(px(side))
}

/// The full logo, with the wordmark, for the Welcome screen.
pub fn logo(appearance: Appearance, side: f32) -> Img {
    let bytes: &'static [u8] = match appearance {
        Appearance::Light => include_bytes!("../../../assets/logo/logo-light.png"),
        Appearance::Dark => include_bytes!("../../../assets/logo/logo-dark.png"),
    };
    img(Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))).w(px(side)).h(px(side))
}

/// An island on the `frame` ground: 12 px radius, a 1 px border at 70 % of `line`.
pub fn island(c: Colors, ground: Token) -> Div {
    div().rounded(px(size::ISLAND_RADIUS)).border_1().border_color(c.get(Token::Line).opacity(0.7)).bg(c.get(ground)).overflow_hidden()
}

/// The one status vocabulary (brief 1.10): the same glyph and word everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipState {
    Pass,
    Human,
    Fail,
    Run,
    Paused,
    Locked,
    NotRun,
}

impl ChipState {
    pub fn of_segment(s: SegmentState) -> Self {
        match s {
            SegmentState::Passed => ChipState::Pass,
            SegmentState::NeedsPerson => ChipState::Human,
            SegmentState::Failed => ChipState::Fail,
            SegmentState::Running => ChipState::Run,
            SegmentState::NotRun => ChipState::NotRun,
        }
    }

    pub fn of_glyph(g: Glyph) -> Option<Self> {
        Some(match g {
            Glyph::Check => ChipState::Pass,
            Glyph::Person => ChipState::Human,
            Glyph::Cross => ChipState::Fail,
            Glyph::Spinner => ChipState::Run,
            Glyph::Pause => ChipState::Paused,
            Glyph::Lock => ChipState::Locked,
            Glyph::DashedRing => ChipState::NotRun,
            _ => return None,
        })
    }

    pub fn glyph(self) -> &'static str {
        match self {
            ChipState::Pass => "✓",
            ChipState::Human => "●",
            ChipState::Fail => "✕",
            ChipState::Run => "◐",
            ChipState::Paused => "॥",
            ChipState::Locked => "▣",
            ChipState::NotRun => "○",
        }
    }

    /// The word of the status vocabulary.
    pub fn word(self) -> &'static str {
        match self {
            ChipState::Pass => "Passed",
            ChipState::Human => "Your review",
            ChipState::Fail => "Stopped",
            ChipState::Run => "Running",
            ChipState::Paused => "Paused",
            ChipState::Locked => "Locked",
            ChipState::NotRun => "Not run",
        }
    }

    /// `(glyph colour, tint)`.
    pub fn tones(self) -> (Token, Token) {
        match self {
            ChipState::Pass => (Token::Ok, Token::OkTint),
            ChipState::Human => (Token::Human, Token::HumanTint),
            ChipState::Fail => (Token::Bad, Token::BadTint),
            ChipState::Run => (Token::Accent, Token::AccentSoft),
            ChipState::Paused | ChipState::Locked => (Token::Blocked, Token::BlockedTint),
            ChipState::NotRun => (Token::NotRun, Token::Island),
        }
    }
}

/// The state chip: a pill whose ground is the state's tint, a glyph and a bold word in `ink`; not run has a dashed
/// border and a hollow ring.
pub fn chip(state: ChipState, word: impl Into<SharedString>, height: f32, c: Colors) -> Div {
    let (tone, tint) = state.tones();
    let (right, left) = size::CHIP_PAD;
    div()
        .h(px(height))
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(4.))
        .pl(px(left))
        .pr(px(right))
        .rounded(px(height / 2.0))
        .bg(c.get(tint))
        .border_1()
        .border_color(if state == ChipState::NotRun { c.get(Token::NotRun) } else { c.get(tone).opacity(0.35) })
        .when(state == ChipState::NotRun, |d| d.border_dashed())
        .text_size(px(if height < size::CHIP { size::SMALL_TEXT } else { 12.0 }))
        .child(div().text_color(c.get(tone)).text_size(px(size::GLYPH)).child(state.glyph()))
        .child(div().font_weight(FontWeight::BOLD).text_color(c.get(Token::Ink)).whitespace_nowrap().child(word.into()))
}

/// A gate as a station of the pipeline bar: the state chip with the gate's name, a ring on the current one, the gate's
/// code in the tooltip only (brief 1.8).
pub fn station(
    id: impl Into<ElementId>,
    state: ChipState,
    name: &str,
    code: &str,
    current: bool,
    with_word: bool,
    c: Colors,
) -> Stateful<Div> {
    let tip = format!("{name} · {} · sherpa: {code} · Quality gate", state.word());
    let word = if with_word { format!("{name} · {}", state.word()) } else { name.to_string() };
    div()
        .id(id)
        .flex_shrink_0()
        .rounded(px(size::STATION / 2.0 + 2.0))
        .when(current, |d| d.p(px(1.)).border_1().border_color(c.get(Token::LineStrong)))
        .role(Role::Status)
        .aria_label(tip.clone())
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
        .child(chip(state, word, size::STATION, c))
}

/// The kind glyph of an IR file, the same in the tree, the graph and the legend.
pub fn kind_glyph(kind: &str, c: Colors) -> Div {
    let s = px(14.);
    let ink = c.get(Token::Ink2);
    let shape = div().w(s).h(s).flex_shrink_0().border_color(ink);
    match kind {
        "domain" => shape.rounded_full().border_1(),
        "port" => div().w(s).h(s).flex().items_center().justify_center().text_color(ink).text_size(px(15.)).child("⬡"),
        "composition" => shape.rounded(px(3.)).border_1().p(px(2.)).child(div().size_full().rounded(px(1.)).border_1().border_color(ink)),
        "profile" => shape.h(px(10.)).rounded(px(5.)).border_1().border_dashed(),
        // feature, and anything else: a rounded rectangle.
        _ => shape.rounded(px(4.)).border_1(),
    }
}

/// A count bubble in `human-tint`.
pub fn bubble(n: usize, c: Colors) -> Div {
    div()
        .flex_shrink_0()
        .px(px(6.))
        .h(px(18.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .bg(c.get(Token::HumanTint))
        .text_color(c.get(Token::Human))
        .text_size(px(size::SMALL_TEXT))
        .font_weight(FontWeight::BOLD)
        .child(n.to_string())
}

/// Labelled facts: `label value` pairs, the label in `ink-3` (brief 1.10).
pub fn facts(pairs: impl IntoIterator<Item = (String, String)>, c: Colors) -> Div {
    div().flex().flex_wrap().gap_x(px(12.)).gap_y(px(2.)).text_size(px(12.)).children(pairs.into_iter().map(|(l, v)| {
        div().flex().gap(px(4.)).child(div().text_color(c.get(Token::Ink3)).child(l)).child(div().text_color(c.get(Token::Ink)).child(v))
    }))
}

/// A fact on its own line, label left and value right, for the inspector.
pub fn fact_line(label: impl Into<SharedString>, value: impl Into<SharedString>, c: Colors) -> Div {
    div()
        .flex()
        .gap(px(10.))
        .min_h(px(22.))
        .items_center()
        .child(div().w(px(92.)).flex_shrink_0().text_color(c.get(Token::Ink3)).child(label.into()))
        .child(div().flex_1().min_w_0().overflow_hidden().text_color(c.get(Token::Ink)).child(value.into()))
}

/// A section header of the inspector or a panel: 11.5 px in `ink-3`.
pub fn section(title: impl Into<SharedString>, c: Colors) -> Div {
    div().text_size(px(size::SECTION_TEXT)).font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink3)).child(title.into())
}

/// The read-only strip: why the content is read-only, then its doors (plan 5.1.3, brief section 3).
pub fn ro_strip(text: impl Into<SharedString>, doors: Vec<AnyElement>, c: Colors) -> Div {
    div()
        .px(px(12.))
        .min_h(px(32.))
        .py(px(4.))
        .flex()
        .items_center()
        .gap(px(8.))
        .bg(c.get(Token::Island))
        .border_b_1()
        .border_color(c.get(Token::Line))
        .child(div().text_color(c.get(Token::Ink3)).child("▣"))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_color(c.get(Token::Ink2))
                .child(text.into()),
        )
        .child(div().flex().flex_shrink_0().gap(px(6.)).children(doors))
}

/// A hash as a short chip: "#" and 8 characters, "content hash" in the tooltip (brief 1.9).
pub fn hash_chip(id: impl Into<ElementId>, hash: &str, c: Colors) -> Stateful<Div> {
    let short: String = hash.trim_start_matches("sha256:").chars().take(8).collect();
    div()
        .id(id)
        .px(px(5.))
        .rounded(px(4.))
        .bg(c.get(Token::Island))
        .font_family(MONO_FONT)
        .text_size(px(size::MONO_SMALL))
        .text_color(c.get(Token::Ink2))
        .tooltip(|w, cx| Tooltip::new("content hash").build(w, cx))
        .child(format!("#{short}"))
}

/// Costs to the cent (brief 1.9).
pub fn dollars(v: f64) -> String {
    format!("${v:.2}")
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's prelude has a `test` attribute of its own.
    use super::{ChipState, dollars};

    #[test]
    fn costs_are_shown_to_the_cent() {
        assert_eq!(dollars(0.1075), "$0.11");
        assert_eq!(dollars(1.0), "$1.00");
    }

    #[test]
    fn every_state_has_one_glyph_and_one_word() {
        let all =
            [ChipState::Pass, ChipState::Human, ChipState::Fail, ChipState::Run, ChipState::Paused, ChipState::Locked, ChipState::NotRun];
        let glyphs: std::collections::HashSet<_> = all.iter().map(|s| s.glyph()).collect();
        let words: std::collections::HashSet<_> = all.iter().map(|s| s.word()).collect();
        assert_eq!((glyphs.len(), words.len()), (all.len(), all.len()));
    }
}
