//! Page backgrounds with a VML gradient, as Word prints them: a small tile over the whole page
//! (all measured in Word).

use super::read::{vml_color, vml_fraction};
use crate::xml::El;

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
    let mut focus = fill.attr("focus").and_then(vml_fraction).unwrap_or(0.0).clamp(-1.0, 1.0);
    let angle = fill.attr("angle").and_then(vml_fraction).unwrap_or(0.0);
    let there_and_back = focus.abs() > 0.0 && focus.abs() < 1.0;
    let diagonal = angle == -45.0 || angle == -135.0;
    if !radial && there_and_back && (diagonal || angle == -90.0) {
        focus = -focus;
    }
    let ramp = Ramp::new(fill, start, focus);
    let pair = |k: &str| fill.attr(k).map(|v| {
        let mut n = v.split(',').map(|v| vml_fraction(v).unwrap_or(0.0));
        [n.next().unwrap_or(0.0), n.next().unwrap_or(0.0)]
    });
    let (at, size) = (pair("focusposition").unwrap_or_default(), pair("focussize").unwrap_or_default());
    let from_corner = fill.child("o:fill").and_then(|f| f.attr("type")) == Some("gradientCenter") && !(at == [0.5; 2] && size == [0.0; 2]);
    // The large one is for gradients that aren't among those Word itself makes.
    let large = if radial { !from_corner } else { !diagonal && (there_and_back || ![0.0, -90.0, 180.0, -180.0].contains(&angle)) };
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
    let scale = if radial { 4.0 / 3.0 } else { SCALE };
    let (pw, ph) = ((tw * scale + 0.2) as u32, (th * scale + 0.2) as u32);
    // Where the gradient comes from in the tile: the focus box shrunk to a point.
    let from = [0, 1].map(|i| {
        let (before, after) = (at[i].clamp(0.0, 1.0), (1.0 - at[i] - size[i]).clamp(0.0, 1.0));
        if before + after > 0.0 { before / (before + after) } else { 0.5 }
    });
    let img = image::RgbImage::from_fn(pw, ph, |px, py| {
        let (x, y) = ((px as f32 + 0.5) / (w * scale), (py as f32 + 0.5) / (h * scale));
        let t = if radial {
            let out = |v: f32, c: f32| if v < c { (c - v) / c } else { (v - c) / (1.0 - c).max(f32::EPSILON) };
            1.0 - out(x, from[0]).max(out(y, from[1]))
        } else {
            // From the start colour's corner: zero runs up, 90 to the left.
            let v = 0.5 - ((x - 0.5) * sin + (y - 0.5) * cos) / reach;
            let v = v.rem_euclid(2.0);
            if v > 1.0 { 2.0 - v } else { v }
        };
        image::Rgb(ramp.at(t))
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some((out.into_inner(), tw, th))
}

/// The colours along a gradient, from its edge to its focus.
struct Ramp {
    stops: Vec<(f32, [f32; 3])>,
    sigma: bool,
    gamma: f32,
}

impl Ramp {
    fn new(fill: &El, start: u32, focus: f32) -> Self {
        let method = fill.attr("method").unwrap_or("linear sigma");
        let (mut sigma, mut gamma) = match method {
            "none" => (false, 1.0),
            "sigma" => (true, 1.0),
            "linear" => (false, 2.2),
            _ => (true, 2.2),
        };
        // A list of colours goes evenly from one to the next, whatever the method.
        if fill.attr("colors").is_some_and(|c| c.contains(';')) {
            (sigma, gamma) = (false, 1.0);
        }
        let rgb = |c: u32| [c >> 16, c >> 8, c].map(|v| ((v & 255) as f32 / 255.0).powf(gamma));
        // From the start colour to the other one.
        let mut colors: Vec<(f32, [f32; 3])> = fill.attr("colors").unwrap_or("").split(';').filter_map(|s| {
            let (pos, color) = s.trim().split_once(char::is_whitespace)?;
            Some((vml_fraction(pos).filter(|t| (0.0..=1.0).contains(t))?, rgb(vml_color(color)?)))
        }).collect();
        colors.sort_by(|a, b| a.0.total_cmp(&b.0));
        if colors.len() < 2 {
            let end = fill.attr("color2").and_then(|v| shade(v, start).or_else(|| vml_color(v))).unwrap_or(0xFFFFFF);
            colors = vec![(0.0, rgb(start)), (1.0, rgb(end))];
        }
        // It gets to the other colour at the focus, counted from the far end, and goes back; with
        // a negative one the colours swap and it counts from the near end.
        let back = focus < 0.0;
        let peak = if back { -focus } else { 1.0 - focus };
        let ways = [(0.0, peak), (1.0, peak - 1.0)];
        let mut stops: Vec<_> = ways.iter().filter(|w| w.1 != 0.0).flat_map(|(from, by)| {
            colors.iter().map(move |(t, c)| (from + by * if back { 1.0 - t } else { *t }, *c))
        }).collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ramp { stops, sigma, gamma }
    }

    fn at(&self, t: f32) -> [u8; 3] {
        let i = self.stops.partition_point(|s| s.0 <= t).clamp(1, self.stops.len() - 1);
        let ((a, from), (b, to)) = (self.stops[i - 1], self.stops[i]);
        let mut f = ((t - a) / (b - a).max(f32::EPSILON)).clamp(0.0, 1.0);
        if self.sigma {
            f = bell(f);
        }
        [0, 1, 2].map(|k| ((from[k] + (to[k] - from[k]) * f).powf(1.0 / self.gamma) * 255.0).round() as u8)
    }
}

/// A normal distribution's share up to `t`, over two standard deviations each side.
fn bell(t: f32) -> f32 {
    let x = (t - 0.5) * 4.0 / std::f32::consts::SQRT_2;
    // Abramowitz and Stegun 7.1.27.
    let a = x.abs();
    let erf = 1.0 - (1.0 + a * (0.278393 + a * (0.230389 + a * (0.000972 + a * 0.078108)))).powi(-4);
    (0.5 + 0.5 * erf.copysign(x) / 0.9545).clamp(0.0, 1.0)
}

/// `fill darken(118)` and `fill lighten(118)`: that share, of 255, of the way from black or white.
fn shade(v: &str, fill: u32) -> Option<u32> {
    let (kind, n) = v.trim().strip_prefix("fill ")?.trim_end_matches(')').split_once('(')?;
    let to = match kind {
        "darken" => 0.0,
        "lighten" => 255.0,
        _ => return None,
    };
    let n = n.trim().parse::<f32>().ok()?.clamp(0.0, 255.0) / 255.0;
    Some([16, 8, 0].iter().fold(0, |c, s| c << 8 | (to + ((fill >> s & 255) as f32 - to) * n).round() as u32))
}
