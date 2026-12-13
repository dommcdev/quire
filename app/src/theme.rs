//! Colours and type: Google Docs' light, quiet look.

use rune::Color;
use rune::tok::TextStyle;

pub fn bg() -> Color { Color::srgb(0xF9FBFD) }
pub fn toolbar() -> Color { Color::srgb(0xEDF2FA) }
pub fn hover() -> Color { Color::srgb(0xDDE3EA) }
pub fn active() -> Color { Color::srgb(0xD3E3FD) }
pub fn icon() -> Color { Color::srgb(0x444746) }
pub fn text() -> Color { Color::srgb(0x1F1F1F) }
pub fn text_dim() -> Color { Color::srgb(0x5F6368) }
pub fn divider() -> Color { Color::srgb(0xC7C7C7) }
pub fn accent() -> Color { Color::srgb(0x0B57D0) }
pub fn caret() -> Color { Color::srgb(0x000000) }
pub fn selection() -> Color { Color::srgba_u8(26, 115, 232, 64) }
pub fn panel() -> Color { Color::srgb(0xFFFFFF) }
pub fn border() -> Color { Color::srgb(0xDADCE0) }

pub const UI: TextStyle = TextStyle::new(14.0, 400.0);
pub const UI_SMALL: TextStyle = TextStyle::new(13.0, 400.0);
pub const UI_MEDIUM: TextStyle = TextStyle::new(14.0, 500.0);
pub const TITLE: TextStyle = TextStyle::new(18.0, 400.0);
