//! ODT (OpenDocument Text): read into the model natively and write a fresh package.

mod enhanced;
mod mathml;
mod read;
mod write;

pub use read::read;
pub use write::write;

use quire_model::Rgb;

/// ODF style names → our ids ("Standard" is Normal text, "Heading_20_1" is Heading1).
pub(crate) fn from_odf_style_id(name: &str) -> String {
    match name {
        "Standard" | "Default_20_Paragraph_20_Style" => "Normal".into(),
        n if n.starts_with("Heading_20_") => format!("Heading{}", &n["Heading_20_".len()..]),
        "Internet_20_link" | "Internet_20_Link" => "Hyperlink".into(),
        n => n.into(),
    }
}

pub(crate) fn to_odf_style_id(id: &str) -> String {
    match id {
        "Normal" => "Standard".into(),
        "Hyperlink" => "Internet_20_link".into(),
        n if n.starts_with("Heading") && n[7..].parse::<u8>().is_ok() => format!("Heading_20_{}", &n[7..]),
        n => n.replace(' ', "_20_"),
    }
}

pub(crate) fn parse_color(s: &str) -> Option<Rgb> {
    let s = s.trim();
    if s == "transparent" {
        return None;
    }
    Rgb::from_hex(s)
}
