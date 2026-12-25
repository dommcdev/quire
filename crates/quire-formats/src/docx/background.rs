//! Page backgrounds with a VML gradient, as Word prints them: a small tile over the whole page
//! (all measured in Word).

use super::read::{vml_color, vml_fraction};
use crate::xml::El;
use quire_model::GradientBlend;

/// The tile's name in the document's media: it isn't saved.
pub(super) const TILE: &str = "quire-background.png";

/// Pixels per point: Word's own tiles have 4/3, for the page's 96 dpi.
const SCALE: f32 = 2.0;

/// The tile (PNG) and its size in points, for a `v:background` with a gradient `v:fill`.
pub(super) fn gradient_tile(vml: &El, page: u32) -> Option<(Vec<u8>, f32, f32)> {
    let fill = vml.child("v:fill")?;
    let radial = match fill.attr("type")? {
        "gradient" => false,
        "gradientRadial" => true,
        _ => return None,
    };
    let start = fill.attr("color").or_else(|| vml.attr("fillcolor")).and_then(vml_color).unwrap_or(page);
    let focus = fill.attr("focus").and_then(vml_fraction).unwrap_or(0.0).clamp(-1.0, 1.0);
    let angle = fill.attr("angle").and_then(vml_fraction).unwrap_or(0.0);
    let diagonal = angle == -45.0 || angle == -135.0;
    let (stops, blend) = stops(fill, start << 8 | 255);
    let pair = |k: &str| fill.attr(k).map(|v| {
        let mut n = v.split(',').map(|v| vml_fraction(v).unwrap_or(0.0));
        [n.next().unwrap_or(0.0), n.next().unwrap_or(0.0)]
    });
    let (at, size) = (pair("focusposition").unwrap_or_default(), pair("focussize").unwrap_or_default());
    let from_corner = fill.child("o:fill").and_then(|f| f.attr("type")) == Some("gradientCenter") && !(at == [0.5; 2] && size == [0.0; 2]);
    // The large one is for gradients that aren't among those Word itself makes.
    let large = if radial { !from_corner } else { !diagonal && (there_and_back(focus) || ![0.0, -90.0, 180.0, -180.0].contains(&angle)) };
    let (w, h) = if large { (122.88, 92.28) } else { (61.44, 46.08) };
    // Lines of one colour follow a linear gradient's angle in a square, stretched to the tile.
    // Each tile's length along it mirrors the one before.
    let (sin, cos) = angle.rem_euclid(180.0).to_radians().sin_cos();
    let reach = sin.abs() + cos.abs();
    let repeat = match (radial, sin.abs() < 1e-3 || cos.abs() < 1e-3) {
        (true, _) => 1,
        (_, true) => 2,
        _ => 4,
    };
    let (tw, th) = (w * repeat as f32, h * repeat as f32);
    // Word's radial tiles are 81 by 61 pixels from a corner, 164 by 123
    // from the centre. It samples at each pixel's leading edge.
    let (pw, ph) = if radial {
        if large { (164, 123) } else { (81, 61) }
    } else {
        ((tw * SCALE + 0.2) as u32, (th * SCALE + 0.2) as u32)
    };
    // Where the gradient comes from in the tile: the focus box shrunk to a point.
    let from = [0, 1].map(|i| {
        let (before, after) = (at[i].clamp(0.0, 1.0), (1.0 - at[i] - size[i]).clamp(0.0, 1.0));
        if before + after > 0.0 { before / (before + after) } else { 0.5 }
    });
    let img = image::RgbImage::from_fn(pw, ph, |px, py| {
        let t = if radial {
            let (x, y) = (px as f32 / pw as f32, py as f32 / ph as f32);
            let out = |v: f32, c: f32| if v < c { (c - v) / c } else { (v - c) / (1.0 - c).max(f32::EPSILON) };
            1.0 - out(x, from[0]).max(out(y, from[1]))
        } else {
            let (x, y) = ((px as f32 + 0.5) / (w * SCALE), (py as f32 + 0.5) / (h * SCALE));
            // From the start colour's corner: zero runs up, 90 to the left.
            let v = 0.5 - ((x - 0.5) * sin + (y - 0.5) * cos) / reach;
            let v = v.rem_euclid(2.0);
            if v > 1.0 { 2.0 - v } else { v }
        };
        let i = stops.partition_point(|s| s.0 <= t).clamp(1, stops.len() - 1);
        let ((a, from), (b, to)) = (stops[i - 1], stops[i]);
        let [r, g, b, _] = blend.mix(from, to, ((t - a) / (b - a).max(f32::EPSILON)).clamp(0.0, 1.0)).to_be_bytes();
        image::Rgb([r, g, b])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some((out.into_inner(), tw, th))
}

/// The colours (`0xRRGGBBAA`) along a gradient fill from its edge to its far end, and how they
/// blend. A colour is at the focus, counted from the far end, and the other at the ends; with a
/// negative focus they swap and it counts from the near end.
pub(super) fn stops(fill: &El, start: u32) -> (Vec<(f32, u32)>, GradientBlend) {
    let mut blend = match fill.attr("method").unwrap_or("linear sigma") {
        "none" => GradientBlend::default(),
        "sigma" => GradientBlend { bell: true, bright: false },
        "linear" => GradientBlend { bell: false, bright: true },
        _ => GradientBlend { bell: true, bright: true },
    };
    let listed = fill.attr("colors").unwrap_or("");
    // A list of colours goes evenly from one to the next, whatever the method.
    if listed.contains(';') {
        blend = GradientBlend::default();
    }
    let mut colors: Vec<_> = listed.split(';').filter_map(|s| {
        let (pos, color) = s.trim().split_once(char::is_whitespace)?;
        Some((vml_fraction(pos).filter(|t| (0.0..=1.0).contains(t))?, vml_color(color)? << 8 | start & 255))
    }).collect();
    colors.sort_by(|a, b| a.0.total_cmp(&b.0));
    if colors.len() < 2 {
        let end = fill.attr("color2").and_then(|v| shade(v, start >> 8).or_else(|| vml_color(v))).unwrap_or(0xFFFFFF);
        let opacity = fill.attr("o:opacity2").and_then(vml_fraction).unwrap_or(1.0).clamp(0.0, 1.0);
        colors = vec![(0.0, start), (1.0, end << 8 | (opacity * 255.0).round() as u32)];
    }
    let angle = fill.attr("angle").and_then(vml_fraction).unwrap_or(0.0);
    let mut focus = fill.attr("focus").and_then(vml_fraction).unwrap_or(0.0).clamp(-1.0, 1.0);
    if fill.attr("type") == Some("gradient") {
        if there_and_back(focus) && [-45.0, -90.0, -135.0].contains(&angle) {
            focus = -focus;
        } else if angle == 180.0 {
            focus = if focus.abs() == 1.0 { 0.0 } else if focus == 0.0 { 1.0 } else { focus };
        }
    }
    let back = focus < 0.0;
    let peak = if back { -focus } else { 1.0 - focus };
    let ways = [(0.0, peak), (1.0, peak - 1.0)];
    let mut stops: Vec<_> = ways.iter().filter(|w| w.1 != 0.0).flat_map(|(from, by)| {
        colors.iter().map(move |(t, c)| (from + by * if back { 1.0 - t } else { *t }, *c))
    }).collect();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    stops.dedup();
    (stops, blend)
}

fn there_and_back(focus: f32) -> bool {
    focus.abs() > 0.0 && focus.abs() < 1.0
}

/// `fill darken(118)` and `fill lighten(118)`: that share, of 255, of the way from black or white.
pub(super) fn shade(v: &str, fill: u32) -> Option<u32> {
    let (kind, n) = v.trim().strip_prefix("fill ")?.trim_end_matches(')').split_once('(')?;
    let to = match kind {
        "darken" => 0.0,
        "lighten" => 255.0,
        _ => return None,
    };
    let n = n.trim().parse::<f32>().ok()?.clamp(0.0, 255.0) / 255.0;
    Some([16, 8, 0].iter().fold(0, |c, s| c << 8 | (to + ((fill >> s & 255) as f32 - to) * n).round() as u32))
}
