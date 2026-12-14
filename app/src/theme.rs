//! Colours and type: Google Docs' light, quiet look, with an optional dark chrome mode
//! (keeping document pages paper-white unless the document sets a page background).

use std::sync::atomic::{AtomicBool, Ordering};

use rune::Color;
use rune::tok::TextStyle;

static DARK: AtomicBool = AtomicBool::new(false);

pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

fn pick(light: u32, dark: u32) -> Color {
    Color::srgb(if is_dark() { dark } else { light })
}

pub fn bg() -> Color { pick(0xF9FBFD, 0x1B1D20) }
pub fn toolbar() -> Color { pick(0xEDF2FA, 0x24272B) }
pub fn hover() -> Color { pick(0xDDE3EA, 0x32363C) }
pub fn active() -> Color { pick(0xD3E3FD, 0x1E3A5F) }
pub fn icon() -> Color { pick(0x444746, 0xC4C7C5) }
pub fn text() -> Color { pick(0x1F1F1F, 0xE3E3E3) }
pub fn text_dim() -> Color { pick(0x5F6368, 0x9AA0A6) }
pub fn divider() -> Color { pick(0xC7C7C7, 0x3C4043) }
pub fn accent() -> Color { pick(0x0B57D0, 0x8AB4F8) }
pub fn on_accent() -> Color { pick(0xFFFFFF, 0x111317) }
/// Drawn on the document page, so always black for contrast on paper.
pub fn caret() -> Color { Color::srgb(0x000000) }
pub fn selection() -> Color { Color::srgba_u8(26, 115, 232, 64) }
pub fn panel() -> Color { pick(0xFFFFFF, 0x202226) }
pub fn border() -> Color { pick(0xDADCE0, 0x3C4043) }

pub const UI: TextStyle = TextStyle::new(14.0, 400.0);
pub const UI_SMALL: TextStyle = TextStyle::new(13.0, 400.0);
pub const UI_MEDIUM: TextStyle = TextStyle::new(14.0, 500.0);
pub const TITLE: TextStyle = TextStyle::new(18.0, 400.0);
