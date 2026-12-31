use crate::layout::Role;
use gpui::{App, Hsla, rgb};
use std::borrow::Cow;

pub const DISPLAY: &str = "Funnel Display";
pub const SANS: &str = "Funnel Sans";

pub fn color(role: Role) -> Hsla {
    rgb(match role {
        Role::Ground => 0x14251c,
        Role::Surface => 0x20372b,
        Role::Line => 0x35523f,
        Role::Ink => 0xf6f7ea,
        Role::Mist => 0xc3d0b8,
        Role::Dim => 0x8fa391,
        Role::Straw => 0xdfe076,
        Role::Settled => 0x9aa85a,
        Role::Later => 0x5f7a68,
        Role::Person => 0xff5a26,
    })
    .into()
}

/// Fixed weights, cut from the variable fonts: weight selection then works the same on every platform.
pub fn load_fonts(cx: &App) -> anyhow::Result<()> {
    cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/FunnelDisplay-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/FunnelSans-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/FunnelSans-SemiBold.ttf").as_slice()),
    ])
}
