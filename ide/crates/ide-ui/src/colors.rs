//! The tokens of `ide_core::theme` as GPUI colours. No colour is written anywhere else in the UI.

use gpui_kit::{Hsla, Rgba, rgb};
use ide_core::theme::{Appearance, Palette, Token};

#[derive(Clone, Copy)]
pub struct Colors(pub Palette);

impl Colors {
    pub fn new(appearance: Appearance) -> Self {
        Self(Palette(appearance))
    }

    pub fn get(self, token: Token) -> Hsla {
        let v: Rgba = rgb(self.0.rgb(token));
        v.into()
    }
}
