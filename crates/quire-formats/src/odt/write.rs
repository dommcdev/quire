//! Model → ODT.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{Cursor, Write};

use quire_model::numbering::*;
use quire_model::style::*;
use quire_model::units::{pt_to_odf, twips_to_odf_in};
use quire_model::*;

use super::to_odf_style_id;
use crate::xml::escape;
use crate::Error;

const NS: &str = concat!(
    " xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\"",
    " xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\"",
    " xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\"",
    " xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\"",
    " xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\"",
    " xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\"",
    " xmlns:xlink=\"http://www.w3.org/1999/xlink\"",
    " xmlns:dc=\"http://purl.org/dc/elements/1.1/\"",
    " xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\"",
    " xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\"",
    " xmlns:loext=\"urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0\"",
    " xmlns:quire=\"https://quire.app/ns/odf\"",
    " office:version=\"1.3\""
);

fn len(t: Twips) -> String {
    twips_to_odf_in(t)
}

type Twips = i32;

fn color(c: Rgb) -> String {
    format!("#{:06x}", c.0)
}

fn border(b: &Option<Border>) -> Option<String> {
    let b = b.as_ref()?;
    if b.style == BorderStyle::None {
        return Some("none".into());
    }
    let style = match b.style.drawn() {
        BorderStyle::Double => "double",
        BorderStyle::Dotted => "dotted",
        BorderStyle::Dashed => "dashed",
        _ => "solid",
    };
    let c = b.color.rgb().unwrap_or(Rgb::BLACK);
    Some(format!("{}pt {style} {}", b.size as f32 / 8.0, color(c)))
}

fn para_attrs(p: &ParaProps, extra_break_after: bool) -> String {
    let mut s = String::new();
    if let Some(a) = p.align {
        let v = match a {
            Align::Left => "start",
            Align::Center => "center",
            Align::Right => "end",
            Align::Justify | Align::Distribute | Align::LowKashida | Align::MediumKashida | Align::HighKashida => "justify",
        };
        write!(s, " fo:text-align=\"{v}\"").ok();
    }
    if let Some(v) = p.indent_left {
        write!(s, " fo:margin-left=\"{}\"", len(v)).ok();
    }
    if let Some(v) = p.indent_right {
        write!(s, " fo:margin-right=\"{}\"", len(v)).ok();
    }
    if let Some(v) = p.indent_first {
        write!(s, " fo:text-indent=\"{}\"", len(v)).ok();
    }
    if let Some(v) = p.space_before {
        write!(s, " fo:margin-top=\"{}\"", len(v)).ok();
    }
    if let Some(v) = p.space_after {
        write!(s, " fo:margin-bottom=\"{}\"", len(v)).ok();
    }
    match p.line {
        Some(LineSpacing::Multiple(m)) => {
            write!(s, " fo:line-height=\"{}%\"", (m * 100.0).round() as i32).ok();
        }
        Some(LineSpacing::Exact(t)) => {
            write!(s, " fo:line-height=\"{}\"", len(t)).ok();
        }
        Some(LineSpacing::AtLeast(t)) => {
            write!(s, " style:line-height-at-least=\"{}\"", len(t)).ok();
        }
        None => {}
    }
    if p.keep_next == Some(true) {
        s.push_str(" fo:keep-with-next=\"always\"");
    }
    if p.keep_lines == Some(true) {
        s.push_str(" fo:keep-together=\"always\"");
    }
    if p.page_break_before == Some(true) {
        s.push_str(" fo:break-before=\"page\"");
    }
    if extra_break_after {
        s.push_str(" fo:break-after=\"page\"");
    }
    if let Some(w) = p.widow_control {
        let n = if w { 2 } else { 0 };
        write!(s, " fo:widows=\"{n}\" fo:orphans=\"{n}\"").ok();
    }
    if p.contextual_spacing == Some(true) {
        s.push_str(" style:contextual-spacing=\"true\"");
    }
    if let Some(c) = p.shading.flatten() {
        write!(s, " fo:background-color=\"{}\"", color(c)).ok();
    }
    if let Some(b) = &p.borders {
        for (name, v) in [
            ("top", &b.top),
            ("bottom", &b.bottom),
            ("left", &b.left),
            ("right", &b.right),
        ] {
            if let Some(v) = border(v) {
                write!(s, " fo:border-{name}=\"{v}\"").ok();
            }
        }
        if b.bottom.is_some() {
            s.push_str(" fo:padding-bottom=\"0.02in\"");
        }
    }
    s
}

fn tab_stops(p: &ParaProps) -> String {
    let Some(tabs) = &p.tabs else {
        return String::new();
    };
    if tabs.is_empty() {
        return String::new();
    }
    let left = p.indent_left.unwrap_or(0);
    let mut s = String::from("<style:tab-stops>");
    for t in tabs
        .iter()
        .filter(|t| t.align != TabAlign::Clear && t.align != TabAlign::Bar)
    {
        let ty = match t.align {
            TabAlign::Center => " style:type=\"center\"",
            TabAlign::Right => " style:type=\"right\"",
            TabAlign::Decimal => " style:type=\"char\" style:char=\".\"",
            _ => "",
        };
        let leader = match t.leader {
            TabLeader::Dot | TabLeader::MiddleDot => {
                " style:leader-style=\"dotted\" style:leader-text=\".\""
            }
            TabLeader::Hyphen => " style:leader-style=\"solid\" style:leader-text=\"-\"",
            TabLeader::Underscore => " style:leader-style=\"solid\" style:leader-text=\"_\"",
            TabLeader::None => "",
        };
        write!(
            s,
            "<style:tab-stop style:position=\"{}\"{ty}{leader}/>",
            len(t.pos - left)
        )
        .ok();
    }
    s.push_str("</style:tab-stops>");
    s
}

fn font_name(f: &Option<FontRef>, theme: &Theme) -> Option<String> {
    match f {
        Some(FontRef::Name(n)) => Some(n.to_string()),
        Some(FontRef::Theme(t)) => Some(theme.font(*t).to_owned()).filter(|s| !s.is_empty()),
        None => None,
    }
}

fn text_attrs(c: &CharProps, theme: &Theme, fonts: &mut BTreeSet<String>) -> String {
    let mut s = String::new();
    if let Some(f) = c.symbol.as_ref().map(|s| s.font.to_string()).or_else(|| font_name(&c.fonts.ascii, theme)) {
        write!(s, " style:font-name=\"{}\"", escape(&f)).ok();
        fonts.insert(f);
    }
    if let Some(sz) = c.size {
        let pt = pt_to_odf(sz as f32 / 2.0);
        write!(s, " fo:font-size=\"{pt}\" style:font-size-asian=\"{pt}\" style:font-size-complex=\"{pt}\"").ok();
    }
    if let Some(b) = c.bold {
        let w = if b { "bold" } else { "normal" };
        write!(s, " fo:font-weight=\"{w}\" style:font-weight-asian=\"{w}\" style:font-weight-complex=\"{w}\"").ok();
    }
    if let Some(i) = c.italic {
        let v = if i { "italic" } else { "normal" };
        write!(s, " fo:font-style=\"{v}\" style:font-style-asian=\"{v}\" style:font-style-complex=\"{v}\"").ok();
    }
    if let Some(u) = c.underline {
        let (st, ty) = match u.drawn() {
            Underline::None => ("none", ""),
            Underline::Double => ("solid", " style:text-underline-type=\"double\""),
            Underline::Dotted => ("dotted", ""),
            Underline::Dashed => ("dash", ""),
            Underline::Wave => ("wave", ""),
            Underline::Thick => ("solid", " style:text-underline-width=\"bold\""),
            Underline::Words => ("solid", " style:text-underline-mode=\"skip-white-space\""),
            _ => ("solid", ""),
        };
        write!(s, " style:text-underline-style=\"{st}\"{ty}").ok();
        if u != Underline::None {
            if u != Underline::Thick {
                s.push_str(" style:text-underline-width=\"auto\"");
            }
            match c.underline_color.and_then(Color::rgb) {
                Some(rgb) => {
                    write!(s, " style:text-underline-color=\"#{}\"", rgb.hex()).ok();
                }
                _ => s.push_str(" style:text-underline-color=\"font-color\""),
            }
        }
    }
    if let Some(st) = c.strike {
        write!(
            s,
            " style:text-line-through-style=\"{}\"",
            if st { "solid" } else { "none" }
        )
        .ok();
    }
    if c.dstrike == Some(true) {
        s.push_str(
            " style:text-line-through-style=\"solid\" style:text-line-through-type=\"double\"",
        );
    }
    match c.color {
        Some(Color::Rgb(r) | Color::Theme(r, _)) => {
            write!(s, " fo:color=\"{}\"", color(r)).ok();
        }
        Some(Color::Auto) => s.push_str(" style:use-window-font-color=\"true\""),
        None => {}
    }
    match (c.highlight, c.shading) {
        (Some(Highlight::Rgb(h)), _) | (_, Some(h)) => {
            write!(s, " fo:background-color=\"{}\"", color(h)).ok();
        }
        (Some(Highlight::None), None) => s.push_str(" fo:background-color=\"transparent\""),
        _ => {}
    }
    match c.vert_align {
        Some(VertAlign::Super) => s.push_str(" style:text-position=\"super 58%\""),
        Some(VertAlign::Sub) => s.push_str(" style:text-position=\"sub 58%\""),
        Some(VertAlign::Baseline) => s.push_str(" style:text-position=\"0% 100%\""),
        None => {}
    }
    if let Some(sc) = c.small_caps {
        write!(
            s,
            " fo:font-variant=\"{}\"",
            if sc { "small-caps" } else { "normal" }
        )
        .ok();
    }
    if let Some(cp) = c.caps {
        write!(
            s,
            " fo:text-transform=\"{}\"",
            if cp { "uppercase" } else { "none" }
        )
        .ok();
    }
    if let Some(sp) = c.spacing {
        write!(s, " fo:letter-spacing=\"{}\"", len(sp)).ok();
    }
    if let Some(k) = c.kern {
        write!(s, " style:letter-kerning=\"{}\"", k > 0).ok();
    }
    if c.hidden == Some(true) {
        s.push_str(" text:display=\"none\"");
    }
    if let Some(l) = &c.lang {
        let mut parts = l.split(['-', '_']);
        if let (Some(lang), Some(country)) = (parts.next(), parts.next()) {
            write!(
                s,
                " fo:language=\"{}\" fo:country=\"{}\"",
                escape(lang),
                escape(country)
            )
            .ok();
        }
    }
    s
}

struct Ctx<'a> {
    doc: &'a Document,
    fonts: BTreeSet<String>,
    /// (parent, attrs) → name; the master page it starts follows the parent on a second line.
    para_styles: BTreeMap<(String, String), String>,
    text_styles: BTreeMap<String, String>,
    cell_styles: BTreeMap<String, String>,
    other_auto: String,
    pictures: BTreeSet<String>,
    /// MathML of the equations: "Object 1" and on.
    formulas: Vec<String>,
    table_n: usize,
    frame_n: usize,
    lists_started: BTreeSet<i32>,
    section_n: usize,
    /// The master page the next paragraph starts, and the number of its first page.
    starts: Option<(String, Option<u32>)>,
    /// `text:changed-region`s for suggested insertions and deletions, and how many.
    tracked: String,
    change_n: usize,
    /// Open insertion change id spanning a suggested paragraph break into the next paragraph.
    pending_insert_end: Option<String>,
}

impl Ctx<'_> {
    /// A tracked-change region for a suggestion (with the text a deletion took out); its id.
    fn change_region(&mut self, r: &Revision, deleted: Option<&str>) -> String {
        self.change_n += 1;
        let id = format!("ct{}", self.change_n);
        let info = format!("<office:change-info><dc:creator>{}</dc:creator><dc:date>{}</dc:date></office:change-info>", escape(&r.author), escape(r.date.as_deref().unwrap_or("1970-01-01T00:00:00").trim_end_matches('Z')));
        match deleted {
            Some(t) => {
                let t: String = t.chars().filter(|c| *c != OBJ).collect();
                write!(self.tracked, "<text:changed-region xml:id=\"{id}\" text:id=\"{id}\"><text:deletion>{info}<text:p>{}</text:p></text:deletion></text:changed-region>", escape(&t)).ok();
            }
            None => {
                write!(self.tracked, "<text:changed-region xml:id=\"{id}\" text:id=\"{id}\"><text:insertion>{info}</text:insertion></text:changed-region>").ok();
            }
        }
        id
    }

    /// A tracked-change region representing a deleted paragraph break.
    fn deleted_break_region(&mut self, r: &Revision) -> String {
        self.change_n += 1;
        let id = format!("ct{}", self.change_n);
        let info = format!("<office:change-info><dc:creator>{}</dc:creator><dc:date>{}</dc:date></office:change-info>", escape(&r.author), escape(r.date.as_deref().unwrap_or("1970-01-01T00:00:00").trim_end_matches('Z')));
        write!(self.tracked, "<text:changed-region xml:id=\"{id}\" text:id=\"{id}\"><text:deletion>{info}<text:p/><text:p/></text:deletion></text:changed-region>").ok();
        id
    }

    /// A picture's graphic style (placement, wrapping, crop, colour adjustments) and its frame's
    /// anchoring attributes.
    fn image_style(&mut self, img: &Image) -> (String, String) {
        let mut gp = String::new();
        let mut place = " text:anchor-type=\"as-char\"".to_owned();
        if let Some(a) = &img.anchor {
            let rel = |r: AnchorRel, horiz: bool| match r {
                AnchorRel::Page => "page",
                AnchorRel::Margin => "page-content",
                _ if horiz => "paragraph",
                _ => "paragraph",
            };
            let pos = |al: Option<PosAlign>, horiz: bool| match (al, horiz) {
                (None, true) => "from-left",
                (None, false) => "from-top",
                (Some(PosAlign::Start), true) => "left",
                (Some(PosAlign::Start), false) => "top",
                (Some(PosAlign::Center), true) => "center",
                (Some(PosAlign::Center), false) => "middle",
                (Some(PosAlign::End), true) => "right",
                (Some(PosAlign::End), false) => "bottom",
                (Some(PosAlign::Inside), true) => "inside",
                (Some(PosAlign::Outside), true) => "outside",
                (Some(PosAlign::Inside), false) => "top",
                (Some(PosAlign::Outside), false) => "bottom",
            };
            let (wrap, through) = match a.wrap {
                Wrap::Square | Wrap::Tight | Wrap::Through => (
                    match a.wrap_side {
                        WrapSide::Left => "left",
                        WrapSide::Right => "right",
                        WrapSide::Largest => "biggest",
                        WrapSide::BothSides => "parallel",
                    },
                    "",
                ),
                Wrap::TopBottom => ("none", ""),
                Wrap::None => ("run-through", if a.behind { " style:run-through=\"background\"" } else { " style:run-through=\"foreground\"" }),
            };
            write!(
                gp,
                " style:wrap=\"{wrap}\"{through} style:horizontal-pos=\"{}\" style:horizontal-rel=\"{}\" style:vertical-pos=\"{}\" style:vertical-rel=\"{}\"",
                pos(a.align_x, true),
                rel(a.rel_x, true),
                pos(a.align_y, false),
                rel(a.rel_y, false)
            )
            .ok();
            place = format!(" text:anchor-type=\"paragraph\" svg:x=\"{}\" svg:y=\"{}\"", pt_to_odf(units::emu_to_pt(a.x)), pt_to_odf(units::emu_to_pt(a.y)));
        }
        // Crops are lengths off the picture's own size (its pixels at 96 dpi).
        if img.cropped()
            && let Some((pw, ph)) = self.doc.media(&img.media).and_then(|m| crate::metafile::raster_size(&m.data))
        {
            let (w, h) = (pw as f32 * 0.75, ph as f32 * 0.75);
            let c = img.crop;
            write!(gp, " fo:clip=\"rect({}, {}, {}, {})\"", pt_to_odf(c[1] * h), pt_to_odf(c[2] * w), pt_to_odf(c[3] * h), pt_to_odf(c[0] * w)).ok();
        }
        let a = &img.adjust;
        if let Some([dark, light]) = a.duotone {
            // Greyscale plus RGB channel shifts give LibreOffice a close tint; `quire:duotone`
            // keeps the exact two-colour map for Quire round-trips.
            gp.push_str(" draw:color-mode=\"greyscale\"");
            let shift = |d: u8, l: u8| (((d as f32 + l as f32) * 0.5 - 127.5) / 255.0 * 100.0).round() as i32;
            write!(
                gp,
                " draw:red=\"{}%\" draw:green=\"{}%\" draw:blue=\"{}%\" quire:duotone=\"{} {}\"",
                shift(dark.r(), light.r()),
                shift(dark.g(), light.g()),
                shift(dark.b(), light.b()),
                color(dark),
                color(light),
            )
            .ok();
        } else if a.gray {
            gp.push_str(" draw:color-mode=\"greyscale\"");
        }
        if a.bright.abs() > 1e-4 {
            write!(gp, " draw:luminance=\"{:.0}%\"", a.bright * 100.0).ok();
        }
        if a.contrast.abs() > 1e-4 {
            write!(gp, " draw:contrast=\"{:.0}%\"", a.contrast * 100.0).ok();
        }
        if a.transparency > 1e-4 {
            write!(gp, " draw:image-opacity=\"{:.0}%\"", (1.0 - a.transparency) * 100.0).ok();
        }
        if gp.is_empty() {
            return (String::new(), place);
        }
        let name = format!("fr{}", self.frame_n);
        write!(self.other_auto, "<style:style style:name=\"{name}\" style:family=\"graphic\"><style:graphic-properties{gp}/></style:style>").ok();
        (format!(" draw:style-name=\"{name}\""), place)
    }

    fn para_style(&mut self, p: &Paragraph) -> String {
        let mut parent = p
            .props
            .style
            .as_deref()
            .map_or("Standard".to_owned(), to_odf_style_id);
        let mut direct = p.props.clone();
        direct.style = None;
        direct.numbering = None;
        let break_after = p.text.contains(PAGE_BREAK);
        let theme = self.doc.theme.clone();
        // Paragraph text properties apply to all its text in ODF, so the mark's formatting (which
        // in Word only shapes the empty line) is written only for empty paragraphs.
        // A list paragraph's mark also formats its label: it's written when every run already
        // has the same formatting, so no text changes.
        let mark = if p.is_empty() {
            text_attrs(&p.mark, &theme, &mut self.fonts)
        } else if p.props.numbering.is_some() {
            let m = text_attrs(&p.mark, &theme, &mut self.fonts);
            let runs: Vec<String> = p.looks().iter().map(|r| text_attrs(&r.props, &theme, &mut self.fonts)).collect();
            // ` name="value"` attributes.
            let parts: Vec<&str> = m.split('"').collect();
            let tokens: Vec<String> = parts.chunks(2).filter(|c| c.len() == 2).map(|c| format!("{}\"{}\"", c[0], c[1])).collect();
            if !runs.is_empty() && runs.iter().all(|r| tokens.iter().all(|t| r.contains(t.as_str()))) { m } else { String::new() }
        } else {
            String::new()
        };
        let mut pa = para_attrs(&direct, break_after);
        let starts = self.starts.take();
        if let Some((master, number)) = &starts {
            write!(parent, "\n{master}").ok();
            write!(pa, " style:page-number=\"{}\"", number.map_or("auto".to_owned(), |n| n.to_string())).ok();
        }
        let attrs = format!("{pa}|{}|{mark}", tab_stops(&direct));
        if attrs == "||" {
            return parent;
        }
        let n = self.para_styles.len() + 1;
        self.para_styles
            .entry((parent, attrs))
            .or_insert_with(|| format!("P{n}"))
            .clone()
    }

    fn text_style(&mut self, c: &CharProps) -> Option<String> {
        let mut d = c.clone();
        d.link = None;
        let parent = d.style.take().filter(|s| &**s != "Hyperlink");
        let theme = self.doc.theme.clone();
        let attrs = text_attrs(&d, &theme, &mut self.fonts);
        if attrs.is_empty() && parent.is_none() {
            return None;
        }
        let key = format!(
            "{}|{attrs}",
            parent.as_deref().map(to_odf_style_id).unwrap_or_default()
        );
        let n = self.text_styles.len() + 1;
        Some(
            self.text_styles
                .entry(key)
                .or_insert_with(|| format!("T{n}"))
                .clone(),
        )
    }

    fn write_inline(&mut self, p: &Paragraph, out: &mut String, note_body: bool) {
        let mut obj = 0usize;
        let mut markers: Vec<&Marker> = p.markers.iter().collect();
        markers.sort_by_key(|m| m.at);
        let mut mi = 0;
        let mut cuts: Vec<usize> = p
            .looks()
            .iter()
            .map(|r| r.end as usize)
            .chain(markers.iter().map(|m| m.at as usize))
            .chain([0])
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut prev_space = false;
        for w in cuts
            .windows(2)
            .map(|w| (w[0], w[1]))
            .chain(std::iter::once((p.len(), p.len())))
        {
            let (a, b) = w;
            while mi < markers.len() && markers[mi].at as usize <= a {
                match &markers[mi].kind {
                    MarkerKind::BookmarkStart { name, .. } => {
                        write!(out, "<text:bookmark-start text:name=\"{}\"/>", escape(name)).ok();
                    }
                    MarkerKind::BookmarkEnd { id } => {
                        let name = p.markers.iter().find_map(|m| match &m.kind {
                            MarkerKind::BookmarkStart { id: i, name } if i == id => {
                                Some(name.clone())
                            }
                            _ => None,
                        });
                        if let Some(n) = name {
                            write!(out, "<text:bookmark-end text:name=\"{}\"/>", escape(&n)).ok();
                        }
                    }
                    MarkerKind::CommentStart(id) => {
                        if let Some(c) = self.doc.comments.iter().find(|c| c.id == *id) {
                            write!(out, "<office:annotation office:name=\"__Annotation__{id}\"><dc:creator>{}</dc:creator>", escape(&c.author)).ok();
                            if let Some(d) = &c.date {
                                write!(out, "<dc:date>{}</dc:date>", escape(d)).ok();
                            }
                            let blocks = c.blocks.clone();
                            for b in &blocks {
                                if let Block::Para(cp) = b {
                                    out.push_str("<text:p>");
                                    self.write_inline(cp, out, false);
                                    out.push_str("</text:p>");
                                }
                            }
                            out.push_str("</office:annotation>");
                        }
                    }
                    MarkerKind::CommentEnd(id) => {
                        write!(
                            out,
                            "<office:annotation-end office:name=\"__Annotation__{id}\"/>"
                        )
                        .ok();
                    }
                    MarkerKind::WrapOpen { .. } | MarkerKind::WrapClose { .. } | MarkerKind::Raw(_) | MarkerKind::Cut | MarkerKind::FieldStart(_) | MarkerKind::FieldEnd(_) => {}
                }
                mi += 1;
            }
            if a >= b {
                continue;
            }
            let ri = p.run_at(a, false).unwrap_or(0);
            let props = p.runs.get(ri).map(|r| r.props.clone()).unwrap_or_default();
            // Suggested deletions leave a marker (their text goes in the change region);
            // insertions are bracketed by change marks.
            if let Some(r) = props.rev.as_deref().filter(|r| r.kind == RevKind::Delete) {
                let r = r.clone();
                let id = self.change_region(&r, Some(&p.text[a..b]));
                write!(out, "<text:change text:change-id=\"{id}\"/>").ok();
                obj += p.text[a..b].matches(OBJ).count();
                continue;
            }
            let inserted = match props.rev.as_deref().filter(|r| r.kind == RevKind::Insert) {
                Some(r) => {
                    let r = r.clone();
                    Some(self.change_region(&r, None))
                }
                None => None,
            };
            if let Some(id) = &inserted {
                write!(out, "<text:change-start text:change-id=\"{id}\"/>").ok();
            }
            if let Some(l) = &props.link {
                write!(
                    out,
                    "<text:a xlink:type=\"simple\" xlink:href=\"{}\">",
                    escape(l)
                )
                .ok();
            }
            let span = self.text_style(&props);
            if let Some(s) = &span {
                write!(out, "<text:span text:style-name=\"{s}\">").ok();
            }
            let seg = &p.text[a..b];
            let mut spaces = 0usize;
            let flush_spaces = |out: &mut String, spaces: &mut usize, prev_space: &mut bool| {
                if *spaces == 0 {
                    return;
                }
                // ODF collapses runs of spaces: the first is literal, the rest `text:s`.
                let mut n = *spaces;
                if !*prev_space {
                    out.push(' ');
                    n -= 1;
                }
                if n > 0 {
                    if n == 1 {
                        out.push_str("<text:s/>")
                    } else {
                        write!(out, "<text:s text:c=\"{n}\"/>").ok();
                    }
                }
                *spaces = 0;
                *prev_space = true;
            };
            for ch in seg.chars() {
                if ch == ' ' {
                    spaces += 1;
                    continue;
                }
                flush_spaces(out, &mut spaces, &mut prev_space);
                prev_space = false;
                match ch {
                    '\t' => out.push_str("<text:tab/>"),
                    '\n' => out.push_str("<text:line-break/>"),
                    PAGE_BREAK | COLUMN_BREAK => {}
                    OBJ => {
                        if let Some(o) = p.objects.get(obj) {
                            self.write_object(o, out, note_body);
                        }
                        obj += 1;
                    }
                    '<' => out.push_str("&lt;"),
                    '>' => out.push_str("&gt;"),
                    '&' => out.push_str("&amp;"),
                    c if (c as u32) < 0x20 => {}
                    c => out.push(c),
                }
            }
            // A trailing space at a span edge: write it literally (and as text:s if needed).
            if spaces > 0 {
                flush_spaces(out, &mut spaces, &mut prev_space);
            }
            if span.is_some() {
                out.push_str("</text:span>");
            }
            if props.link.is_some() {
                out.push_str("</text:a>");
            }
            if let Some(id) = &inserted {
                write!(out, "<text:change-end text:change-id=\"{id}\"/>").ok();
            }
        }
    }

    fn write_object(&mut self, o: &Inline, out: &mut String, note_body: bool) {
        match o {
            Inline::Image(img) => {
                self.frame_n += 1;
                self.pictures.insert(img.media.to_string());
                let w = units::emu_to_pt(img.cx);
                let h = units::emu_to_pt(img.cy);
                let (style, place) = self.image_style(img);
                write!(
                    out,
                    "<draw:frame draw:name=\"Image{}\"{style}{place} svg:width=\"{}\" svg:height=\"{}\" draw:z-index=\"{}\"><draw:image xlink:href=\"Pictures/{}\" xlink:type=\"simple\" xlink:show=\"embed\" xlink:actuate=\"onLoad\"/>",
                    self.frame_n,
                    pt_to_odf(w),
                    pt_to_odf(h),
                    self.frame_n,
                    escape(&img.media)
                )
                .ok();
                if let Some(alt) = &img.alt {
                    write!(out, "<svg:desc>{}</svg:desc>", escape(alt)).ok();
                }
                out.push_str("</draw:frame>");
            }
            Inline::Field(f) => match f.kind {
                FieldKind::Page => {
                    write!(
                        out,
                        "<text:page-number text:select-page=\"current\">{}</text:page-number>",
                        escape(&f.result)
                    )
                    .ok();
                }
                FieldKind::NumPages => {
                    write!(
                        out,
                        "<text:page-count>{}</text:page-count>",
                        escape(&f.result)
                    )
                    .ok();
                }
                FieldKind::Other => out.push_str(&escape(&f.result)),
            },
            Inline::FootnoteRef(id) | Inline::EndnoteRef(id) => {
                if note_body {
                    return;
                }
                let endnote = matches!(o, Inline::EndnoteRef(_));
                let notes = if endnote {
                    &self.doc.endnotes
                } else {
                    &self.doc.footnotes
                };
                let Some(pos) = notes.iter().position(|n| n.id == *id) else {
                    return;
                };
                let note = notes[pos].clone();
                let class = if endnote { "endnote" } else { "footnote" };
                write!(out, "<text:note text:id=\"{class}{id}\" text:note-class=\"{class}\"><text:note-citation>{}</text:note-citation><text:note-body>", pos + 1).ok();
                let mut body = String::new();
                self.write_blocks(&note.blocks, &mut body, true);
                out.push_str(&body);
                out.push_str("</text:note-body></text:note>");
            }
            Inline::CommentRef(_) => {}
            Inline::Opaque(x) if x.starts_with("<m:") => {
                let Ok(e) = crate::xml::parse(format!("<x xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{x}</x>").as_bytes()) else { return };
                let mut math = String::new();
                super::mathml::from_omml(&e, &mut math);
                let display = if x.starts_with("<m:oMathPara") { " display=\"block\"" } else { "" };
                self.formulas.push(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<math xmlns=\"http://www.w3.org/1998/Math/MathML\"{display}><semantics><mrow>{math}</mrow></semantics></math>"));
                // (Roughly its size: apps measure the formula themselves.)
                let w = 7.0 * e.text().chars().count().max(1) as f32;
                let h = if ["m:f", "m:nary", "m:m", "m:eqArr"].iter().any(|n| e.find(n).is_some()) { 32.0 } else { 16.0 };
                let n = self.formulas.len();
                write!(out, "<draw:frame draw:name=\"Formula{n}\" text:anchor-type=\"as-char\" svg:width=\"{w}pt\" svg:height=\"{h}pt\"><draw:object xlink:href=\"./Object {n}\" xlink:type=\"simple\" xlink:show=\"embed\" xlink:actuate=\"onLoad\"/></draw:frame>").ok();
            }
            Inline::Opaque(x) if x.starts_with("<w:ptab") => out.push_str("<text:tab/>"),
            Inline::Opaque(_) => {}
            Inline::Eq(eq) => out.push_str(&escape(&eq.plain_text())),
            Inline::Ruby(r) => out.push_str(&escape(&r.base.plain_text())),
            Inline::Shape(sh) => {
                // Export text boxes as ODF draw:frame / draw:text-box.
                let text_blocks: Vec<&Block> = sh.parts.iter().flat_map(|p| p.text.iter()).collect();
                if !text_blocks.is_empty() {
                    self.frame_n += 1;
                    let w = units::emu_to_pt(sh.cx);
                    let h = units::emu_to_pt(sh.cy);
                    write!(
                        out,
                        "<draw:frame draw:name=\"TextBox{}\" text:anchor-type=\"as-char\" svg:width=\"{}\" svg:height=\"{}\" draw:z-index=\"{}\"><draw:text-box>",
                        self.frame_n,
                        pt_to_odf(w),
                        pt_to_odf(h),
                        self.frame_n
                    )
                    .ok();
                    let owned: Vec<Block> = text_blocks.into_iter().cloned().collect();
                    self.write_blocks(&owned, out, true);
                    out.push_str("</draw:text-box></draw:frame>");
                }
            }
        }
    }

    fn write_para(&mut self, p: &Paragraph, out: &mut String, note_body: bool) {
        let style = self.para_style(p);
        let outline = p.props.outline_level.or_else(|| {
            p.props
                .style
                .as_deref()
                .and_then(|s| self.doc.styles.get(s))
                .and_then(|s| s.para.outline_level)
        });
        let tag = if outline.is_some() {
            "text:h"
        } else {
            "text:p"
        };
        write!(out, "<{tag} text:style-name=\"{}\"", escape(&style)).ok();
        if let Some(l) = outline {
            write!(out, " text:outline-level=\"{}\"", l + 1).ok();
        }
        out.push('>');
        if let Some(id) = self.pending_insert_end.take() {
            write!(out, "<text:change-end text:change-id=\"{id}\"/>").ok();
        }
        self.write_inline(p, out, note_body);
        if !note_body
            && let Some(r) = p.mark.rev.as_deref()
        {
            match r.kind {
                RevKind::Insert => {
                    let id = self.change_region(r, None);
                    write!(out, "<text:change-start text:change-id=\"{id}\"/>").ok();
                    self.pending_insert_end = Some(id);
                }
                RevKind::Delete => {
                    let id = self.deleted_break_region(r);
                    write!(out, "<text:change text:change-id=\"{id}\"/>").ok();
                }
                RevKind::Format => {}
            }
        }
        write!(out, "</{tag}>").ok();
    }

    fn write_blocks(&mut self, blocks: &[Block], out: &mut String, note_body: bool) {
        let mut i = 0;
        while i < blocks.len() {
            match &blocks[i] {
                Block::Para(p) => {
                    let nr = self
                        .doc
                        .styles
                        .resolve_para(&p.props, &self.doc.numbering)
                        .numbering
                        .flatten();
                    match nr {
                        Some(nr) => {
                            // A run of paragraphs in the same list becomes one nested text:list.
                            let mut j = i;
                            let mut items: Vec<(&Paragraph, u8)> = Vec::new();
                            while let Some(Block::Para(q)) = blocks.get(j) {
                                match self
                                    .doc
                                    .styles
                                    .resolve_para(&q.props, &self.doc.numbering)
                                    .numbering
                                    .flatten()
                                {
                                    Some(n) if n.num_id == nr.num_id => {
                                        items.push((q, n.level.min(8)))
                                    }
                                    _ => break,
                                }
                                j += 1;
                            }
                            self.write_list(nr.num_id, &items, out, note_body);
                            i = j;
                            continue;
                        }
                        None => self.write_para(p, out, note_body),
                    }
                }
                Block::Table(t) => self.write_table(t, out),
            }
            i += 1;
        }
    }

    fn write_list(
        &mut self,
        num: i32,
        items: &[(&Paragraph, u8)],
        out: &mut String,
        note_body: bool,
    ) {
        // The first run of a list gets an id; later runs (after other content) continue it.
        if self.lists_started.insert(num) {
            write!(
                out,
                "<text:list xml:id=\"list{num}\" text:style-name=\"L{num}\">"
            )
            .ok();
        } else {
            write!(
                out,
                "<text:list text:style-name=\"L{num}\" text:continue-list=\"list{num}\">"
            )
            .ok();
        }
        let mut open: Vec<bool> = vec![false];
        for (p, level) in items {
            let l = *level as usize;
            while open.len() > l + 1 {
                if open.pop().unwrap() {
                    out.push_str("</text:list-item>");
                }
                out.push_str("</text:list>");
            }
            while open.len() < l + 1 {
                if !*open.last().unwrap() {
                    out.push_str("<text:list-item>");
                    *open.last_mut().unwrap() = true;
                }
                out.push_str("<text:list>");
                open.push(false);
            }
            if *open.last().unwrap() {
                out.push_str("</text:list-item>");
            }
            out.push_str("<text:list-item>");
            *open.last_mut().unwrap() = true;
            self.write_para(p, out, note_body);
        }
        while let Some(item_open) = open.pop() {
            if item_open {
                out.push_str("</text:list-item>");
            }
            out.push_str("</text:list>");
        }
    }

    fn cell_style(&mut self, c: &CellProps, t: &Table) -> String {
        let tb = t
            .props
            .borders
            .or_else(|| {
                t.props
                    .style
                    .as_deref()
                    .and_then(|s| self.doc.styles.get(s))
                    .and_then(|s| s.table.as_ref())
                    .and_then(|tp| tp.borders)
            })
            .unwrap_or_default();
        let mut s = String::new();
        let pick = |own: Option<Border>, fallback: Option<Border>| border(&own.or(fallback));
        for (name, v) in [
            ("top", pick(c.borders.top, tb.top.or(tb.between))),
            ("bottom", pick(c.borders.bottom, tb.bottom.or(tb.between))),
            ("left", pick(c.borders.left, tb.left.or(tb.inside_v))),
            ("right", pick(c.borders.right, tb.right.or(tb.inside_v))),
        ] {
            if let Some(v) = v {
                write!(s, " fo:border-{name}=\"{v}\"").ok();
            }
        }
        if let Some(sh) = c.shading.flatten() {
            write!(s, " fo:background-color=\"{}\"", color(sh)).ok();
        }
        let m = t.props.cell_margins;
        write!(s, " fo:padding-left=\"{}\" fo:padding-right=\"{}\" fo:padding-top=\"{}\" fo:padding-bottom=\"{}\"",
            len(c.margins.left.or(m.left).unwrap_or(108)), len(c.margins.right.or(m.right).unwrap_or(108)), len(c.margins.top.or(m.top).unwrap_or(0)), len(c.margins.bottom.or(m.bottom).unwrap_or(0))).ok();
        match c.v_align {
            VAlign::Center => s.push_str(" style:vertical-align=\"middle\""),
            VAlign::Bottom => s.push_str(" style:vertical-align=\"bottom\""),
            VAlign::Top => {}
        }
        let n = self.cell_styles.len() + 1;
        self.cell_styles
            .entry(s)
            .or_insert_with(|| format!("Cell{n}"))
            .clone()
    }

    fn write_table(&mut self, t: &Table, out: &mut String) {
        self.table_n += 1;
        let tn = format!("Table{}", self.table_n);
        let total: i32 = t.grid.iter().sum();
        let align = match t.props.align {
            Some(Align::Center) => "center",
            Some(Align::Right) => "right",
            _ => "margins",
        };
        let align = if align == "margins" && total > 0 {
            "left"
        } else {
            align
        };
        write!(self.other_auto, "<style:style style:name=\"{tn}\" style:family=\"table\"><style:table-properties style:width=\"{}\" table:align=\"{align}\"/></style:style>", len(total.max(1440))).ok();
        write!(
            out,
            "<table:table table:name=\"{tn}\" table:style-name=\"{tn}\">"
        )
        .ok();
        for (i, g) in t.grid.iter().enumerate() {
            let cn = format!("{tn}.C{i}");
            write!(self.other_auto, "<style:style style:name=\"{cn}\" style:family=\"table-column\"><style:table-column-properties style:column-width=\"{}\"/></style:style>", len(*g)).ok();
            write!(out, "<table:table-column table:style-name=\"{cn}\"/>").ok();
        }
        let header_rows = t.rows.iter().take_while(|r| r.props.header).count();
        for (ri, row) in t.rows.iter().enumerate() {
            if ri == 0 && header_rows > 0 {
                out.push_str("<table:table-header-rows>");
            }
            let rs = match row.props.height {
                Some((h, rule)) => {
                    let rn = format!("{tn}.R{ri}");
                    let attr = if rule == HeightRule::Exact {
                        "style:row-height"
                    } else {
                        "style:min-row-height"
                    };
                    write!(self.other_auto, "<style:style style:name=\"{rn}\" style:family=\"table-row\"><style:table-row-properties {attr}=\"{}\"/></style:style>", len(h)).ok();
                    format!(" table:style-name=\"{rn}\"")
                }
                None => String::new(),
            };
            write!(out, "<table:table-row{rs}>").ok();
            let cols = t.cell_cols(ri);
            for (ci, cell) in row.cells.iter().enumerate() {
                let span = cell.span();
                if cell.props.v_merge == VMerge::Continue {
                    for _ in 0..span {
                        out.push_str("<table:covered-table-cell/>");
                    }
                    continue;
                }
                let cs = self.cell_style(&cell.props, t);
                write!(
                    out,
                    "<table:table-cell table:style-name=\"{cs}\" office:value-type=\"string\""
                )
                .ok();
                if span > 1 {
                    write!(out, " table:number-columns-spanned=\"{span}\"").ok();
                }
                if cell.props.v_merge == VMerge::Restart {
                    let col = cols[ci];
                    let mut n = 1;
                    for r in &t.rows[ri + 1..] {
                        let rc = t.cell_cols(ri + n);
                        let cont = r
                            .cells
                            .iter()
                            .zip(rc)
                            .any(|(c, at)| at == col && c.props.v_merge == VMerge::Continue);
                        if !cont {
                            break;
                        }
                        n += 1;
                    }
                    if n > 1 {
                        write!(out, " table:number-rows-spanned=\"{n}\"").ok();
                    }
                }
                out.push('>');
                let blocks = cell.blocks.clone();
                self.write_blocks(&blocks, out, false);
                out.push_str("</table:table-cell>");
                for _ in 1..span {
                    out.push_str("<table:covered-table-cell/>");
                }
            }
            out.push_str("</table:table-row>");
            if ri + 1 == header_rows {
                out.push_str("</table:table-header-rows>");
            }
        }
        out.push_str("</table:table>");
    }
}

fn named_style(s: &Style, doc: &Document, fonts: &mut BTreeSet<String>) -> String {
    let family = match s.kind {
        StyleKind::Paragraph => "paragraph",
        StyleKind::Character => "text",
        _ => return String::new(),
    };
    let id = to_odf_style_id(&s.id);
    let mut out = format!(
        "<style:style style:name=\"{}\" style:display-name=\"{}\" style:family=\"{family}\"",
        escape(&id),
        escape(&doc.styles.display_name(&s.id))
    );
    if let Some(b) = &s.based_on {
        write!(
            out,
            " style:parent-style-name=\"{}\"",
            escape(&to_odf_style_id(b))
        )
        .ok();
    }
    if let Some(n) = &s.next {
        write!(
            out,
            " style:next-style-name=\"{}\"",
            escape(&to_odf_style_id(n))
        )
        .ok();
    }
    if let Some(l) = s.para.outline_level {
        write!(out, " style:default-outline-level=\"{}\"", l + 1).ok();
    }
    if let Some(Some(nr)) = s.para.numbering {
        write!(out, " style:list-style-name=\"L{}\"", nr.num_id).ok();
    }
    out.push('>');
    if s.kind == StyleKind::Paragraph {
        let mut pp = s.para.clone();
        pp.numbering = None;
        let attrs = para_attrs(&pp, false);
        let tabs = tab_stops(&pp);
        if !attrs.is_empty() || !tabs.is_empty() {
            write!(
                out,
                "<style:paragraph-properties{attrs}>{tabs}</style:paragraph-properties>"
            )
            .ok();
        }
    }
    let t = text_attrs(&s.chars, &doc.theme, fonts);
    if !t.is_empty() {
        write!(out, "<style:text-properties{t}/>").ok();
    }
    out.push_str("</style:style>");
    out
}

fn list_style(num_id: i32, numbering: &Numbering, theme: &Theme, fonts: &mut BTreeSet<String>) -> String {
    let mut out = format!("<text:list-style style:name=\"L{num_id}\">");
    for ilvl in 0..9u8 {
        let Some(l) = numbering.level(num_id, ilvl) else {
            continue;
        };
        let left = l.para.indent_left.unwrap_or(720 * (ilvl as i32 + 1));
        let first = l.para.indent_first.unwrap_or(-360);
        let props = format!(
            "<style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"{}\" text:list-tab-stop-position=\"{}\" fo:text-indent=\"{}\" fo:margin-left=\"{}\"/></style:list-level-properties>",
            match l.suffix {
                Suffix::Tab => "listtab",
                Suffix::Space => "space",
                Suffix::Nothing => "nothing",
            },
            len(left),
            len(first),
            len(left)
        );
        // The label's own character formatting (its font, size, colour).
        let ta = text_attrs(&l.chars, theme, fonts);
        let props = if ta.is_empty() { props } else { format!("{props}<style:text-properties{ta}/>") };
        let lvl = ilvl + 1;
        if l.format == NumFormat::Bullet {
            let c = l.text.chars().next().unwrap_or('•');
            write!(out, "<text:list-level-style-bullet text:level=\"{lvl}\" text:bullet-char=\"{}\">{props}</text:list-level-style-bullet>", escape(&c.to_string())).ok();
        } else {
            let fmt = match l.format {
                NumFormat::LowerLetter => "a",
                NumFormat::UpperLetter => "A",
                NumFormat::LowerRoman => "i",
                NumFormat::UpperRoman => "I",
                NumFormat::None => "",
                _ => "1",
            };
            // "%1.%2)" → prefix, display levels, suffix.
            let t = &*l.text;
            let first_pct = t.find('%').unwrap_or(t.len());
            let prefix = &t[..first_pct];
            let last_pct = t.rfind('%').map_or(t.len(), |i| (i + 2).min(t.len()));
            let suffix = &t[last_pct..];
            let display = t.matches('%').count().max(1);
            write!(
                out,
                "<text:list-level-style-number text:level=\"{lvl}\" style:num-prefix=\"{}\" style:num-suffix=\"{}\" style:num-format=\"{fmt}\" text:display-levels=\"{display}\" text:start-value=\"{}\">{props}</text:list-level-style-number>",
                escape(prefix),
                escape(suffix),
                l.start
            )
            .ok();
        }
    }
    out.push_str("</text:list-style>");
    out
}

/// The page layout `pm{n}` of `sect`, with room for a header and a footer if it has them.
fn page_layout(sect: &Section, n: usize, [has_h, has_f]: [bool; 2], columns: bool) -> String {
    // Page layout: ODF margins run to the header; Word's to the body.
    let top = if has_h {
        sect.header_dist
    } else {
        sect.margin_top
    };
    let bottom = if has_f {
        sect.footer_dist
    } else {
        sect.margin_bottom
    };
    let mut pb_attrs = String::new();
    if let Some(pb) = &sect.page_borders {
        for (name, b) in [
            ("top", &pb.borders.top),
            ("bottom", &pb.borders.bottom),
            ("left", &pb.borders.left),
            ("right", &pb.borders.right),
        ] {
            if let Some(v) = border(b) {
                write!(pb_attrs, " fo:border-{name}=\"{v}\"").ok();
            }
        }
    }
    let mut layout = format!(
        "<style:page-layout style:name=\"pm{n}\"><style:page-layout-properties fo:page-width=\"{}\" fo:page-height=\"{}\" style:print-orientation=\"{}\" fo:margin-top=\"{}\" fo:margin-bottom=\"{}\" fo:margin-left=\"{}\" fo:margin-right=\"{}\"{pb_attrs}>",
        len(sect.page_w),
        len(sect.page_h),
        if sect.landscape { "landscape" } else { "portrait" },
        len(top),
        len(bottom),
        len(sect.margin_left + sect.gutter),
        len(sect.margin_right)
    );
    if columns && sect.columns > 1 {
        let sep = if sect.column_sep {
            "<style:column-sep style:width=\"0.01in\" style:color=\"#000000\"/>"
        } else {
            ""
        };
        let mut widths = String::new();
        for (_, w) in sect.column_boxes().iter().filter(|_| !sect.column_widths.is_empty()) {
            write!(widths, "<style:column style:rel-width=\"{w}*\"/>").ok();
        }
        write!(
            layout,
            "<style:columns fo:column-count=\"{}\" fo:column-gap=\"{}\">{sep}{widths}</style:columns>",
            sect.columns,
            len(sect.column_space)
        )
        .ok();
    }
    layout.push_str("</style:page-layout-properties>");
    if has_h {
        let h = (sect.margin_top - sect.header_dist).max(1);
        write!(layout, "<style:header-style><style:header-footer-properties fo:min-height=\"{}\" fo:margin-bottom=\"0in\" style:dynamic-spacing=\"true\"/></style:header-style>", len(h)).ok();
    }
    if has_f {
        let h = (sect.margin_bottom - sect.footer_dist).max(1);
        write!(layout, "<style:footer-style><style:header-footer-properties fo:min-height=\"{}\" fo:margin-top=\"0in\" style:dynamic-spacing=\"true\"/></style:footer-style>", len(h)).ok();
    }
    layout.push_str("</style:page-layout>");
    layout
}

pub fn write(doc: &Document) -> Result<Vec<u8>, Error> {
    let mut ctx = Ctx {
        doc,
        fonts: BTreeSet::new(),
        para_styles: BTreeMap::new(),
        text_styles: BTreeMap::new(),
        cell_styles: BTreeMap::new(),
        other_auto: String::new(),
        pictures: BTreeSet::new(),
        formulas: Vec::new(),
        table_n: 0,
        frame_n: 0,
        lists_started: BTreeSet::new(),
        section_n: 0,
        starts: None,
        tracked: String::new(),
        change_n: 0,
        pending_insert_end: None,
    };
    let mut body = String::with_capacity(64 * 1024);
    let mut masters = String::new();
    let mut layouts = String::new();
    // Each section that starts a page has a master page; the continuous ones after it stay on that,
    // the multi-column ones among them as text:sections with columns.
    let sections = doc.sections();
    let continues = |s: &Section| matches!(s.start, SectionStart::Continuous | SectionStart::NextColumn);
    // Missing headers and footers are the section's before.
    let (mut headers, mut footers) = (HfRefs::default(), HfRefs::default());
    let mut on_pages = 0;
    for (i, (range, sect)) in sections.iter().enumerate() {
        let blocks = &doc.body[range.clone()];
        let inherit = |cur: &mut HfRefs, new: &HfRefs| {
            *cur = HfRefs { default: new.default.or(cur.default), first: new.first.or(cur.first), even: new.even.or(cur.even) };
        };
        inherit(&mut headers, &sect.headers);
        inherit(&mut footers, &sect.footers);
        // (Word has only paragraphs start one.)
        let starts = i == 0 || !continues(sect) && matches!(blocks.first(), Some(Block::Para(_)));
        let alone = starts && sections.get(i + 1).is_none_or(|(_, s)| !continues(s));
        if starts {
            on_pages += 1;
            let name = if on_pages == 1 { "Standard".to_owned() } else { format!("Section{on_pages}") };
            if on_pages > 1 || sect.page_num_start.is_some() {
                ctx.starts = Some((name.clone(), sect.page_num_start));
            }
            write!(masters, "<style:master-page style:name=\"{name}\" style:page-layout-name=\"pm{on_pages}\">").ok();
            let mut has = [false; 2];
            for (k, (tag, refs)) in [("header", &headers), ("footer", &footers)].into_iter().enumerate() {
                let kinds = [("", refs.default, true), ("-first", refs.first, sect.title_page), ("-left", refs.even, doc.settings.even_and_odd_headers)];
                for (kind, idx, on) in kinds {
                    let hf = idx.filter(|_| on).and_then(|n| doc.header_footers.get(n as usize));
                    if hf.is_none() && on && has[k] {
                        // Blank there.
                        write!(masters, "<style:{tag}{kind}><text:p/></style:{tag}{kind}>").ok();
                    }
                    if let Some(hf) = hf {
                        let starts = ctx.starts.take();
                        write!(masters, "<style:{tag}{kind}>").ok();
                        ctx.write_blocks(&hf.blocks, &mut masters, false);
                        write!(masters, "</style:{tag}{kind}>").ok();
                        ctx.starts = starts;
                        has[k] = true;
                    }
                }
            }
            masters.push_str("</style:master-page>");
            layouts.push_str(&page_layout(sect, on_pages, has, alone));
        }
        if sect.columns > 1 && !alone {
            ctx.section_n += 1;
            let n = ctx.section_n;
            let mut cols = format!(
                "<style:columns fo:column-count=\"{}\" fo:column-gap=\"{}\">",
                sect.columns,
                len(sect.column_space)
            );
            for (_, w) in sect.column_boxes() {
                write!(cols, "<style:column style:rel-width=\"{}*\"/>", w).ok();
            }
            cols.push_str("</style:columns>");
            write!(ctx.other_auto, "<style:style style:name=\"Sect{n}\" style:family=\"section\"><style:section-properties text:dont-balance-text-columns=\"false\">{cols}</style:section-properties></style:style>").ok();
            write!(
                body,
                "<text:section text:style-name=\"Sect{n}\" text:name=\"Section{n}\">"
            )
            .ok();
            ctx.write_blocks(blocks, &mut body, false);
            body.push_str("</text:section>");
        } else {
            ctx.write_blocks(blocks, &mut body, false);
        }
        ctx.starts = None;
    }
    // Header/footer automatic styles must live in styles.xml; ours share names with content's,
    // so write the same automatic styles into both files.
    let mut auto = String::new();
    for ((parent, attrs), name) in &ctx.para_styles {
        let mut parts = attrs.splitn(3, '|');
        let (pa, tabs, ta) = (
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
        );
        let (parent, master) = parent.split_once('\n').unwrap_or((parent, ""));
        let master = if master.is_empty() { String::new() } else { format!(" style:master-page-name=\"{master}\"") };
        write!(auto, "<style:style style:name=\"{name}\" style:family=\"paragraph\" style:parent-style-name=\"{}\"{master}>", escape(parent)).ok();
        if !pa.is_empty() || !tabs.is_empty() {
            write!(
                auto,
                "<style:paragraph-properties{pa}>{tabs}</style:paragraph-properties>"
            )
            .ok();
        }
        if !ta.is_empty() {
            write!(auto, "<style:text-properties{ta}/>").ok();
        }
        auto.push_str("</style:style>");
    }
    for (key, name) in &ctx.text_styles {
        let (parent, attrs) = key.split_once('|').unwrap_or(("", key));
        write!(
            auto,
            "<style:style style:name=\"{name}\" style:family=\"text\""
        )
        .ok();
        if !parent.is_empty() {
            write!(auto, " style:parent-style-name=\"{}\"", escape(parent)).ok();
        }
        write!(auto, "><style:text-properties{attrs}/></style:style>").ok();
    }
    for (attrs, name) in &ctx.cell_styles {
        write!(auto, "<style:style style:name=\"{name}\" style:family=\"table-cell\"><style:table-cell-properties{attrs}/></style:style>").ok();
    }
    auto.push_str(&ctx.other_auto);

    // Named styles and list styles.
    let mut styles_body = String::new();
    {
        let st = &doc.styles;
        let mut dp = st.default_para.clone();
        dp.numbering = None;
        // (ODF's default is off.)
        dp.widow_control = dp.widow_control.or(Some(true));
        let mut pa = para_attrs(&dp, false);
        if doc.settings.default_tab > 0 && doc.settings.default_tab != 720 {
            write!(pa, " style:tab-stop-distance=\"{}\"", len(doc.settings.default_tab)).ok();
        }
        let ta = text_attrs(&st.default_chars, &doc.theme, &mut ctx.fonts);
        write!(styles_body, "<style:default-style style:family=\"paragraph\"><style:paragraph-properties{pa}/><style:text-properties{ta}/></style:default-style>").ok();
        let mut has_standard = false;
        for s in &st.styles {
            if s.kind == StyleKind::Paragraph && to_odf_style_id(&s.id) == "Standard" {
                has_standard = true;
            }
            styles_body.push_str(&named_style(s, doc, &mut ctx.fonts));
        }
        if !has_standard {
            styles_body
                .push_str("<style:style style:name=\"Standard\" style:family=\"paragraph\"/>");
        }
        if st.get("Hyperlink").is_none() {
            styles_body.push_str("<style:style style:name=\"Internet_20_link\" style:display-name=\"Internet link\" style:family=\"text\"><style:text-properties fo:color=\"#1155cc\" style:text-underline-style=\"solid\" style:text-underline-width=\"auto\" style:text-underline-color=\"font-color\"/></style:style>");
        }
        for n in &doc.numbering.nums {
            styles_body.push_str(&list_style(n.id, &doc.numbering, &doc.theme, &mut ctx.fonts));
        }
    }
    let mut font_decls = String::from("<office:font-face-decls>");
    for f in &ctx.fonts {
        // (A symbol-set font keeps its character set: Word draws OpenSymbol by it.)
        let symbol = doc.font_alts.iter().any(|(n, a)| **n == **f && &**a == "Segoe UI Symbol");
        write!(
            font_decls,
            "<style:font-face style:name=\"{0}\" svg:font-family=\"'{0}'\"{1}/>",
            escape(f),
            if symbol { " style:font-charset=\"x-symbol\"" } else { "" }
        )
        .ok();
    }
    font_decls.push_str("</office:font-face-decls>");

    let styles_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-styles{NS}>{font_decls}<office:styles>{styles_body}</office:styles><office:automatic-styles>{layouts}{auto}</office:automatic-styles><office:master-styles>{masters}</office:master-styles></office:document-styles>"
    );
    let tracked = if ctx.tracked.is_empty() { String::new() } else { format!("<text:tracked-changes text:track-changes=\"false\">{}</text:tracked-changes>", ctx.tracked) };
    let content_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content{NS}>{font_decls}<office:automatic-styles>{auto}</office:automatic-styles><office:body><office:text>{tracked}{body}</office:text></office:body></office:document-content>"
    );
    let title = doc.title.as_deref().map(escape).unwrap_or_default();
    let meta_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-meta{NS}><office:meta><meta:generator>Quire</meta:generator><dc:title>{title}</dc:title></office:meta></office:document-meta>"
    );
    let mut manifest = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.3\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/><manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/><manifest:file-entry manifest:full-path=\"meta.xml\" manifest:media-type=\"text/xml\"/>");
    for p in &ctx.pictures {
        let mime = doc
            .media(p)
            .map_or("image/png".to_owned(), |m| m.mime.to_string());
        write!(
            manifest,
            "<manifest:file-entry manifest:full-path=\"Pictures/{}\" manifest:media-type=\"{}\"/>",
            escape(p),
            escape(&mime)
        )
        .ok();
    }
    for n in 1..=ctx.formulas.len() {
        write!(manifest, "<manifest:file-entry manifest:full-path=\"Object {n}/\" manifest:media-type=\"application/vnd.oasis.opendocument.formula\"/><manifest:file-entry manifest:full-path=\"Object {n}/content.xml\" manifest:media-type=\"text/xml\"/>").ok();
    }
    manifest.push_str("</manifest:manifest>");

    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let err = |e: zip::result::ZipError| Error::Format(e.to_string());
        zw.start_file("mimetype", stored).map_err(err)?;
        zw.write_all(b"application/vnd.oasis.opendocument.text")?;
        for (name, data) in [
            ("content.xml", content_xml.as_bytes()),
            ("styles.xml", styles_xml.as_bytes()),
            ("meta.xml", meta_xml.as_bytes()),
        ] {
            zw.start_file(name, deflated).map_err(err)?;
            zw.write_all(data)?;
        }
        for p in &ctx.pictures {
            if let Some(m) = doc.media(p) {
                zw.start_file(format!("Pictures/{p}"), stored)
                    .map_err(err)?;
                zw.write_all(&m.data)?;
            }
        }
        for (n, f) in ctx.formulas.iter().enumerate() {
            zw.start_file(format!("Object {}/content.xml", n + 1), deflated).map_err(err)?;
            zw.write_all(f.as_bytes())?;
        }
        zw.start_file("META-INF/manifest.xml", deflated)
            .map_err(err)?;
        zw.write_all(manifest.as_bytes())?;
        zw.finish().map_err(err)?;
    }
    Ok(buf.into_inner())
}
