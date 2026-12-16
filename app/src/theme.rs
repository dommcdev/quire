//! Colours and type: Google Docs' light, quiet look, with an optional dark chrome mode that
//! keeps document pages paper-white, or (dark pages) draws them dark too, on screen only.

use std::sync::atomic::{AtomicBool, Ordering};

use rune::Color;
use rune::tok::TextStyle;

static DARK: AtomicBool = AtomicBool::new(false);
static DARK_PAGES: AtomicBool = AtomicBool::new(false);

/// Pages drawn dark (with dark chrome): document colours go through [`ink`] and [`paper`].
pub fn set_dark_pages(on: bool) {
    DARK_PAGES.store(on, Ordering::Relaxed);
}

pub fn dark_pages() -> bool {
    DARK_PAGES.load(Ordering::Relaxed)
}

/// The page's colour (white paper, or the document's page colour), as shown.
pub fn page(doc_color: Option<u32>) -> Color {
    paper(doc_color.unwrap_or(0xFFFFFF))
}

fn hsl(c: u32) -> (f32, f32, f32) {
    let (r, g, b) = (((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx == mn {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r { (g - b) / d + if g < b { 6.0 } else { 0.0 } } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h / 6.0, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> Color {
    let f = |n: f32| {
        let k = (n + h * 12.0) % 12.0;
        let a = s * l.min(1.0 - l);
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    let u = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    Color::srgb(u(f(0.0)) << 16 | u(f(8.0)) << 8 | u(f(4.0)))
}

/// A document colour for text, lines and borders: as is, or (dark pages) with its lightness
/// turned over so black text reads light and colours keep their hue.
pub fn ink(c: u32) -> Color {
    if !dark_pages() {
        return Color::srgb(c);
    }
    let (h, s, l) = hsl(c);
    from_hsl(h, s * 0.85, 0.16 + (1.0 - l) * 0.74)
}

/// A document colour for fills (page, shading, highlights, cell colours): as is, or (dark
/// pages) dark enough for light text on it.
pub fn paper(c: u32) -> Color {
    if !dark_pages() {
        return Color::srgb(c);
    }
    let (h, s, l) = hsl(c);
    from_hsl(h, s * 0.7, 0.12 + (1.0 - l) * 0.38)
}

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
/// Drawn on the document page: black on paper, light on dark pages.
pub fn caret() -> Color { if dark_pages() { Color::srgb(0xE3E3E3) } else { Color::srgb(0x000000) } }
pub fn selection() -> Color { Color::srgba_u8(26, 115, 232, 64) }
pub fn panel() -> Color { pick(0xFFFFFF, 0x202226) }
pub fn border() -> Color { pick(0xDADCE0, 0x3C4043) }

pub const UI: TextStyle = TextStyle::new(14.0, 400.0);
pub const UI_SMALL: TextStyle = TextStyle::new(13.0, 400.0);
pub const UI_MEDIUM: TextStyle = TextStyle::new(14.0, 500.0);
pub const TITLE: TextStyle = TextStyle::new(18.0, 400.0);
