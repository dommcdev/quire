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

// Google Docs' Material 3 tokens (measured from Docs), and a dark counterpart in the same
// roles (Google's dark surfaces: Gmail, Gemini).
pub fn bg() -> Color { pick(0xF8FAFD, 0x131314) }
/// The toolbar pill (surface-container).
pub fn toolbar() -> Color { pick(0xF0F4F9, 0x1E1F20) }
/// Hover on chrome controls: on-surface-variant at 8%.
pub fn hover() -> Color { if is_dark() { Color::srgba_u8(227, 227, 227, 20) } else { Color::srgba_u8(68, 71, 70, 20) } }
/// Pressed / open controls: 10–12%.
pub fn pressed() -> Color { if is_dark() { Color::srgba_u8(227, 227, 227, 31) } else { Color::srgba_u8(68, 71, 70, 26) } }
/// Toggled-on controls and selected chips (secondary-container).
pub fn active() -> Color { pick(0xD3E3FD, 0x004A77) }
/// Ink on `active` (on-secondary-container).
pub fn on_active() -> Color { pick(0x041E49, 0xC2E7FF) }
pub fn icon() -> Color { pick(0x444746, 0xC4C7C5) }
pub fn text() -> Color { pick(0x1F1F1F, 0xE3E3E3) }
/// Secondary text (on-surface-variant).
pub fn text_dim() -> Color { pick(0x444746, 0xC4C7C5) }
/// Separators (outline-variant).
pub fn divider() -> Color { pick(0xC4C7C5, 0x444746) }
pub fn accent() -> Color { pick(0x0B57D0, 0xA8C7FA) }
pub fn on_accent() -> Color { pick(0xFFFFFF, 0x062E6F) }
/// Drawn on the document page: black on paper, light on dark pages.
pub fn caret() -> Color { if dark_pages() { Color::srgb(0xE3E3E3) } else { Color::srgb(0x000000) } }
pub fn selection() -> Color { Color::srgba_u8(26, 115, 232, 64) }
/// Menus, dialogs, cards.
pub fn panel() -> Color { pick(0xFFFFFF, 0x282A2C) }
/// Quiet borders around panels and swatches (outline-variant).
pub fn border() -> Color { pick(0xC4C7C5, 0x444746) }
/// Text field and chip outlines (outline).
pub fn outline() -> Color { pick(0x747775, 0x8E918F) }
/// The page's edge in Pages mode.
pub fn page_edge() -> Color { pick(0xC4C7C5, 0x444746) }
/// The outline's guide line.
pub fn track() -> Color { pick(0xDDE3EA, 0x3C4043) }
/// Docs' tonal button (Share): light blue with dark blue ink.
pub fn tonal() -> Color { pick(0xC2E7FF, 0x004A77) }
pub fn tonal_hover() -> Color { pick(0xB3DCF6, 0x0B5C8F) }
pub fn on_tonal() -> Color { pick(0x001D35, 0xC2E7FF) }
/// Suggesting mode's green.
pub fn suggest() -> Color { pick(0x137333, 0x81C995) }
/// Behind modal dialogs.
pub fn scrim() -> Color { Color::srgba_u8(0, 0, 0, if is_dark() { 130 } else { 82 }) }

/// Rune Kit tuned to Docs' menus: white panels with a soft shadow, 4 pt corners, 32 pt rows, 14 pt
/// labels.
pub fn kit(dark: bool) -> rune_kit::Kit {
    use rune_kit::{MenuCheckPlacement, MenuMetrics, PopupRowMetrics};
    let mut k = rune_kit::Kit::neutral(dark);
    let c = |l: u32, d: u32| Color::srgb(if dark { d } else { l });
    k.c.layer_01 = c(0xFFFFFF, 0x282A2C);
    k.c.surface_raised = k.c.layer_01;
    k.c.hover = if dark { Color::srgba_u8(227, 227, 227, 26) } else { Color::srgba_u8(31, 31, 31, 26) };
    k.c.surface_raised_hover = k.c.hover;
    k.c.pressed = if dark { Color::srgba_u8(227, 227, 227, 36) } else { Color::srgba_u8(31, 31, 31, 36) };
    k.c.text_base = c(0x1F1F1F, 0xE3E3E3);
    k.c.text_strong = k.c.text_base;
    k.c.text_muted = c(0x444746, 0xC4C7C5);
    k.c.text_faint = c(0x444746, 0xC4C7C5);
    k.c.text_weak = c(0x444746, 0xC4C7C5);
    k.c.icon_base = c(0x444746, 0xC4C7C5);
    k.c.std_icon = k.c.icon_base;
    k.c.border_base = c(0xC4C7C5, 0x444746);
    k.c.border_muted = k.c.border_base;
    k.radius.sm = 4.0;
    k.radius.md = 4.0;
    k.ty.ui_compact = TextStyle::new(14.0, 400.0).lh(20.0);
    k.ty.small = TextStyle::new(13.0, 400.0);
    k.ty.small_medium = TextStyle::new(14.0, 500.0).lh(20.0);
    k.elevation.floating = vec![rune::Shadow { y: 2.0, blur: 6.0, spread: 2.0, color: Color::srgba_u8(0, 0, 0, if dark { 90 } else { 38 }), ..Default::default() }];
    k.metrics.popup_row = Some(PopupRowMetrics { height: 32.0, radius: 0.0, selected_fill: None });
    k.metrics.menu = Some(MenuMetrics {
        padding: 0.0,
        separator_above: 8.0,
        separator_below: 8.0,
        border_width: 0.0,
        fill: Some(k.c.layer_01),
        // Quire draws check marks itself, in the icon column (`chrome::DocsItem`).
        check_placement: MenuCheckPlacement::Trailing,
        check_color: Some(Color::TRANSPARENT),
        ..MenuMetrics::kit(&k)
    });
    k
}

pub const UI: TextStyle = TextStyle::new(14.0, 400.0);
pub const UI_SMALL: TextStyle = TextStyle::new(13.0, 400.0);
pub const UI_MEDIUM: TextStyle = TextStyle::new(14.0, 500.0);
pub const TITLE: TextStyle = TextStyle::new(18.0, 400.0);
