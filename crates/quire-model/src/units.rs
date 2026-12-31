//! Units. The model stores lengths the way OOXML does (twips, half-points, EMUs) so DOCX
//! round-trips losslessly; layout converts to points (`f32`) at the edge.

/// 1/20 of a point (1/1440 inch).
pub type Twips = i32;
/// 1/2 of a point: OOXML font sizes.
pub type HalfPt = u16;
/// English Metric Units: 914_400 per inch, 12_700 per point.
pub type Emu = i64;

pub const TWIPS_PER_PT: f32 = 20.0;
pub const EMU_PER_PT: f64 = 12_700.0;
pub const TWIPS_PER_INCH: i32 = 1440;

#[inline]
pub fn twips_to_pt(t: Twips) -> f32 {
    t as f32 / TWIPS_PER_PT
}

#[inline]
pub fn pt_to_twips(pt: f32) -> Twips {
    (pt * TWIPS_PER_PT).round() as Twips
}

#[inline]
pub fn emu_to_pt(e: Emu) -> f32 {
    (e as f64 / EMU_PER_PT) as f32
}

#[inline]
pub fn pt_to_emu(pt: f32) -> Emu {
    (pt as f64 * EMU_PER_PT).round() as Emu
}

/// The place of a positioned table (`w:tblpX`/`w:tblpY`) or text frame (`w:framePr`'s `x`/`y`) in
/// points. Word stores it a twip more than it is, 0 for none ([MS-DOC] `XAS_plusOne`), except how
/// far it's below the text (measured in Word).
#[inline]
pub fn placed_to_pt(t: Twips, below_text: bool) -> f32 {
    twips_to_pt(t - i32::from(t != 0 && !below_text))
}

/// 635 EMUs per twip.
#[inline]
pub fn twips_to_emu(t: Twips) -> Emu {
    t as Emu * 635
}

#[inline]
pub fn emu_to_twips(e: Emu) -> Twips {
    (e / 635) as Twips
}

#[inline]
pub fn half_pt_to_pt(h: HalfPt) -> f32 {
    h as f32 / 2.0
}

#[inline]
pub fn pt_to_half_pt(pt: f32) -> HalfPt {
    (pt * 2.0).round().clamp(1.0, 3276.0) as HalfPt
}

/// Parses a CSS/ODF length ("2.54cm", "1in", "12pt", "10mm", "0.5pc", "96px") into twips.
pub fn parse_length_twips(s: &str) -> Option<Twips> {
    let s = s.trim();
    let split = s
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let v: f64 = num.trim().parse().ok()?;
    let pt = match unit.trim() {
        "pt" | "" => v,
        "in" => v * 72.0,
        "cm" => v * 72.0 / 2.54,
        "mm" => v * 72.0 / 25.4,
        "pc" => v * 12.0,
        "px" => v * 0.75,
        _ => return None,
    };
    Some((pt * 20.0).round() as Twips)
}

/// Formats twips as an ODF length in inches with enough precision to round-trip.
pub fn twips_to_odf_in(t: Twips) -> String {
    let v = t as f64 / 1440.0;
    let mut s = format!("{v:.4}");
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s.push_str("in");
    s
}

/// Formats points for ODF ("11pt", "10.5pt").
pub fn pt_to_odf(pt: f32) -> String {
    let mut s = format!("{pt:.2}");
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s.push_str("pt");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        assert_eq!(parse_length_twips("1in"), Some(1440));
        assert_eq!(parse_length_twips("2.54cm"), Some(1440));
        assert_eq!(parse_length_twips("12pt"), Some(240));
        assert_eq!(parse_length_twips("-0.25in"), Some(-360));
        assert_eq!(twips_to_odf_in(1440), "1in");
        assert_eq!(twips_to_odf_in(720), "0.5in");
        assert_eq!(pt_to_odf(11.0), "11pt");
    }
}
