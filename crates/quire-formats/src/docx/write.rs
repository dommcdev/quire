//! Model → DOCX. Elements are written in schema order (Word rejects out-of-order children), and
//! preserved unknown children are merged back into their schema positions.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::{Cursor, Write};
use std::sync::Arc;

use quire_model::numbering::*;
use quire_model::style::*;
use quire_model::*;

use super::*;
use crate::Error;
use crate::xml::{self, El, Node, escape};

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

const PPR_ORDER: &[&str] = &[
    "w:pStyle", "w:keepNext", "w:keepLines", "w:pageBreakBefore", "w:framePr", "w:widowControl", "w:numPr",
    "w:suppressLineNumbers", "w:pBdr", "w:shd", "w:tabs", "w:suppressAutoHyphens", "w:kinsoku", "w:wordWrap",
    "w:overflowPunct", "w:topLinePunct", "w:autoSpaceDE", "w:autoSpaceDN", "w:bidi", "w:adjustRightInd", "w:snapToGrid",
    "w:spacing", "w:ind", "w:contextualSpacing", "w:mirrorIndents", "w:suppressOverlap", "w:jc", "w:textDirection",
    "w:textAlignment", "w:textboxTightWrap", "w:outlineLvl", "w:divId", "w:cnfStyle", "w:rPr", "w:sectPr", "w:pPrChange",
];
const RPR_ORDER: &[&str] = &[
    "w:ins", "w:del", "w:moveFrom", "w:moveTo", "w:rStyle", "w:rFonts", "w:b", "w:bCs", "w:i", "w:iCs", "w:caps",
    "w:smallCaps", "w:strike", "w:dstrike", "w:outline", "w:shadow", "w:emboss", "w:imprint", "w:noProof", "w:snapToGrid",
    "w:vanish", "w:webHidden", "w:color", "w:spacing", "w:w", "w:kern", "w:position", "w:sz", "w:szCs", "w:highlight",
    "w:u", "w:effect", "w:bdr", "w:shd", "w:fitText", "w:vertAlign", "w:rtl", "w:cs", "w:em", "w:lang",
    "w:eastAsianLayout", "w:specVanish", "w:oMath", "w14:*", "w:rPrChange",
];
const SECT_ORDER: &[&str] = &[
    "w:headerReference", "w:footerReference", "w:footnotePr", "w:endnotePr", "w:type", "w:pgSz", "w:pgMar", "w:paperSrc",
    "w:pgBorders", "w:lnNumType", "w:pgNumType", "w:cols", "w:formProt", "w:vAlign", "w:noEndnote", "w:titlePg",
    "w:textDirection", "w:bidi", "w:rtlGutter", "w:docGrid", "w:printerSettings", "w:footnoteColumns", "w:sectPrChange",
];
const TBLPR_ORDER: &[&str] = &[
    "w:tblStyle", "w:tblpPr", "w:tblOverlap", "w:bidiVisual", "w:tblStyleRowBandSize", "w:tblStyleColBandSize", "w:tblW",
    "w:jc", "w:tblCellSpacing", "w:tblInd", "w:tblBorders", "w:shd", "w:tblLayout", "w:tblCellMar", "w:tblLook",
    "w:tblCaption", "w:tblDescription", "w:tblPrChange",
];
const TCPR_ORDER: &[&str] = &[
    "w:cnfStyle", "w:tcW", "w:gridSpan", "w:hMerge", "w:vMerge", "w:tcBorders", "w:shd", "w:noWrap", "w:tcMar",
    "w:textDirection", "w:tcFitText", "w:vAlign", "w:hideMark", "w:headers", "w:cellIns", "w:cellDel", "w:cellMerge", "w:tcPrChange",
];
const TRPR_ORDER: &[&str] = &[
    "w:cnfStyle", "w:divId", "w:gridBefore", "w:gridAfter", "w:wBefore", "w:wAfter", "w:cantSplit", "w:trHeight",
    "w:tblHeader", "w:tblCellSpacing", "w:jc", "w:hidden", "w:ins", "w:del", "w:trPrChange",
];

/// Writes `parts` (known children as XML strings, keyed by element name) plus the preserved
/// `extra` children, sorted into schema `order`.
fn ordered(tag: &str, known: Vec<(&'static str, String)>, extra: Option<&str>, order: &[&str], out: &mut String) {
    let mut items: Vec<(usize, String)> = known.into_iter().map(|(n, x)| (rank(order, n), x)).collect();
    if let Some(extra) = extra {
        let wrapped = format!("<x xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\"{}>{extra}</x>", xml::all_ooxml_decls().replace(&format!(" xmlns:w=\"{W_NS}\""), "").replace(&format!(" xmlns:r=\"{R_NS}\""), ""));
        if let Ok(root) = xml::parse(wrapped.as_bytes()) {
            let names: HashSet<&str> = items.iter().map(|_| "").collect();
            let _ = names;
            for e in root.elements() {
                items.push((rank(order, &e.name), e.to_xml()));
            }
        }
    }
    if items.is_empty() {
        return;
    }
    items.sort_by_key(|(r, _)| *r);
    write!(out, "<{tag}>").ok();
    for (_, x) in items {
        out.push_str(&x);
    }
    write!(out, "</{tag}>").ok();
}

fn rank(order: &[&str], name: &str) -> usize {
    if let Some(pos) = order.iter().position(|n| *n == name) {
        return pos;
    }
    if name.starts_with("w14:")
        && let Some(pos) = order.iter().position(|n| *n == "w14:*")
    {
        return pos;
    }
    order.len()
}

fn onoff(name: &'static str, v: Option<bool>, out: &mut Vec<(&'static str, String)>) {
    match v {
        Some(true) => out.push((name, format!("<{name}/>"))),
        Some(false) => out.push((name, format!("<{name} w:val=\"0\"/>"))),
        None => {}
    }
}

/// 0 for a regular font file, plus 1 if it's bold and 2 if it's italic (`head`'s macStyle).
fn font_style(data: &[u8]) -> usize {
    let head = data.get(12..).unwrap_or(&[]).chunks_exact(16).find(|e| e.starts_with(b"head"));
    let at = head.map_or(usize::MAX, |e| u32::from_be_bytes([e[8], e[9], e[10], e[11]]) as usize);
    data.get(at.saturating_add(45)).map_or(0, |b| (b & 3) as usize)
}

fn font_attr(f: &Option<FontRef>, name: &str, theme: &str, s: &mut String) {
    match f {
        Some(FontRef::Name(n)) => {
            write!(s, " w:{name}=\"{}\"", escape(n)).ok();
        }
        Some(FontRef::Theme(t)) => {
            write!(s, " w:{theme}=\"{}\"", t.as_str()).ok();
        }
        None => {}
    }
}

/// ` w:NAME="…"` for a colour, with the theme's it refers to.
fn color_attrs(name: &str, c: Color) -> String {
    let hex = |c: Option<Rgb>| c.map_or("auto".into(), |c| c.hex());
    let Color::Theme(_, t) = c else { return format!(" w:{name}=\"{}\"", hex(c.rgb())) };
    let mut s = format!(" w:{name}=\"{}\" w:themeColor=\"{}\"", hex(t.written), THEME_COLORS[t.slot as usize]);
    for (name, v) in [("Tint", t.tint), ("Shade", t.shade)] {
        if let Some(v) = v {
            write!(s, " w:theme{name}=\"{v:02X}\"").ok();
        }
    }
    s
}

pub(crate) fn rpr_xml(c: &CharProps) -> String {
    let mut k: Vec<(&'static str, String)> = Vec::new();
    if let Some(s) = &c.style {
        k.push(("w:rStyle", format!("<w:rStyle w:val=\"{}\"/>", escape(s))));
    }
    if !c.fonts.is_empty() || c.font_hint.is_some() {
        let mut s = String::from("<w:rFonts");
        if let Some(hint) = c.font_hint {
            let hint = match hint {
                FontHint::Default => "default",
                FontHint::EastAsia => "eastAsia",
                FontHint::Complex => "cs",
            };
            write!(s, " w:hint=\"{hint}\"").ok();
        }
        font_attr(&c.fonts.ascii, "ascii", "asciiTheme", &mut s);
        font_attr(&c.fonts.h_ansi, "hAnsi", "hAnsiTheme", &mut s);
        font_attr(&c.fonts.east_asia, "eastAsia", "eastAsiaTheme", &mut s);
        font_attr(&c.fonts.cs, "cs", "cstheme", &mut s);
        s.push_str("/>");
        k.push(("w:rFonts", s));
    }
    onoff("w:b", c.bold, &mut k);
    onoff("w:bCs", c.cs_bold, &mut k);
    onoff("w:i", c.italic, &mut k);
    onoff("w:iCs", c.cs_italic, &mut k);
    onoff("w:caps", c.caps, &mut k);
    onoff("w:smallCaps", c.small_caps, &mut k);
    onoff("w:strike", c.strike, &mut k);
    onoff("w:dstrike", c.dstrike, &mut k);
    onoff("w:outline", c.outline, &mut k);
    onoff("w:shadow", c.shadow, &mut k);
    onoff("w:emboss", c.emboss, &mut k);
    onoff("w:imprint", c.imprint, &mut k);
    onoff("w:vanish", c.hidden, &mut k);
    if let Some(col) = c.color {
        k.push(("w:color", format!("<w:color{}/>", color_attrs("val", col))));
    }
    if let Some(sp) = c.spacing {
        k.push(("w:spacing", format!("<w:spacing w:val=\"{sp}\"/>")));
    }
    if let Some(sc) = c.scale {
        k.push(("w:w", format!("<w:w w:val=\"{sc}\"/>")));
    }
    if let Some(kn) = c.kern {
        k.push(("w:kern", format!("<w:kern w:val=\"{kn}\"/>")));
    }
    if let Some(ligatures) = c.ligatures
        && !c.extra.as_deref().is_some_and(|extra| extra.contains("<w14:ligatures"))
    {
        let val = if ligatures { "standard" } else { "none" };
        k.push(("w14:ligatures", format!("<w14:ligatures w14:val=\"{val}\"/>")));
    }
    if let Some(p) = c.position {
        k.push(("w:position", format!("<w:position w:val=\"{p}\"/>")));
    }
    if let Some(sz) = c.size {
        k.push(("w:sz", format!("<w:sz w:val=\"{sz}\"/>")));
    }
    if let Some(sz) = c.cs_size.or(c.size.filter(|_| ONE_SIZE.with(|o| o.get()))) {
        k.push(("w:szCs", format!("<w:szCs w:val=\"{sz}\"/>")));
    }
    let mut shd = c.shading;
    if let Some(h) = c.highlight {
        match h.name() {
            Some(n) => k.push(("w:highlight", format!("<w:highlight w:val=\"{n}\"/>"))),
            // Off-palette highlight colours become run shading, as Word itself writes them.
            None => {
                if let Highlight::Rgb(r) = h {
                    shd = Some(r);
                }
            }
        }
    }
    if let Some(u) = c.underline {
        if let Some(col) = c.underline_color
            && col != Color::Auto
        {
            k.push(("w:u", format!("<w:u w:val=\"{}\"{}/>", u.as_ooxml(), color_attrs("color", col))));
        } else {
            k.push(("w:u", format!("<w:u w:val=\"{}\"/>", u.as_ooxml())));
        }
    } else if let Some(col) = c.underline_color {
        k.push(("w:u", format!("<w:u{}/>", color_attrs("color", col))));
    }
    if let Some(b) = &c.border {
        k.push(("w:bdr", border_xml("w:bdr", b, c.border_shadow == Some(true)).replace("/>", match c.border_frame {
            Some(true) => " w:frame=\"1\"/>",
            Some(false) => " w:frame=\"0\"/>",
            None => "/>",
        })));
    }
    k.extend(shd_xml(shd.map(Some), c.extra.as_deref()));
    if let Some(v) = c.vert_align {
        let v = match v {
            VertAlign::Baseline => "baseline",
            VertAlign::Super => "superscript",
            VertAlign::Sub => "subscript",
        };
        k.push(("w:vertAlign", format!("<w:vertAlign w:val=\"{v}\"/>")));
    }
    if let Some(e) = c.emphasis {
        k.push(("w:em", format!("<w:em w:val=\"{}\"/>", e.ooxml())));
    }
    if c.lang.is_some() || c.cs_lang.is_some() || c.east_asian_lang.is_some() {
        let attr = |name: &str, l: &Option<Arc<str>>| l.as_ref().map_or(String::new(), |l| format!(" w:{name}=\"{}\"", escape(l)));
        k.push(("w:lang", format!("<w:lang{}{}{}/>", attr("val", &c.lang), attr("eastAsia", &c.east_asian_lang), attr("bidi", &c.cs_lang))));
    }
    onoff("w:rtl", c.rtl, &mut k);
    onoff("w:cs", c.complex, &mut k);
    if let Some(r) = &c.mark_move {
        let tag = if r.kind == RevKind::Delete { "w:moveFrom" } else { "w:moveTo" };
        k.push((tag, format!("<{tag}{}/>", rev_attrs(r))));
    }
    if let Some(fc) = &c.format_change {
        let mut prev = (*fc.prev).clone();
        prev.format_change = None;
        let inner = rpr_xml(&prev);
        let inner = if inner.is_empty() { "<w:rPr/>".into() } else { inner };
        k.push(("w:rPrChange", format!("<w:rPrChange{}>{inner}</w:rPrChange>", rev_attrs(&fc.rev))));
    }
    let mut out = String::new();
    // Don't duplicate children the extra blob already carries for names we also wrote.
    let extra = c.extra.as_deref().map(|e| strip_known(e, &k));
    ordered("w:rPr", k, extra.as_deref(), RPR_ORDER, &mut out);
    out
}

/// Drops elements from an `extra` blob that we also write explicitly.
/// The `w:shd` for a shading, unless `extra` has the file's own for the same colour. An empty one
/// takes that away if there's no shading any more.
fn shd_xml(shading: Option<Option<Rgb>>, extra: Option<&str>) -> Option<(&'static str, String)> {
    let mut xml = shading.map(|s| format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", s.map_or("auto".into(), |s| s.hex())));
    if let Some(extra) = extra.filter(|e| e.contains("<w:shd")) {
        let wrapped = format!("<x{}>{extra}</x>", xml::all_ooxml_decls());
        let own = xml::parse(wrapped.as_bytes()).ok().and_then(|x| x.child("w:shd").cloned());
        if let Some(mut own) = own.filter(|own| super::read::shading(own) == shading.flatten()) {
            // The colours its file gives beside those of the theme.
            for (key, kept) in super::read::FILE_COLORS {
                if let Some(i) = own.attrs.iter().position(|(k, _)| k == kept) {
                    let value = own.attrs.remove(i).1;
                    own.attrs.iter_mut().filter(|(k, _)| k == key).for_each(|a| a.1 = value.clone());
                }
            }
            return Some(("w:shd", own.to_xml()));
        }
        xml.get_or_insert_default();
    }
    Some(("w:shd", xml?))
}

fn strip_known(extra: &str, known: &[(&'static str, String)]) -> String {
    let wrapped = format!("<x xmlns:w=\"{W_NS}\"{}>{extra}</x>", xml::all_ooxml_decls().replace(&format!(" xmlns:w=\"{W_NS}\""), ""));
    let Ok(root) = xml::parse(wrapped.as_bytes()) else { return extra.to_owned() };
    let mut s = String::new();
    for e in root.elements() {
        if !known.iter().any(|(n, _)| *n == e.name) {
            e.write_to(&mut s);
        }
    }
    s
}

fn border_xml(name: &str, b: &Border, shadow: bool) -> String {
    format!(
        "<{name} w:val=\"{}\" w:sz=\"{}\" w:space=\"{}\"{}{}/>",
        // Word tells `none` from `nil`: a paragraph's can take room, and text is cut where they meet.
        if b.style == BorderStyle::None && *b != Border::NIL { "none" } else { b.style.as_ooxml() },
        b.size,
        b.space,
        color_attrs("color", b.color),
        if shadow { " w:shadow=\"1\"" } else { "" }
    )
}

/// The HTML blocks in `parent`, and those in them.
fn divs_xml(tag: &str, divs: &[Div], parent: Option<i64>) -> String {
    let mut s = String::new();
    for d in divs.iter().filter(|d| d.parent == parent) {
        write!(s, "<w:div w:id=\"{}\">", d.id).ok();
        s.push_str(if d.quote { "<w:blockQuote w:val=\"1\"/>" } else { "" });
        s.push_str(if d.body { "<w:bodyDiv w:val=\"1\"/>" } else { "" });
        for (n, v) in ["marLeft", "marRight", "marTop", "marBottom"].iter().zip(d.margins) {
            write!(s, "<w:{n} w:val=\"{v}\"/>").ok();
        }
        let b = &d.borders;
        let side = |b: Option<Border>| b.or(Some(Border::NONE));
        s.push_str(&borders_xml("w:divBdr", &Borders { top: side(b.top), left: side(b.left), bottom: side(b.bottom), right: side(b.right), ..*b }, "w:between"));
        s.push_str(&divs_xml("w:divsChild", divs, Some(d.id)));
        s.push_str("</w:div>");
    }
    if s.is_empty() { s } else { format!("<{tag}>{s}</{tag}>") }
}

fn borders_xml(tag: &str, b: &Borders, inside_h: &str) -> String {
    let mut s = format!("<{tag}>");
    for (n, v) in [("w:top", b.top), ("w:left", b.left), ("w:bottom", b.bottom), ("w:right", b.right), (inside_h, b.between), ("w:insideV", b.inside_v)] {
        if let Some(v) = v {
            s.push_str(&border_xml(n, &v, b.shadow));
        }
    }
    write!(s, "</{tag}>").ok();
    s
}

struct Ctx<'a> {
    #[allow(dead_code)]
    doc: &'a Document,
    rels: Vec<Rel>,
    next_rel: u32,
    /// Media names → rId in the current part.
    media_rids: BTreeMap<String, String>,
    used_media: HashSet<String>,
    /// Header/footer index → (rId in document rels, part path).
    hf_rids: Vec<(String, String)>,
    /// Last `wp:docPr` id handed to a new drawing (unique across the package).
    drawing_id: u32,
    /// Writing inside `footnotes.xml` or `endnotes.xml`: note marks emit `<w:footnoteRef/>`.
    in_note: bool,
}

impl Ctx<'_> {
    fn new_rid(&mut self) -> String {
        loop {
            self.next_rel += 1;
            let id = format!("rIdQ{}", self.next_rel);
            if !self.rels.iter().any(|r| r.id == id) {
                return id;
            }
        }
    }

    fn add_rel(&mut self, ty: &str, target: &str, external: bool) -> String {
        if let Some(r) = self.rels.iter().find(|r| r.ty == ty && r.target == target && r.external == external) {
            return r.id.clone();
        }
        let id = self.new_rid();
        self.rels.push(Rel { id: id.clone(), ty: ty.into(), target: target.into(), external });
        id
    }

    fn media_rid(&mut self, name: &str, prefix: &str) -> String {
        self.used_media.insert(name.to_owned());
        if let Some(r) = self.media_rids.get(name) {
            return r.clone();
        }
        let target = format!("{prefix}media/{name}");
        let id = self.add_rel(REL_IMAGE, &target, false);
        self.media_rids.insert(name.to_owned(), id.clone());
        id
    }
}

/// The frame a drop cap is written as.
pub(super) fn drop_cap_frame(dc: DropCap) -> String {
    let kind = match dc.kind {
        DropCapKind::Drop => "drop",
        DropCapKind::Margin => "margin",
    };
    format!(
        "<w:framePr w:dropCap=\"{kind}\" w:lines=\"{}\" w:hSpace=\"{}\" w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"text\"/>",
        dc.lines.clamp(2, 10),
        dc.h_space.unwrap_or(120)
    )
}

fn ppr_xml(ctx: &mut Ctx, p: &ParaProps, mark: Option<&CharProps>, sect: Option<&Section>) -> String {
    let mut k: Vec<(&'static str, String)> = Vec::new();
    if let Some(s) = &p.style {
        k.push(("w:pStyle", format!("<w:pStyle w:val=\"{}\"/>", escape(s))));
    }
    onoff("w:keepNext", p.keep_next, &mut k);
    onoff("w:keepLines", p.keep_lines, &mut k);
    onoff("w:pageBreakBefore", p.page_break_before, &mut k);
    if let Some(dc) = p.drop_cap {
        k.push(("w:framePr", drop_cap_frame(dc)));
    }
    onoff("w:widowControl", p.widow_control, &mut k);
    onoff("w:suppressLineNumbers", p.suppress_line_numbers, &mut k);
    match p.numbering {
        Some(Some(nr)) => k.push(("w:numPr", format!("<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{}\"/></w:numPr>", nr.level, nr.num_id))),
        Some(None) => k.push(("w:numPr", "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"0\"/></w:numPr>".into())),
        None => {}
    }
    if let Some(b) = &p.borders {
        k.push(("w:pBdr", borders_xml("w:pBdr", b, "w:between")));
    }
    k.extend(shd_xml(p.shading, p.extra.as_deref()));
    if let Some(tabs) = &p.tabs {
        let mut s = String::from("<w:tabs>");
        for t in tabs.iter() {
            let val = match t.align {
                TabAlign::Left => "left",
                TabAlign::Center => "center",
                TabAlign::Right => "right",
                TabAlign::Decimal => "decimal",
                TabAlign::Bar => "bar",
                TabAlign::Number => "num",
                TabAlign::Clear => "clear",
            };
            let leader = match t.leader {
                TabLeader::None => "",
                TabLeader::Dot => " w:leader=\"dot\"",
                TabLeader::Hyphen => " w:leader=\"hyphen\"",
                TabLeader::Underscore => " w:leader=\"underscore\"",
                TabLeader::MiddleDot => " w:leader=\"middleDot\"",
            };
            write!(s, "<w:tab w:val=\"{val}\"{leader} w:pos=\"{}\"/>", t.pos).ok();
        }
        s.push_str("</w:tabs>");
        if tabs.is_empty() {
            s = String::new();
        }
        if !s.is_empty() {
            k.push(("w:tabs", s));
        }
    }
    onoff("w:suppressAutoHyphens", p.suppress_auto_hyphens, &mut k);
    onoff("w:wordWrap", p.word_wrap, &mut k);
    onoff("w:bidi", p.bidi, &mut k);
    onoff("w:snapToGrid", p.snap_to_grid, &mut k);
    onoff("w:autoSpaceDE", p.auto_space_de, &mut k);
    onoff("w:autoSpaceDN", p.auto_space_dn, &mut k);
    if p.space_before.is_some() || p.space_after.is_some() || p.before_lines.is_some() || p.after_lines.is_some() || p.line.is_some() || p.before_auto.is_some() || p.after_auto.is_some() {
        let mut s = String::from("<w:spacing");
        if let Some(b) = p.space_before {
            write!(s, " w:before=\"{b}\"").ok();
        }
        if let Some(l) = p.before_lines {
            write!(s, " w:beforeLines=\"{l}\"").ok();
        }
        if let Some(v) = p.before_auto {
            write!(s, " w:beforeAutospacing=\"{}\"", u8::from(v)).ok();
        }
        if let Some(a) = p.space_after {
            write!(s, " w:after=\"{a}\"").ok();
        }
        if let Some(l) = p.after_lines {
            write!(s, " w:afterLines=\"{l}\"").ok();
        }
        if let Some(v) = p.after_auto {
            write!(s, " w:afterAutospacing=\"{}\"", u8::from(v)).ok();
        }
        match p.line {
            Some(LineSpacing::Multiple(m)) => {
                write!(s, " w:line=\"{}\" w:lineRule=\"auto\"", (m * 240.0).round() as i32).ok();
            }
            Some(LineSpacing::Exact(t)) => {
                write!(s, " w:line=\"{t}\" w:lineRule=\"exact\"").ok();
            }
            Some(LineSpacing::AtLeast(t)) => {
                write!(s, " w:line=\"{t}\" w:lineRule=\"atLeast\"").ok();
            }
            None => {}
        }
        s.push_str("/>");
        k.push(("w:spacing", s));
    }
    let in_chars = [("left", p.indent_left_chars), ("right", p.indent_right_chars), (if p.indent_first_chars < Some(0) { "hanging" } else { "firstLine" }, p.indent_first_chars.map(i32::abs))];
    if p.indent_left.is_some() || p.indent_right.is_some() || p.indent_first.is_some() || in_chars.iter().any(|c| c.1.is_some()) {
        let mut s = String::from("<w:ind");
        if let Some(l) = p.indent_left {
            write!(s, " w:left=\"{l}\"").ok();
        }
        if let Some(r) = p.indent_right {
            write!(s, " w:right=\"{r}\"").ok();
        }
        match p.indent_first {
            Some(f) if f < 0 => {
                write!(s, " w:hanging=\"{}\"", -f).ok();
            }
            Some(f) => {
                write!(s, " w:firstLine=\"{f}\"").ok();
            }
            None => {}
        }
        for (side, c) in in_chars {
            if let Some(c) = c {
                write!(s, " w:{side}Chars=\"{c}\"").ok();
            }
        }
        s.push_str("/>");
        k.push(("w:ind", s));
    }
    onoff("w:contextualSpacing", p.contextual_spacing, &mut k);
    if let Some(a) = p.align {
        k.push(("w:jc", format!("<w:jc w:val=\"{}\"/>", a.as_ooxml())));
    }
    if let Some(o) = p.outline_level {
        k.push(("w:outlineLvl", format!("<w:outlineLvl w:val=\"{o}\"/>")));
    }
    if let Some(a) = p.text_alignment {
        let v = match a {
            TextAlignment::Auto => "auto",
            TextAlignment::Top => "top",
            TextAlignment::Center => "center",
            TextAlignment::Baseline => "baseline",
            TextAlignment::Bottom => "bottom",
        };
        k.push(("w:textAlignment", format!("<w:textAlignment w:val=\"{v}\"/>")));
    }
    if let Some(m) = mark
        && !m.is_empty()
    {
        k.push(("w:rPr", mark_rpr_xml(m)));
    }
    if let Some(sect) = sect {
        k.push(("w:sectPr", sect_xml(ctx, sect)));
    }
    if let Some(fc) = &p.format_change {
        let mut prev = (*fc.prev).clone();
        prev.format_change = None;
        let inner = ppr_xml(ctx, &prev, None, None);
        let inner = if inner.is_empty() { "<w:pPr/>".into() } else { inner };
        k.push(("w:pPrChange", format!("<w:pPrChange{}>{inner}</w:pPrChange>", rev_attrs(&fc.rev))));
    }
    let mut out = String::new();
    let extra = p.extra.as_deref().map(|e| strip_known(e, &k));
    ordered("w:pPr", k, extra.as_deref(), PPR_ORDER, &mut out);
    out
}

fn sect_xml(ctx: &mut Ctx, s: &Section) -> String {
    let mut k: Vec<(&'static str, String)> = Vec::new();
    let mut refs = String::new();
    for (tag, r) in [("w:headerReference", &s.headers), ("w:footerReference", &s.footers)] {
        for (ty, idx) in [("default", r.default), ("first", r.first), ("even", r.even)] {
            if let Some(i) = idx
                && let Some((rid, _)) = ctx.hf_rids.get(i as usize)
            {
                write!(refs, "<{tag} w:type=\"{ty}\" r:id=\"{}\"/>", escape(rid)).ok();
            }
        }
    }
    if !refs.is_empty() {
        k.push(("w:headerReference", refs));
    }
    let ty = match s.start {
        SectionStart::NextPage => None,
        SectionStart::Continuous => Some("continuous"),
        SectionStart::EvenPage => Some("evenPage"),
        SectionStart::OddPage => Some("oddPage"),
        SectionStart::NextColumn => Some("nextColumn"),
    };
    if let Some(t) = ty {
        k.push(("w:type", format!("<w:type w:val=\"{t}\"/>")));
    }
    let orient = if s.landscape { " w:orient=\"landscape\"" } else { "" };
    k.push(("w:pgSz", format!("<w:pgSz w:w=\"{}\" w:h=\"{}\"{orient}/>", s.page_w, s.page_h)));
    k.push((
        "w:pgMar",
        format!(
            "<w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"{}\" w:footer=\"{}\" w:gutter=\"{}\"/>",
            if s.exact_top { -s.margin_top } else { s.margin_top },
            s.margin_right,
            if s.exact_bottom { -s.margin_bottom } else { s.margin_bottom },
            s.margin_left,
            s.header_dist,
            s.footer_dist,
            s.gutter
        ),
    ));
    if s.page_num_start.is_some() || s.page_num_format != NumberFormatKind::Decimal || s.page_num_other.is_some() || s.page_num_chapter.is_some() {
        let mut t = String::from("<w:pgNumType");
        let fmt = match s.page_num_format {
            NumberFormatKind::Decimal => s.page_num_other.as_deref(),
            NumberFormatKind::LowerRoman => Some("lowerRoman"),
            NumberFormatKind::UpperRoman => Some("upperRoman"),
            NumberFormatKind::LowerLetter => Some("lowerLetter"),
            NumberFormatKind::UpperLetter => Some("upperLetter"),
            NumberFormatKind::None => Some("none"),
        };
        if let Some(f) = fmt {
            write!(t, " w:fmt=\"{}\"", escape(f)).ok();
        }
        if let Some(st) = s.page_num_start {
            write!(t, " w:start=\"{st}\"").ok();
        }
        if let Some((level, sep)) = s.page_num_chapter {
            write!(t, " w:chapStyle=\"{level}\"").ok();
            let sep = match sep {
                '.' => "period",
                ':' => "colon",
                '—' => "emDash",
                '–' => "enDash",
                _ => "hyphen",
            };
            if sep != "hyphen" {
                write!(t, " w:chapSep=\"{sep}\"").ok();
            }
        }
        t.push_str("/>");
        k.push(("w:pgNumType", t));
    }
    if let Some(pb) = s.page_borders
        && !pb.borders.is_empty()
    {
        let mut t = String::from("<w:pgBorders");
        if pb.offset_from == PageBorderOffset::Page {
            t.push_str(" w:offsetFrom=\"page\"");
        } else {
            t.push_str(" w:offsetFrom=\"text\"");
        }
        if pb.first_page_only {
            t.push_str(" w:display=\"firstPage\"");
        } else if pb.not_first_page {
            t.push_str(" w:display=\"notFirstPage\"");
        }
        if pb.back {
            t.push_str(" w:zOrder=\"back\"");
        }
        t.push('>');
        for (name, b) in [
            ("w:top", pb.borders.top),
            ("w:left", pb.borders.left),
            ("w:bottom", pb.borders.bottom),
            ("w:right", pb.borders.right),
        ] {
            if let Some(b) = b {
                t.push_str(&border_xml(name, &b, pb.borders.shadow));
            }
        }
        t.push_str("</w:pgBorders>");
        k.push(("w:pgBorders", t));
    }
    if let Some(fp) = &s.footnote_pr {
        k.push(("w:footnotePr", note_props_xml("w:footnotePr", fp)));
    }
    if let Some(ep) = &s.endnote_pr {
        k.push(("w:endnotePr", note_props_xml("w:endnotePr", ep)));
    }
    if let Some(ln) = s.line_numbers {
        let mut t = format!("<w:lnNumType w:countBy=\"{}\"", ln.count_by.max(1));
        if ln.start != 1 {
            write!(t, " w:start=\"{}\"", ln.start.saturating_sub(1)).ok();
        }
        if let Some(d) = ln.distance {
            write!(t, " w:distance=\"{d}\"").ok();
        }
        let r = match ln.restart {
            LineNumberRestart::NewPage => "newPage",
            LineNumberRestart::NewSection => "newSection",
            LineNumberRestart::Continuous => "continuous",
        };
        write!(t, " w:restart=\"{r}\"/>").ok();
        k.push(("w:lnNumType", t));
    }
    let sep = if s.column_sep { " w:sep=\"1\"" } else { "" };
    if !s.column_widths.is_empty() {
        let mut t = format!("<w:cols w:num=\"{}\" w:space=\"{}\" w:equalWidth=\"0\"{sep}>", s.column_widths.len(), s.column_space);
        for (i, &(w, sp)) in s.column_widths.iter().enumerate() {
            if i + 1 < s.column_widths.len() {
                write!(t, "<w:col w:w=\"{w}\" w:space=\"{sp}\"/>").ok();
            } else {
                write!(t, "<w:col w:w=\"{w}\"/>").ok();
            }
        }
        t.push_str("</w:cols>");
        k.push(("w:cols", t));
    } else {
        let num = if s.columns > 1 { format!(" w:num=\"{}\"", s.columns) } else { String::new() };
        k.push(("w:cols", format!("<w:cols w:space=\"{}\"{num}{sep}/>", s.column_space)));
    }
    if s.title_page {
        k.push(("w:titlePg", "<w:titlePg/>".into()));
    }
    onoff("w:bidi", s.bidi, &mut k);
    if s.rtl_gutter {
        k.push(("w:rtlGutter", "<w:rtlGutter/>".into()));
    }
    let mut out = String::new();
    let mut known = vec![
        ("w:headerReference", String::new()),
        ("w:footerReference", String::new()),
        ("w:type", String::new()),
        ("w:pgSz", String::new()),
        ("w:pgMar", String::new()),
        ("w:pgBorders", String::new()),
        ("w:pgNumType", String::new()),
        ("w:cols", String::new()),
        ("w:titlePg", String::new()),
        ("w:bidi", String::new()),
        ("w:rtlGutter", String::new()),
    ];
    // Line numbering that's off (no w:countBy, or by 0) is kept verbatim in `extra`.
    if s.line_numbers.is_some() {
        known.push(("w:lnNumType", String::new()));
    }
    let extra = s.extra.as_deref().map(|e| strip_known(e, &known));
    ordered("w:sectPr", k, extra.as_deref(), SECT_ORDER, &mut out);
    out
}

fn width_xml(tag: &str, w: TblWidth) -> String {
    let ty = match w.kind {
        WidthType::Auto => "auto",
        WidthType::Dxa => "dxa",
        WidthType::Pct => "pct",
        WidthType::Nil => "nil",
    };
    format!("<{tag} w:w=\"{}\" w:type=\"{ty}\"/>", w.w)
}

fn margins_xml(tag: &str, m: &Margins) -> Option<String> {
    if m.top.is_none() && m.left.is_none() && m.bottom.is_none() && m.right.is_none() {
        return None;
    }
    let mut s = format!("<{tag}>");
    for (n, v) in [("w:top", m.top), ("w:left", m.left), ("w:bottom", m.bottom), ("w:right", m.right)] {
        if let Some(v) = v {
            write!(s, "<{n} w:w=\"{v}\" w:type=\"dxa\"/>").ok();
        }
    }
    write!(s, "</{tag}>").ok();
    Some(s)
}

fn tblpr_xml(t: &TableProps) -> String {
    let mut k: Vec<(&'static str, String)> = Vec::new();
    if let Some(s) = &t.style {
        k.push(("w:tblStyle", format!("<w:tblStyle w:val=\"{}\"/>", escape(s))));
    }
    if let Some(on) = t.bidi {
        k.push(("w:bidiVisual", if on { "<w:bidiVisual/>" } else { "<w:bidiVisual w:val=\"0\"/>" }.into()));
    }
    k.push(("w:tblW", width_xml("w:tblW", t.width)));
    if let Some(a) = t.align {
        let v = match a {
            Align::Center => "center",
            Align::Right => "right",
            _ => "left",
        };
        k.push(("w:jc", format!("<w:jc w:val=\"{v}\"/>")));
    }
    if let Some(i) = t.indent {
        k.push(("w:tblInd", format!("<w:tblInd w:w=\"{i}\" w:type=\"dxa\"/>")));
    } else if t.no_indent {
        k.push(("w:tblInd", "<w:tblInd w:w=\"0\" w:type=\"auto\"/>".to_owned()));
    }
    if let Some(b) = &t.borders {
        k.push(("w:tblBorders", borders_xml("w:tblBorders", b, "w:insideH")));
    }
    k.extend(shd_xml(t.shading.map(Some), t.extra.as_deref()));
    if t.fixed_layout {
        k.push(("w:tblLayout", "<w:tblLayout w:type=\"fixed\"/>".into()));
    }
    if let Some(m) = margins_xml("w:tblCellMar", &t.cell_margins) {
        k.push(("w:tblCellMar", m));
    }
    if let Some(l) = &t.look {
        k.push(("w:tblLook", l.to_string()));
    }
    let mut out = String::new();
    let extra = t.extra.as_deref().map(|e| strip_known(e, &k));
    ordered("w:tblPr", k, extra.as_deref(), TBLPR_ORDER, &mut out);
    if out.is_empty() {
        out.push_str("<w:tblPr/>");
    }
    out
}

fn write_blocks(ctx: &mut Ctx, blocks: &[Block], media_prefix: &str, top: bool, out: &mut String) {
    let mut close_stack: Vec<&str> = Vec::new();
    for b in blocks {
        if let Some(w) = b.sdt() {
            for (open, close) in &w.open {
                out.push_str(open);
                close_stack.push(close);
            }
        }
        match b {
            Block::Para(p) => write_para(ctx, p, media_prefix, top, out),
            Block::Table(t) => write_table(ctx, t, media_prefix, out),
        }
        if let Some(w) = b.sdt() {
            let n = (w.close as usize).min(close_stack.len());
            for _ in 0..n {
                if let Some(c) = close_stack.pop() {
                    out.push_str(c);
                }
            }
        }
    }
    while let Some(c) = close_stack.pop() {
        out.push_str(c);
    }
}

fn write_table(ctx: &mut Ctx, t: &Table, media_prefix: &str, out: &mut String) {
    out.push_str("<w:tbl>");
    out.push_str(&tblpr_xml(&t.props));
    out.push_str("<w:tblGrid>");
    for g in &t.grid {
        write!(out, "<w:gridCol w:w=\"{g}\"/>").ok();
    }
    out.push_str("</w:tblGrid>");
    let mut row_close: Vec<&str> = Vec::new();
    for row in &t.rows {
        if let Some(w) = row.props.sdt.as_deref() {
            for (open, close) in &w.open {
                out.push_str(open);
                row_close.push(close);
            }
        }
        write!(out, "<w:tr{}>", session_attributes(row.props.sessions, "Tr")).ok();
        if let Some(x) = &row.props.exceptions {
            out.push_str(x);
        } else if let Some(b) = &row.props.borders {
            out.push_str(&format!("<w:tblPrEx>{}</w:tblPrEx>", borders_xml("w:tblBorders", b, "w:insideH")));
        }
        let mut k: Vec<(&'static str, String)> = Vec::new();
        if row.props.grid_before > 0 {
            k.push(("w:gridBefore", format!("<w:gridBefore w:val=\"{}\"/>", row.props.grid_before)));
        }
        if row.props.grid_after > 0 {
            k.push(("w:gridAfter", format!("<w:gridAfter w:val=\"{}\"/>", row.props.grid_after)));
        }
        if row.props.cant_split {
            k.push(("w:cantSplit", "<w:cantSplit/>".into()));
        }
        if let Some((h, rule)) = row.props.height {
            let r = match rule {
                HeightRule::Exact => " w:hRule=\"exact\"",
                HeightRule::AtLeast => " w:hRule=\"atLeast\"",
                HeightRule::Auto => "",
            };
            k.push(("w:trHeight", format!("<w:trHeight w:val=\"{h}\"{r}/>")));
        }
        if row.props.header {
            k.push(("w:tblHeader", "<w:tblHeader/>".into()));
        }
        for (rev, xml) in &row.props.revisions {
            k.push((if rev.kind == RevKind::Insert { "w:ins" } else { "w:del" }, xml.to_string()));
        }
        let extra = row.props.extra.as_deref().map(|e| strip_known(e, &k));
        ordered("w:trPr", k, extra.as_deref(), TRPR_ORDER, out);
        let mut cell_close: Vec<&str> = Vec::new();
        for cell in &row.cells {
            if let Some(w) = cell.props.sdt.as_deref() {
                for (open, close) in &w.open {
                    out.push_str(open);
                    cell_close.push(close);
                }
            }
            out.push_str("<w:tc>");
            let c = &cell.props;
            let mut k: Vec<(&'static str, String)> = vec![("w:tcW", width_xml("w:tcW", c.width))];
            if c.grid_span > 1 {
                k.push(("w:gridSpan", format!("<w:gridSpan w:val=\"{}\"/>", c.grid_span)));
            }
            match c.v_merge {
                VMerge::Restart => k.push(("w:vMerge", "<w:vMerge w:val=\"restart\"/>".into())),
                VMerge::Continue => k.push(("w:vMerge", "<w:vMerge/>".into())),
                VMerge::None => {}
            }
            if !c.borders.is_empty() || c.diag_down.is_some() || c.diag_up.is_some() {
                let mut xml = borders_xml("w:tcBorders", &c.borders, "w:insideH");
                if c.diag_down.is_some() || c.diag_up.is_some() {
                    let close = "</w:tcBorders>";
                    if let Some(stem) = xml.strip_suffix(close) {
                        let mut s = stem.to_owned();
                        if let Some(b) = c.diag_down {
                            s.push_str(&border_xml("w:tl2br", &b, false));
                        }
                        if let Some(b) = c.diag_up {
                            s.push_str(&border_xml("w:tr2bl", &b, false));
                        }
                        s.push_str(close);
                        xml = s;
                    }
                }
                k.push(("w:tcBorders", xml));
            }
            k.extend(shd_xml(c.shading, c.extra.as_deref()));
            if let Some(m) = margins_xml("w:tcMar", &c.margins) {
                k.push(("w:tcMar", m));
            }
            match c.text_dir {
                TextDirection::TbRl => k.push(("w:textDirection", "<w:textDirection w:val=\"tbRl\"/>".into())),
                TextDirection::TbRlV => k.push(("w:textDirection", "<w:textDirection w:val=\"tbRlV\"/>".into())),
                TextDirection::BtLr => k.push(("w:textDirection", "<w:textDirection w:val=\"btLr\"/>".into())),
                TextDirection::TbLr => k.push(("w:textDirection", "<w:textDirection w:val=\"tbLrV\"/>".into())),
                TextDirection::Horizontal => {}
            }
            match c.v_align {
                VAlign::Center => k.push(("w:vAlign", "<w:vAlign w:val=\"center\"/>".into())),
                VAlign::Bottom => k.push(("w:vAlign", "<w:vAlign w:val=\"bottom\"/>".into())),
                VAlign::Top if c.own_top => k.push(("w:vAlign", "<w:vAlign w:val=\"top\"/>".into())),
                VAlign::Top => {}
            }
            let extra = c.extra.as_deref().map(|e| strip_known(e, &k));
            ordered("w:tcPr", k, extra.as_deref(), TCPR_ORDER, out);
            write_blocks(ctx, &cell.blocks, media_prefix, false, out);
            // A cell must end with a paragraph.
            if !matches!(cell.blocks.last(), Some(Block::Para(_))) {
                out.push_str("<w:p/>");
            }
            out.push_str("</w:tc>");
            if let Some(w) = cell.props.sdt.as_deref() {
                let n = (w.close as usize).min(cell_close.len());
                for _ in 0..n {
                    if let Some(cl) = cell_close.pop() {
                        out.push_str(cl);
                    }
                }
            }
        }
        while let Some(cl) = cell_close.pop() {
            out.push_str(cl);
        }
        out.push_str("</w:tr>");
        if let Some(w) = row.props.sdt.as_deref() {
            let n = (w.close as usize).min(row_close.len());
            for _ in 0..n {
                if let Some(cl) = row_close.pop() {
                    out.push_str(cl);
                }
            }
        }
    }
    while let Some(cl) = row_close.pop() {
        out.push_str(cl);
    }
    out.push_str("</w:tbl>");
}

/// Writes run text, turning special characters into their elements.
/// Unique ids for the `w:ins`/`w:del` elements written.
static REV_IDS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(10_000);

fn rev_attrs(r: &Revision) -> String {
    let id = REV_IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut s = format!(" w:id=\"{id}\" w:author=\"{}\"", escape(&r.author));
    if let Some(d) = &r.date {
        write!(s, " w:date=\"{}\"", escape(d)).ok();
    }
    s
}

/// What a field's instruction is written in. Word refuses `w:instrText` inside `w:del`.
fn code_tag() -> &'static str {
    if IN_DEL.with(|d| d.get()) { "w:delInstrText" } else { "w:instrText" }
}

/// A paragraph mark's run properties, with its tracked insertion or deletion.
fn mark_rpr_xml(m: &CharProps) -> String {
    let base = rpr_xml(m);
    let Some(r) = &m.rev else { return base };
    let tag = if r.kind == RevKind::Insert { "w:ins" } else { "w:del" };
    let rev = format!("<{tag}{}/>", rev_attrs(r));
    match base.strip_prefix("<w:rPr>") {
        Some(rest) => format!("<w:rPr>{rev}{rest}"),
        None => format!("<w:rPr>{rev}</w:rPr>"),
    }
}

thread_local! {
    /// Text is being written inside `w:del` (as `w:delText`).
    static IN_DEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The markers `loose_fields` found, by address.
    static LOOSE_FIELDS: std::cell::RefCell<HashSet<*const Marker>> = std::cell::RefCell::default();
    /// The comments with a reference mark somewhere.
    static COMMENT_REFS: std::cell::RefCell<HashSet<u32>> = std::cell::RefCell::default();
    /// Text of a complex script has the size of other text where it has none itself: the document
    /// isn't from a DOCX.
    static ONE_SIZE: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// `run` is its start and formatting.
fn write_text_run(run: &str, text: &str, props: &CharProps, out: &mut String) {
    if text.is_empty() {
        return;
    }
    let clear = props.clear;
    let mut private = None;
    if let Some(s) = &props.symbol {
        if s.text && matches!(&props.fonts.ascii, Some(FontRef::Name(f)) if *f == s.font) {
            private = char::from_u32(s.code as u32).map(|c| c.to_string().repeat(text.chars().count()));
        } else {
            out.push_str(run);
            for _ in text.chars() {
                write!(out, "<w:sym w:font=\"{}\" w:char=\"{:04X}\"/>", escape(&s.font), s.code).ok();
            }
            out.push_str("</w:r>");
            return;
        }
    }
    let text = private.as_deref().unwrap_or(text);
    let text_tag = if IN_DEL.with(|d| d.get()) { "w:delText" } else { "w:t" };
    out.push_str(run);
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut String| {
        if !buf.is_empty() {
            out.push('<');
            out.push_str(text_tag);
            out.push_str(" xml:space=\"preserve\">");
            xml::escape_into(out, buf, false);
            out.push_str("</");
            out.push_str(text_tag);
            out.push('>');
            buf.clear();
        }
    };
    let symbols = ["Symbol", "Wingdings", "Wingdings 2", "Wingdings 3"].into_iter().find(|f| run.contains(&format!("w:ascii=\"{f}\"")));
    for ch in text.chars() {
        if !ch.is_ascii()
            && let Some(font) = symbols
            && let Some(code) = quire_model::symbols::unicode_to_symbol(font, ch)
        {
            flush(&mut buf, out);
            write!(out, "<w:sym w:font=\"{font}\" w:char=\"{:04X}\"/>", code as u32).ok();
            continue;
        }
        let el = match ch {
            '\t' => Some("<w:tab/>"),
            LINE_BREAK => Some(match clear {
                Some([true, true]) => "<w:br w:type=\"textWrapping\" w:clear=\"all\"/>",
                Some([true, false]) => "<w:br w:type=\"textWrapping\" w:clear=\"left\"/>",
                Some([false, true]) => "<w:br w:type=\"textWrapping\" w:clear=\"right\"/>",
                _ => "<w:br/>",
            }),
            PAGE_BREAK => Some("<w:br w:type=\"page\"/>"),
            COLUMN_BREAK => Some("<w:br w:type=\"column\"/>"),
            '\u{2011}' => Some("<w:noBreakHyphen/>"),
            '\u{00AD}' => Some("<w:softHyphen/>"),
            _ => None,
        };
        match el {
            Some(e) => {
                flush(&mut buf, out);
                out.push_str(e);
            }
            None => buf.push(ch),
        }
    }
    flush(&mut buf, out);
    out.push_str("</w:r>");
}

fn new_drawing_xml(img: &Image, rid: &str, id: u32) -> String {
    let alt = img.alt.as_deref().map(escape).unwrap_or_default();
    let graphic = format!(
        concat!(
            "<wp:extent cx=\"{cx}\" cy=\"{cy}\"/>{room}{wrap}<wp:docPr id=\"{id}\" name=\"Picture {id}\" descr=\"{alt}\"/>",
            "<wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>",
            "<a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">",
            "<pic:pic><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"Picture {id}\" descr=\"{alt}\"/><pic:cNvPicPr/></pic:nvPicPr>",
            "<pic:blipFill><a:blip r:embed=\"{rid}\">{effects}</a:blip>{crop}<a:stretch><a:fillRect/></a:stretch></pic:blipFill>",
            "<pic:spPr><a:xfrm{turned}><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{xw}\" cy=\"{xh}\"/></a:xfrm>{shape}{outline}</pic:spPr>",
            "</pic:pic></a:graphicData></a:graphic>"
        ),
        cx = img.cx,
        cy = img.cy,
        xw = img.xfrm_size().0,
        xh = img.xfrm_size().1,
        id = id,
        alt = alt,
        rid = rid,
        turned = turned(img.adjust.rot, img.adjust.flip_h, img.adjust.flip_v),
        crop = src_rect(img).map(|r| r.to_xml()).unwrap_or_default(),
        shape = img.adjust.shape.as_ref().map_or_else(|| "<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>".to_owned(), |g| geom_xml(g, None)),
        room = if img.adjust.outline.is_some() || img.effect != [0; 4] {
                let [l, t, r, b] = img.effect;
                format!("<wp:effectExtent l=\"{l}\" t=\"{t}\" r=\"{r}\" b=\"{b}\"/>")
        } else {
            String::new()
        },
        outline = img.adjust.outline.map_or(String::new(), |o| {
            let dash = if o.dash == LineDash::Solid { String::new() } else { format!("<a:prstDash val=\"{}\"/>", o.dash.name()) };
            let (rgb, alpha) = (o.color >> 8, (o.color & 255) * 100_000 / 255);
            let alpha = if alpha < 100_000 { format!("<a:alpha val=\"{alpha}\"/>") } else { String::new() };
            let (cap, join) = pen_xml(o.pen);
            format!("<a:ln w=\"{}\"{cap}><a:solidFill><a:srgbClr val=\"{rgb:06X}\">{alpha}</a:srgbClr></a:solidFill>{dash}{join}</a:ln>", units::pt_to_emu(o.width))
        }),
        effects = blip_effects(&img.adjust).iter().map(|e| e.to_xml()).collect::<String>(),
        wrap = match img.anchor.as_ref() {
            None => String::new(),
            Some(a) => wrap_xml(a),
        }
    );
    let Some(a) = &img.anchor else {
        return format!("<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">{graphic}</wp:inline></w:drawing>");
    };
    anchor_xml(a, id, &graphic)
}

/// The picture of an importer's group as its part of the drawing and its XML, `off` being its `a:off`.
pub(crate) fn grouped_picture(img: &Image, id: u32, off: &str) -> (ShapePart, String) {
    let xml = new_drawing_xml(&Image { anchor: None, ..img.clone() }, &format!("{MEDIA_PLACEHOLDER}{}", img.media), id);
    let xml = xml.find("<pic:pic>").zip(xml.find("</a:graphicData>")).map_or("", |(a, b)| &xml[a..b]).replacen("<a:off x=\"0\" y=\"0\"/>", off, 1);
    let mut part = text_box("", 1.0, 1.0).parts.remove(0);
    (part.fill, part.line, part.text) = (None, None, Vec::new());
    (part.rot, part.flip_h, part.flip_v) = (img.adjust.rot, img.adjust.flip_h, img.adjust.flip_v);
    part.effects.picture.crop = img.crop;
    part.image = Some(img.media.clone());
    (part, xml)
}

/// Makes an inline drawing (`wp:inline` source XML) a floating one placed by `a`.
pub fn anchor_drawing(d: &mut Drawing, a: Anchor, id: u32) {
    let x = &d.source_xml;
    if let (Some(open), Some(close)) = (x.find("<wp:inline"), x.rfind("</wp:inline>"))
        && let Some(gt) = x[open..].find('>')
    {
        let mut inner = x[open + gt + 1..close].to_owned();
        let at = inner.find("<wp:docPr").unwrap_or(0);
        inner.insert_str(at, &wrap_xml(&a));
        d.source_xml = anchor_xml(&a, id, &inner).into();
    }
    d.anchor = Some(a);
}

/// A `w:drawing` floating by `a` around `inner` (extent, wrap, docPr, … graphic).
fn anchor_xml(a: &Anchor, id: u32, graphic: &str) -> String {
    // wp:anchor wants extent before wrap, but positions and simplePos first.
    let rel = |r: AnchorRel, horiz: bool| match r {
        AnchorRel::StartMargin => if horiz { "leftMargin" } else { "topMargin" },
        AnchorRel::EndMargin => if horiz { "rightMargin" } else { "bottomMargin" },
        AnchorRel::InsideMargin => "insideMargin",
        AnchorRel::OutsideMargin => "outsideMargin",
        AnchorRel::Page => "page",
        AnchorRel::Margin => "margin",
        AnchorRel::Column => if horiz { "column" } else { "paragraph" },
        AnchorRel::Paragraph => if horiz { "character" } else { "paragraph" },
        AnchorRel::Line => if horiz { "character" } else { "line" },
    };
    let pos = |tag: &str, r: AnchorRel, off: i64, al: Option<PosAlign>, pct: Option<i64>, horiz: bool| {
        let inner = if let Some(pct) = pct {
            format!("<wp14:{}>{pct}</wp14:{}>", if horiz { "pctPosHOffset" } else { "pctPosVOffset" }, if horiz { "pctPosHOffset" } else { "pctPosVOffset" })
        } else {
            match al {
                Some(PosAlign::Start) => format!("<wp:align>{}</wp:align>", if horiz { "left" } else { "top" }),
                Some(PosAlign::Center) => "<wp:align>center</wp:align>".to_owned(),
                Some(PosAlign::Inside) => "<wp:align>inside</wp:align>".to_owned(),
                Some(PosAlign::Outside) => "<wp:align>outside</wp:align>".to_owned(),
                Some(PosAlign::End) => format!("<wp:align>{}</wp:align>", if horiz { "right" } else { "bottom" }),
                None => format!("<wp:posOffset>{off}</wp:posOffset>"),
            }
        };
        format!("<wp:{tag} relativeFrom=\"{}\">{inner}</wp:{tag}>", rel(r, horiz))
    };
    format!(
        "<w:drawing><wp:anchor distT=\"{}\" distB=\"{}\" distL=\"{}\" distR=\"{}\" simplePos=\"0\" relativeHeight=\"{}\" behindDoc=\"{}\" locked=\"0\" layoutInCell=\"{}\" allowOverlap=\"{}\"><wp:simplePos x=\"0\" y=\"0\"/>{}{}{graphic}</wp:anchor></w:drawing>",
        a.dist[0],
        a.dist[1],
        a.dist[2],
        a.dist[3],
        if a.height == Anchor::HEIGHT { 251_659_264 + id } else { a.relative_height() },
        if a.behind { 1 } else { 0 },
        if a.layout_in_cell { 1 } else { 0 },
        if a.allow_overlap { 1 } else { 0 },
        pos("positionH", a.rel_x, a.x, a.align_x, a.pct_x, true),
        pos("positionV", a.rel_y, a.y, a.align_y, a.pct_y, false),
    )
}

fn wrap_side_str(side: WrapSide) -> &'static str {
    match side {
        WrapSide::Left => "left",
        WrapSide::Right => "right",
        WrapSide::Largest => "largest",
        WrapSide::BothSides => "bothSides",
    }
}

fn wrap_el(a: &Anchor) -> El {
    match a.wrap {
        Wrap::None => El::new("wp:wrapNone"),
        Wrap::TopBottom => El::new("wp:wrapTopAndBottom"),
        Wrap::Square => {
            let mut w = El::new("wp:wrapSquare");
            w.attrs.push(("wrapText".into(), wrap_side_str(a.wrap_side).into()));
            w
        }
        Wrap::Tight | Wrap::Through => {
            let mut w = El::new(if a.wrap == Wrap::Tight { "wp:wrapTight" } else { "wp:wrapThrough" });
            w.attrs.push(("wrapText".into(), wrap_side_str(a.wrap_side).into()));
            let pts: &[(i32, i32)] = a
                .wrap_polygon
                .as_deref()
                .filter(|p| p.len() >= 3)
                .unwrap_or(&[(0, 0), (0, 21600), (21600, 21600), (21600, 0), (0, 0)]);
            let mut poly = El::new("wp:wrapPolygon");
            poly.attrs.push(("edited".into(), "0".into()));
            for (i, &(px, py)) in pts.iter().enumerate() {
                let mut pt = El::new(if i == 0 { "wp:start" } else { "wp:lineTo" });
                pt.attrs.push(("x".into(), px.to_string()));
                pt.attrs.push(("y".into(), py.to_string()));
                poly.children.push(xml::Node::El(pt));
            }
            w.children.push(xml::Node::El(poly));
            w
        }
    }
}

fn wrap_xml(a: &Anchor) -> String {
    wrap_el(a).to_xml()
}

/// Brings an imported `wp:anchor` in line with the model: position, wrapping, behind text.
fn patch_anchor(e: &mut El, a: &Anchor) {
    // Leave attributes whose value already means the same as they are, so an untouched anchor
    // keeps its bytes (and its spelling, if it says `true` or `false`).
    let set_bool_attr = |el: &mut El, key: &str, val: bool, default: bool| {
        let cur = match el.attr(key) {
            Some(v) => v == "1" || v.eq_ignore_ascii_case("true"),
            None => default,
        };
        if cur == val {
            return;
        }
        let s = if val { "1" } else { "0" };
        match el.attrs.iter_mut().find(|(k, _)| k == key) {
            Some((_, v)) => *v = s.into(),
            None => el.attrs.push((key.into(), s.into())),
        }
    };
    set_bool_attr(e, "behindDoc", a.behind, false);
    set_bool_attr(e, "layoutInCell", a.layout_in_cell, true);
    set_bool_attr(e, "allowOverlap", a.allow_overlap, true);
    fn rel_of(v: Option<&str>, horiz: bool) -> AnchorRel {
        match v {
            Some("page") => AnchorRel::Page,
            Some("leftMargin" | "topMargin") => AnchorRel::StartMargin,
            Some("rightMargin" | "bottomMargin") => AnchorRel::EndMargin,
            Some("insideMargin") => AnchorRel::InsideMargin,
            Some("outsideMargin") => AnchorRel::OutsideMargin,
            Some("margin") => AnchorRel::Margin,
            Some("paragraph" | "character") => AnchorRel::Paragraph,
            Some("line") => AnchorRel::Line,
            _ => if horiz { AnchorRel::Column } else { AnchorRel::Paragraph },
        }
    }
    fn rel_name(r: AnchorRel, horiz: bool) -> &'static str {
        match r {
            AnchorRel::StartMargin => if horiz { "leftMargin" } else { "topMargin" },
            AnchorRel::EndMargin => if horiz { "rightMargin" } else { "bottomMargin" },
            AnchorRel::InsideMargin => "insideMargin",
            AnchorRel::OutsideMargin => "outsideMargin",
            AnchorRel::Page => "page",
            AnchorRel::Margin => "margin",
            AnchorRel::Column => if horiz { "column" } else { "paragraph" },
            AnchorRel::Paragraph => if horiz { "character" } else { "paragraph" },
            AnchorRel::Line => if horiz { "character" } else { "line" },
        }
    }
    fn align_text(al: PosAlign, horiz: bool) -> &'static str {
        match al {
            PosAlign::Start => if horiz { "left" } else { "top" },
            PosAlign::Center => "center",
            PosAlign::Inside => "inside",
            PosAlign::Outside => "outside",
            PosAlign::End => if horiz { "right" } else { "bottom" },
        }
    }
    fn pos_name(horiz: bool) -> &'static str {
        if horiz { "wp:positionH" } else { "wp:positionV" }
    }
    fn find_pos<'a>(el: &'a El, horiz: bool) -> Option<&'a El> {
        let name = pos_name(horiz);
        el.child(name).or_else(|| el.children_named("mc:AlternateContent").find_map(|ac| ac.child("mc:Fallback").and_then(|f| f.child(name))))
    }
    fn pos_same(el: &El, rel: AnchorRel, off: i64, al: Option<PosAlign>, pct: Option<i64>, horiz: bool) -> bool {
        if rel_of(el.attr("relativeFrom"), horiz) != rel {
            return false;
        }
        if let Some(pv) = pct {
            let name = if horiz { "wp14:pctPosHOffset" } else { "wp14:pctPosVOffset" };
            return el.child(name).and_then(|x| x.text().trim().parse::<i64>().ok()) == Some(pv);
        }
        if let Some(a) = al {
            return el.child("wp:align").is_some_and(|x| x.text().trim() == align_text(a, horiz));
        }
        el.child("wp:posOffset").and_then(|x| x.text().trim().parse::<i64>().ok()) == Some(off)
    }
    fn write_pos(el: &mut El, rel: AnchorRel, off: i64, al: Option<PosAlign>, pct: Option<i64>, horiz: bool) {
        let rv = rel_name(rel, horiz);
        match el.attrs.iter_mut().find(|(k, _)| k == "relativeFrom") {
            Some((_, x)) => *x = rv.into(),
            None => el.attrs.push(("relativeFrom".into(), rv.into())),
        }
        let child = if let Some(pv) = pct {
            let mut x = El::new(if horiz { "wp14:pctPosHOffset" } else { "wp14:pctPosVOffset" });
            x.children.push(xml::Node::Text(pv.to_string()));
            x
        } else if let Some(a) = al {
            let mut x = El::new("wp:align");
            x.children.push(xml::Node::Text(align_text(a, horiz).to_owned()));
            x
        } else {
            let mut x = El::new("wp:posOffset");
            x.children.push(xml::Node::Text(off.to_string()));
            x
        };
        el.children = vec![xml::Node::El(child)];
    }
    fn rewrite_positions(el: &mut El, horiz: bool, rel: AnchorRel, off: i64, al: Option<PosAlign>, pct: Option<i64>) -> bool {
        let name = pos_name(horiz);
        let mut touched = false;
        for n in &mut el.children {
            let xml::Node::El(c) = n else { continue };
            if c.name == name {
                write_pos(c, rel, off, al, pct, horiz);
                touched = true;
            } else if matches!(c.name.as_str(), "mc:AlternateContent" | "mc:Choice" | "mc:Fallback") {
                touched |= rewrite_positions(c, horiz, rel, off, al, pct);
            }
        }
        touched
    }
    // Keep untouched source position XML byte for byte, including wp14 percentage choices and
    // mc:AlternateContent wrappers; rewrite only an axis whose position actually changed.
    let (hx, hy) = (a.pct_x, a.pct_y);
    if !find_pos(e, true).is_some_and(|c| pos_same(c, a.rel_x, a.x, a.align_x, hx, true)) {
        rewrite_positions(e, true, a.rel_x, a.x, a.align_x, hx);
    }
    if !find_pos(e, false).is_some_and(|c| pos_same(c, a.rel_y, a.y, a.align_y, hy, false)) {
        rewrite_positions(e, false, a.rel_y, a.y, a.align_y, hy);
    }
    for n in &mut e.children {
        let xml::Node::El(c) = n else { continue };
        if c.name.starts_with("wp:wrap") {
            let current = match c.name.as_str() {
                "wp:wrapNone" => Wrap::None,
                "wp:wrapTopAndBottom" => Wrap::TopBottom,
                "wp:wrapTight" => Wrap::Tight,
                "wp:wrapThrough" => Wrap::Through,
                _ => Wrap::Square,
            };
            if current != a.wrap {
                *c = wrap_el(a);
            }
        }
    }
}

/// Re-emits an imported drawing, with its blip relationship pointed at `rid` and its extent at
/// the current size.
/// An image's colour adjustments as blip effects.
fn blip_effects(a: &ImageAdjust) -> Vec<El> {
    let pct = |v: f32| ((v * 100_000.0).round() as i64).to_string();
    let mut out = Vec::new();
    if a.transparency > 1e-4 {
        let mut e = El::new("a:alphaModFix");
        e.attrs.push(("amt".into(), pct(1.0 - a.transparency)));
        out.push(e);
    }
    if let Some([d, l]) = a.duotone {
        let mut e = El::new("a:duotone");
        for c in [d, l] {
            let mut s = El::new("a:srgbClr");
            s.attrs.push(("val".into(), format!("{:06X}", c.0)));
            e.children.push(xml::Node::El(s));
        }
        out.push(e);
    } else if a.gray {
        out.push(El::new("a:grayscl"));
    }
    if a.bright.abs() > 1e-4 || a.contrast.abs() > 1e-4 {
        let mut e = El::new("a:lum");
        e.attrs.push(("bright".into(), pct(a.bright)));
        e.attrs.push(("contrast".into(), pct(a.contrast)));
        out.push(e);
    }
    out
}

/// The adjustments a saved blip carries, as far as telling them apart from an image's goes
/// (scheme colours in a duotone count as matching any duotone).
fn blip_matches(blip: &El, a: &ImageAdjust) -> bool {
    let pct = |e: &El, n: &str| e.int(n).unwrap_or(0) as f32 / 100_000.0;
    let near = |x: f32, y: f32| (x - y).abs() < 1e-3;
    let t = blip.child("a:alphaModFix").map_or(0.0, |m| 1.0 - m.int("amt").unwrap_or(100_000) as f32 / 100_000.0);
    let (b, c) = blip.child("a:lum").map_or((0.0, 0.0), |l| (pct(l, "bright"), pct(l, "contrast")));
    let duo = blip.child("a:duotone");
    let duo_ok = match (duo, a.duotone) {
        (None, None) => true,
        (Some(d), Some([x, y])) => {
            let v: Vec<Option<u32>> = d.elements().map(|e| (e.name == "a:srgbClr").then(|| e.attr("val").and_then(|v| u32::from_str_radix(v, 16).ok())).flatten()).collect();
            v.iter().all(|x| x.is_none()) || v == [Some(x.0), Some(y.0)]
        }
        _ => false,
    };
    near(t, a.transparency) && near(b, a.bright) && near(c, a.contrast) && blip.child("a:grayscl").is_some() == a.gray && duo_ok
}

/// An image's crop as `a:srcRect` (thousandths of a percent), if it has one.
fn src_rect(img: &Image) -> Option<El> {
    if !img.cropped() {
        return None;
    }
    let mut r = El::new("a:srcRect");
    for (n, v) in ["l", "t", "r", "b"].into_iter().zip(img.crop) {
        let v = (v * 100_000.0).round() as i64;
        if v != 0 {
            r.attrs.push((n.to_owned(), v.to_string()));
        }
    }
    Some(r)
}

fn patched_drawing(src: &str, img: &Image, rid: &str) -> String {
    let Ok(mut root) = xml::parse(format!("<x{}>{src}</x>", xml::all_ooxml_decls()).as_bytes()) else { return src.to_owned() };
    fn walk(e: &mut El, img: &Image, rid: &str, old: &mut Option<(i64, i64)>, in_xfrm: bool) {
        if e.name == "wp:anchor"
            && let Some(a) = &img.anchor
        {
            patch_anchor(e, a);
        }
        if e.name == "a:blip" {
            for (k, v) in &mut e.attrs {
                if k == "r:embed" {
                    *v = rid.to_owned();
                }
            }
            // Changed colour adjustments replace the saved ones (and Word 2010's image effects).
            if !blip_matches(e, &img.adjust) {
                e.children.retain(|n| !matches!(n, xml::Node::El(c) if matches!(c.name.as_str(), "a:alphaModFix" | "a:lum" | "a:grayscl" | "a:duotone")));
                for n in &mut e.children {
                    if let xml::Node::El(l) = n
                        && l.name == "a:extLst"
                    {
                        l.children.retain(|x| !matches!(x, xml::Node::El(x) if x.attr("uri") == Some("{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}")));
                    }
                }
                let at = e.children.iter().position(|n| matches!(n, xml::Node::El(c) if c.name == "a:extLst")).unwrap_or(e.children.len());
                for (i, fx) in blip_effects(&img.adjust).into_iter().enumerate() {
                    e.children.insert(at + i, xml::Node::El(fx));
                }
            }
        }
        if matches!(e.name.as_str(), "wp:inline" | "wp:anchor") {
            let sides = ["l", "t", "r", "b"];
            let old = e.child("wp:effectExtent");
            let have = sides.map(|k| old.and_then(|v| v.int(k)).unwrap_or(0));
            if have != img.effect {
                let mut effect = old.cloned().unwrap_or_else(|| El::new("wp:effectExtent"));
                for (k, v) in sides.into_iter().zip(img.effect) {
                    set_attr(&mut effect, k, v.to_string());
                }
                e.children.retain(|n| !matches!(n, xml::Node::El(c) if c.name == "wp:effectExtent"));
                if let Some(i) = e.children.iter().position(|n| matches!(n, xml::Node::El(c) if c.name == "wp:extent")) {
                    e.children.insert(i + 1, xml::Node::El(effect));
                }
            }
        }
        // Edit only the changed attributes, retaining offsets, extents
        // and the original spelling of untouched transform attributes.
        if e.name == "pic:spPr" {
            let old = e.child("a:xfrm");
            let rotate = old.and_then(|x| x.int("rot")).unwrap_or(0) as f32 / 60_000.0 != img.adjust.rot;
            let flips = [("flipH", img.adjust.flip_h), ("flipV", img.adjust.flip_v)].map(|(key, value)| {
                let was = matches!(old.and_then(|x| x.attr(key)), Some("1" | "true"));
                (key, value, value != was)
            });
            if rotate || flips.iter().any(|f| f.2) {
                if old.is_none() {
                    e.children.insert(0, xml::Node::El(El::new("a:xfrm")));
                }
                if let Some(xf) = e.children.iter_mut().find_map(|n| match n {
                    xml::Node::El(x) if x.name == "a:xfrm" => Some(x),
                    _ => None,
                }) {
                    if rotate {
                        set_attr(xf, "rot", ((img.adjust.rot * 60_000.0).round() as i64).to_string());
                    }
                    for (key, value, changed) in flips {
                        if changed { set_attr(xf, key, u8::from(value).to_string()); }
                    }
                }
            }
        }
        // The crop, after the blip.
        if e.name == "pic:blipFill" {
            e.children.retain(|n| !matches!(n, xml::Node::El(c) if c.name == "a:srcRect"));
            if let Some(r) = src_rect(img) {
                let at = e.children.iter().position(|n| matches!(n, xml::Node::El(c) if c.name == "a:blip")).map_or(0, |i| i + 1);
                e.children.insert(at, xml::Node::El(r));
            }
        }
        // VML: the picture's relationship and crop, and its size in the shape's style.
        if e.name == "v:imagedata" {
            for (k, v) in &mut e.attrs {
                if matches!(k.as_str(), "r:id" | "o:relid" | "r:pict") {
                    *v = rid.to_owned();
                }
            }
            e.attrs.retain(|(k, _)| !matches!(k.as_str(), "cropleft" | "croptop" | "cropright" | "cropbottom"));
            for (n, c) in ["cropleft", "croptop", "cropright", "cropbottom"].into_iter().zip(img.crop) {
                if c.abs() > 1e-4 {
                    e.attrs.push((n.to_owned(), format!("{}f", (c * 65536.0).round() as i64)));
                }
            }
        }
        if matches!(e.name.as_str(), "v:shape" | "v:rect") {
            for (k, v) in &mut e.attrs {
                if k != "style" {
                    continue;
                }
                let pt = |emu: i64| format!("{:.2}pt", emu as f64 / 12_700.0);
                let mut parts: Vec<String> = Vec::new();
                for kv in v.split(';') {
                    match kv.split_once(':').map(|(a, _)| a.trim().to_ascii_lowercase()) {
                        Some(n) if n == "width" => {
                            let cur = kv.split_once(':').and_then(|(_, x)| units::parse_length_twips(x)).map(units::twips_to_emu);
                            if cur.is_some_and(|c| (c - img.cx).abs() > 12_700) { parts.push(format!("width:{}", pt(img.cx))) } else { parts.push(kv.to_owned()) }
                        }
                        Some(n) if n == "height" => {
                            let cur = kv.split_once(':').and_then(|(_, x)| units::parse_length_twips(x)).map(units::twips_to_emu);
                            if cur.is_some_and(|c| (c - img.cy).abs() > 12_700) { parts.push(format!("height:{}", pt(img.cy))) } else { parts.push(kv.to_owned()) }
                        }
                        _ => parts.push(kv.to_owned()),
                    }
                }
                *v = parts.join(";");
            }
        }
        if e.name == "wp:extent" {
            let (cx, cy) = (img.cx, img.cy);
            *old = Some((cx, cy));
            for (k, v) in &mut e.attrs {
                if k == "cx" {
                    *v = cx.to_string();
                }
                if k == "cy" {
                    *v = cy.to_string();
                }
            }
        }
        if e.name == "a:ext" && in_xfrm {
            let (xw, xh) = img.xfrm_size();
            for (k, v) in &mut e.attrs {
                if k == "cx" {
                    *v = xw.to_string();
                }
                if k == "cy" {
                    *v = xh.to_string();
                }
            }
        }
        let child_xfrm = e.name == "a:xfrm";
        for n in &mut e.children {
            if let xml::Node::El(c) = n {
                walk(c, img, rid, old, in_xfrm || child_xfrm);
            }
        }
    }
    let mut old = None;
    walk(&mut root, img, rid, &mut old, false);
    let mut s = String::new();
    for e in root.elements() {
        e.write_to(&mut s);
    }
    s
}

/// The link of a run, and how it was written if that isn't the usual way.
fn link_of(c: &CharProps) -> Option<(&Arc<str>, Option<&LinkForm>)> {
    let target = c.link.as_ref()?;
    Some((target, c.link_source.as_deref().filter(|s| s.target == *target).map(|s| &s.form)))
}

/// The `w:rsid…` attributes; `own` is the one only a paragraph or row has.
fn session_attributes(s: Sessions, own: &str) -> String {
    let mut out = String::new();
    for (name, id) in ["R", "RPr", "Del", own, "P"].into_iter().zip(s.ids()) {
        if id != 0 {
            write!(out, " w:rsid{name}=\"{id:08X}\"").ok();
        }
    }
    out
}

fn run_start(s: Sessions) -> String {
    if s == Sessions::default() { "<w:r>".into() } else { format!("<w:r{}>", session_attributes(s, "")) }
}

/// The marked field starts and ends in `blocks` whose other end is gone.
fn loose_fields(blocks: &[Block], open: &mut Vec<*const Marker>, loose: &mut HashSet<*const Marker>) {
    for b in blocks {
        match b {
            Block::Para(p) => {
                let mut markers: Vec<&Marker> = p.markers.iter().filter(|m| m.is_field_edge()).collect();
                markers.sort_by_key(|m| m.at);
                for m in markers {
                    if matches!(m.kind, MarkerKind::FieldStart(_)) {
                        open.push(m);
                    } else if open.pop().is_none() {
                        loose.insert(m);
                    }
                }
            }
            Block::Table(t) => {
                for c in t.rows.iter().flat_map(|r| &r.cells) {
                    loose_fields(&c.blocks, open, loose);
                }
            }
        }
    }
}

/// A field of a paragraph written as it was, by the index of its object.
struct Whole<'a> {
    source: &'a WholeField,
    /// Its formatting, if that has changed.
    restyled: Option<Arc<CharProps>>,
    object: usize,
    /// Its start in the text, with the objects it holds, and its own.
    from: usize,
    at: usize,
}

/// Whether `a` and `b` are in the same link and tracked change.
fn same_place(a: &CharProps, b: &CharProps) -> bool {
    (&a.link, &a.rev) == (&b.link, &b.rev)
}

/// The field `xml` with what differs between the formatting `from` and `to` changed in each run.
fn restyled(xml: &str, from: &CharProps, to: &CharProps) -> String {
    let parse = |xml: &str| xml::parse(format!("<w:p{}>{xml}</w:p>", xml::all_ooxml_decls()).as_bytes()).ok();
    let listed = |c: &CharProps| parse(&rpr_xml(&CharProps { link: None, link_source: None, rev: None, ..c.clone() })).and_then(|p| p.elements().next().cloned()).unwrap_or_else(|| El::new("w:rPr"));
    let (from, to) = (listed(from), listed(to));
    let text = |e: Option<&El>| e.map(El::to_xml);
    let changed: Vec<&str> = from.elements().chain(to.elements()).map(|e| e.name.as_str()).filter(|n| text(from.child(n)) != text(to.child(n))).collect();
    fn change(e: &mut El, changed: &[&str], to: &El) {
        for e in e.children.iter_mut().filter_map(|n| if let Node::El(e) = n { Some(e) } else { None }) {
            if e.name != "w:r" {
                change(e, changed, to);
                continue;
            }
            let has = matches!(e.children.iter().find(|n| matches!(n, Node::El(_))), Some(Node::El(first)) if first.name == "w:rPr");
            if !has {
                e.children.insert(0, Node::El(El::new("w:rPr")));
            }
            let Some(Node::El(own)) = e.children.iter_mut().find(|n| matches!(n, Node::El(_))) else { continue };
            own.children.retain(|n| !matches!(n, Node::El(p) if changed.contains(&p.name.as_str())));
            own.children.extend(to.elements().filter(|p| changed.contains(&p.name.as_str())).cloned().map(Node::El));
            own.children.sort_by_key(|n| if let Node::El(p) = n { super::validate::rpr_rank(&p.name).unwrap_or(usize::MAX) } else { 0 });
        }
    }
    let Some(mut field) = parse(xml) else { return xml.into() };
    change(&mut field, &changed, &to);
    field.elements().map(El::to_xml).collect()
}

/// The fields of `p` that can be written as they were, and which of `markers` they hold.
fn whole_fields<'a>(doc: &'a Document, p: &Paragraph, markers: &[&Marker]) -> (Vec<Whole<'a>>, HashSet<usize>) {
    let (mut fields, mut held) = (Vec::new(), HashSet::new());
    let sources = &doc.preserved.field_sources;
    if sources.is_empty() || !p.objects.iter().any(|o| matches!(o, Inline::Field(_))) {
        return (fields, held);
    }
    let places: Vec<usize> = p.text.match_indices(OBJ).map(|m| m.0).collect();
    for (object, (o, &at)) in p.objects.iter().zip(&places).enumerate() {
        let Inline::Field(f) = o else { continue };
        let Ok(i) = sources.binary_search_by_key(&f.instr.as_ptr(), |s| s.instr.as_ptr()) else { continue };
        let Some(source) = sources[i].whole.as_deref() else { continue };
        let props = |at: usize| p.run_at(at, false).map(|i| &p.runs[i].props);
        let n = source.objects.len();
        let (Some(first), Some(from)) = (object.checked_sub(n), at.checked_sub(n * OBJ.len_utf8())) else { continue };
        let kept = source.objects.iter().enumerate().all(|(i, (o, c))| places[first + i] == from + i * OBJ.len_utf8() && p.objects[first + i] == *o && props(places[first + i]).is_some_and(|p| same_place(p, c)));
        // (How one looks that shows nothing makes no difference.)
        let shows = !f.instr.split_whitespace().next().is_some_and(|c| ["SET", "ASK", "TC", "XE", "TA", "RD", "PRIVATE", "PRINT"].iter().any(|h| c.eq_ignore_ascii_case(h)));
        let Some(own_props) = props(at).filter(|c| *f == source.field && kept && same_place(c, &source.props)) else { continue };
        let restyled = (shows && *own_props != source.props).then(|| own_props.clone());
        let mut own = Vec::new();
        for m in &source.markers {
            let found = (0..markers.len()).find(|i| markers[*i].at as usize == from + m.at as usize && markers[*i].kind == m.kind && !own.contains(i) && !held.contains(i));
            own.extend(found);
        }
        if own.len() == source.markers.len() {
            held.extend(own);
            fields.push(Whole { source, restyled, object, from, at });
        }
    }
    (fields, held)
}

fn write_para(ctx: &mut Ctx, p: &Paragraph, media_prefix: &str, top: bool, out: &mut String) {
    // Word represents drop caps as a 1-char framed paragraph (`w:framePr w:dropCap`) immediately
    // followed by the body paragraph. Split single-paragraph Quire drop caps into that canonical
    // 2-paragraph OOXML so Microsoft Word, LibreOffice, and Quire all render them identically.
    if top
        && let Some(dc) = p.props.drop_cap
        && let Some(ch) = p.text.chars().next()
        && !ch.is_whitespace()
        && ch != OBJ
        && p.text.len() > ch.len_utf8()
    {
        let n = ch.len_utf8();
        let cap_props = p.props_at(n);
        let mut cap_p = Paragraph::new(&p.text[..n], cap_props.clone());
        cap_p.props.style = p.props.style.clone();
        cap_p.props.drop_cap = Some(dc);
        cap_p.mark = cap_props;
        write_para(ctx, &cap_p, media_prefix, false, out);

        let mut rest_p = p.clone();
        rest_p.props.drop_cap = None;
        rest_p.remove_range(0, n);
        write_para(ctx, &rest_p, media_prefix, top, out);
        return;
    }
    write!(out, "<w:p{}>", session_attributes(p.sessions, "RDefault")).ok();
    let sect = if top { p.section.as_deref() } else { None };
    let ppr = ppr_xml(ctx, &p.props, Some(&p.mark), sect);
    out.push_str(&ppr);
    // Split points: run boundaries, object positions and markers.
    let mut cuts: Vec<usize> = vec![0, p.text.len()];
    for i in 0..p.runs.len() {
        cuts.push(p.run_range(i).end);
    }
    for m in &p.markers {
        cuts.push((m.at as usize).min(p.text.len()));
    }
    let mut obj_index = 0usize;
    let mut marker_i = 0usize;
    let mut markers: Vec<&Marker> = p.markers.iter().collect();
    markers.sort_by_key(|m| m.at);
    let (whole, held) = whole_fields(ctx.doc, p, &markers);
    cuts.extend(whole.iter().flat_map(|w| [w.from, w.at, w.at + OBJ.len_utf8()]));
    cuts.sort_unstable();
    cuts.dedup();
    let whole_at = |a: usize| whole.iter().find(|w| (w.from..=w.at).contains(&a));
    let around = |a: usize| whole_at(a).map(|w| &w.source.around).or_else(|| p.run_at(a, false).map(|i| &p.runs[i].props));
    // Where the link at `a` ends.
    let link_end = |a: usize| {
        let link = around(a).and_then(|c| link_of(c));
        cuts.iter().copied().filter(|c| *c > a).find(|&c| c >= p.text.len() || around(c).and_then(|c| link_of(c)) != link).unwrap_or(a)
    };
    // Validate inline wrapper markers (`WrapOpen`/`WrapClose`) so only properly nested pairs emit.
    // So do `w:fldSimple`s, which are else written as runs.
    let mut valid_wrap = vec![false; markers.len()];
    // The start of each field that ends here, or its end.
    let mut other_edge: HashMap<usize, usize> = HashMap::new();
    {
        let mut open_fields = Vec::new();
        for (idx, m) in markers.iter().enumerate() {
            match m.kind {
                MarkerKind::FieldStart(_) => open_fields.push(idx),
                MarkerKind::FieldEnd(_) => {
                    if let Some(start) = open_fields.pop() {
                        other_edge.extend([(start, idx), (idx, start)]);
                    }
                }
                _ => {}
            }
        }
        let simple = |m: &Marker| m.field_edge().is_some_and(|e| e.xml.contains("w:fldSimple"));
        let mut stack: Vec<(Option<u32>, usize)> = Vec::new();
        for (idx, m) in markers.iter().enumerate() {
            match &m.kind {
                MarkerKind::FieldStart(_) if simple(m) && other_edge.contains_key(&idx) => stack.push((None, idx)),
                MarkerKind::FieldEnd(_) if simple(m) => {
                    if let Some(&open) = other_edge.get(&idx)
                        && let Some(pos) = stack.iter().rposition(|s| s.1 == open)
                    {
                        if pos + 1 == stack.len() {
                            (valid_wrap[open], valid_wrap[idx]) = (true, true);
                        }
                        stack.truncate(pos);
                    }
                }
                MarkerKind::WrapOpen { id, .. } => stack.push((Some(*id), idx)),
                MarkerKind::WrapClose { id, .. } => {
                    if let Some(pos) = stack.iter().rposition(|&(sid, _)| sid == Some(*id)) {
                        let (_, open_idx) = stack[pos];
                        if pos + 1 == stack.len() {
                            stack.pop();
                            valid_wrap[open_idx] = true;
                            valid_wrap[idx] = true;
                        } else {
                            // Crossed boundary after an edit; drop enclosing unclosed opens up to `pos`.
                            stack.truncate(pos);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut open_link: Option<(&Arc<str>, Option<&LinkForm>)> = None;
    let close_link = |open: &mut Option<(&Arc<str>, Option<&LinkForm>)>, out: &mut String| {
        match open.take() {
            Some((_, Some(LinkForm::Field(_)))) => out.push_str(r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#),
            Some(_) => out.push_str("</w:hyperlink>"),
            None => {}
        }
    };
    // Tracked changes wrap their runs in w:ins / w:del (inside any hyperlink).
    let mut open_rev: Option<Arc<Revision>> = None;
    let close_rev = |open: &mut Option<Arc<Revision>>, out: &mut String| {
        if let Some(r) = open.take() {
            out.push_str(if r.kind == RevKind::Insert { "</w:ins>" } else { "</w:del>" });
            IN_DEL.with(|d| d.set(false));
        }
    };
    let emit_marker = |idx: usize, m: &Marker, valid_wrap: &[bool], out: &mut String| {
        match &m.kind {
            MarkerKind::BookmarkStart { id, name } => {
                write!(out, "<w:bookmarkStart w:id=\"{id}\" w:name=\"{}\"/>", escape(name)).ok();
            }
            MarkerKind::BookmarkEnd { id } => {
                write!(out, "<w:bookmarkEnd w:id=\"{id}\"/>").ok();
            }
            MarkerKind::CommentStart(id) => {
                write!(out, "<w:commentRangeStart w:id=\"{id}\"/>").ok();
            }
            MarkerKind::CommentEnd(id) => {
                write!(out, "<w:commentRangeEnd w:id=\"{id}\"/>").ok();
                if !COMMENT_REFS.with_borrow(|r| r.contains(id)) {
                    write!(out, "<w:r><w:commentReference w:id=\"{id}\"/></w:r>").ok();
                }
            }
            MarkerKind::WrapOpen { xml, .. } | MarkerKind::WrapClose { xml, .. } => {
                if valid_wrap[idx] {
                    out.push_str(xml);
                }
            }
            MarkerKind::Raw(xml) => {
                out.push_str(xml);
            }
            MarkerKind::Cut => {}
            MarkerKind::FieldStart(edge) | MarkerKind::FieldEnd(edge) => {
                if LOOSE_FIELDS.with_borrow(|l| l.contains(&std::ptr::from_ref(m))) {
                    return;
                }
                let xml = match (&m.kind, edge.xml.strip_prefix("<w:fldSimple")) {
                    _ if valid_wrap[idx] => edge.xml.as_ref().into(),
                    (MarkerKind::FieldStart(_), Some(tag)) => {
                        let value = |name: &str| tag.split_once(&format!(" {name}=\"")).and_then(|(_, v)| v.split_once('"')).map(|v| v.0);
                        let locked = matches!(value("w:fldLock"), Some("1" | "true" | "on"));
                        std::borrow::Cow::from(super::read::field_head(value("w:instr").unwrap_or(""), locked))
                    }
                    (MarkerKind::FieldEnd(_), _) if edge.xml.starts_with("</") => super::read::FIELD_END.into(),
                    _ => edge.xml.as_ref().into(),
                };
                match &edge.rev {
                    Some(r) if r.kind == RevKind::Insert => write!(out, "<w:ins{}>{xml}</w:ins>", rev_attrs(r)).ok(),
                    Some(r) => write!(out, "<w:del{}>{}</w:del>", rev_attrs(r), xml.replace("w:instrText", "w:delInstrText")).ok(),
                    None => write!(out, "{xml}").ok(),
                };
            }
        }
    };
    // Those written with the link they're in still open.
    let mut in_link: HashSet<usize> = HashSet::new();
    let mut put_markers = |a: usize, more: bool, open_link: &mut Option<_>, open_rev: &mut Option<Arc<Revision>>, out: &mut String| {
        let to = marker_i + markers[marker_i..].partition_point(|m| m.at as usize <= a);
        // A field in a link ends there too.
        let ends = (marker_i..to).rfind(|i| matches!(markers[*i].kind, MarkerKind::FieldEnd(_)) && other_edge.get(i).is_some_and(|s| in_link.contains(s)));
        for i in marker_i..to {
            let m = markers[i];
            if held.contains(&i) || m.kind == MarkerKind::Cut {
                continue;
            }
            close_rev(open_rev, out);
            // A link may have bookmarks, comments and whole fields inside.
            let goes_on = || more && *open_link == around(a).and_then(|c| link_of(c));
            let inside = open_link.is_some() && (ends.is_some_and(|e| i <= e) || goes_on());
            let parts = || match &m.kind {
                MarkerKind::WrapOpen { .. } | MarkerKind::WrapClose { .. } | MarkerKind::Raw(_) => true,
                MarkerKind::FieldStart(_) => other_edge.get(&i).is_none_or(|e| markers[*e].at as usize > link_end(a)),
                MarkerKind::FieldEnd(_) => other_edge.get(&i).is_none_or(|s| !in_link.contains(s)),
                _ => false,
            };
            if !inside || parts() {
                close_link(open_link, out);
                in_link.clear();
            } else if matches!(m.kind, MarkerKind::FieldStart(_)) {
                in_link.insert(i);
            }
            emit_marker(i, m, &valid_wrap, out);
        }
        marker_i = to;
    };
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        // Markers at `a`.
        put_markers(a, a < b, &mut open_link, &mut open_rev, out);
        if a >= b {
            continue;
        }
        let ri = p.run_at(a, false).unwrap_or(0);
        let field = whole_at(a);
        if field.is_some_and(|w| a < w.at) {
            obj_index += p.text[a..b].matches(OBJ).count();
            continue;
        }
        let props = around(a).cloned().unwrap_or_default();
        let sessions = p.runs.get(ri).map(|r| r.sessions).unwrap_or_default();
        // Hyperlink and tracked-change wrapping.
        let link = around(a).and_then(|c| link_of(c));
        if link != open_link || props.rev != open_rev {
            close_rev(&mut open_rev, out);
        }
        if link != open_link {
            close_link(&mut open_link, out);
            match link {
                Some((_, Some(LinkForm::Field(head)))) => out.push_str(head),
                Some((url, form)) => {
                    let (target, attributes) = match form {
                        Some(LinkForm::Element(t, a)) => (t.as_deref(), &**a),
                        _ => (None, r#" w:history="1""#),
                    };
                    if target.is_none()
                        && let Some(anchor) = url.strip_prefix('#')
                    {
                        write!(out, "<w:hyperlink w:anchor=\"{}\"{attributes}>", escape(anchor)).ok();
                    } else {
                        let rid = ctx.add_rel(REL_HYPERLINK, target.unwrap_or(url), true);
                        write!(out, "<w:hyperlink r:id=\"{rid}\"{attributes}>").ok();
                    }
                }
                None => {}
            }
            open_link = link;
        }
        if props.rev != open_rev
            && let Some(r) = &props.rev
        {
            let tag = if r.kind == RevKind::Insert { "w:ins" } else { "w:del" };
            write!(out, "<{tag}{}>", rev_attrs(r)).ok();
            IN_DEL.with(|d| d.set(r.kind == RevKind::Delete));
            open_rev = Some(r.clone());
        }
        if let Some(w) = field {
            debug_assert_eq!(obj_index, w.object);
            match &w.restyled {
                Some(props) => out.push_str(&restyled(&w.source.xml, &w.source.props, props)),
                None => out.push_str(&w.source.xml),
            }
            obj_index += 1;
            continue;
        }
        let mut run_props = (*props).clone();
        run_props.link = None;
        run_props.link_source = None;
        run_props.rev = None;
        let run = run_start(sessions) + &rpr_xml(&run_props);
        // Text and objects within a..b.
        let seg = &p.text[a..b];
        let mut last = 0;
        for (i, ch) in seg.char_indices() {
            if ch != OBJ {
                continue;
            }
            write_text_run(&run, &seg[last..i], &props, out);
            last = i + ch.len_utf8();
            let Some(obj) = p.objects.get(obj_index) else { continue };
            obj_index += 1;
            match obj {
                // A picture whose part was missing in the source keeps its original XML.
                Inline::Image(img) if img.media.is_empty() => {
                    if let Some(src) = &img.source_xml {
                        write!(out, "{run}{src}</w:r>").ok();
                    }
                }
                Inline::Image(img) => {
                    // OLE print previews are display-only; retain the original VML relationship.
                    let media = img.media.strip_prefix(OLE_PRINT_PREFIX).and_then(|s| s.rsplit('/').next()).unwrap_or(&img.media);
                    let rid = ctx.media_rid(media, media_prefix);
                    ctx.drawing_id += 1;
                    let xml = match &img.source_xml {
                        Some(src) => patched_drawing(src, img, &rid),
                        None => new_drawing_xml(img, &rid, ctx.drawing_id),
                    };
                    write!(out, "{run}{xml}</w:r>").ok();
                }
                Inline::Field(f) => {
                    let code_tag = code_tag();
                    let sources = &ctx.doc.preserved.field_sources;
                    let source = sources.binary_search_by_key(&f.instr.as_ptr(), |s| s.instr.as_ptr()).ok().map(|i| &sources[i]);
                    let separated = source.is_none_or(|s| s.separated) || !f.result.is_empty();
                    if let Some(head) = source.and_then(|s| s.head.as_deref()) {
                        out.push_str(&head.replace("w:instrText", code_tag));
                    } else {
                        let lock = if source.is_some_and(|s| s.locked) { " w:fldLock=\"1\"" } else { "" };
                        match &f.form {
                            Some(form) => write!(out, "{run}<w:fldChar w:fldCharType=\"begin\"{lock}>{form}</w:fldChar></w:r>").ok(),
                            None => write!(out, "{run}<w:fldChar w:fldCharType=\"begin\"{lock}/></w:r>").ok(),
                        };
                        let (before, after) = source.map_or((" ", " "), |s| {
                            let raw = &*s.written;
                            (&raw[..raw.len() - raw.trim_start().len()], &raw[raw.trim_end().len()..])
                        });
                        write!(out, "{run}<{code_tag} xml:space=\"preserve\">{before}{}{after}</{code_tag}></w:r>", escape(&f.instr)).ok();
                        if separated {
                            write!(out, "{run}<w:fldChar w:fldCharType=\"separate\"/></w:r>").ok();
                        }
                    }
                    if separated {
                        write_text_run(&run, &f.result, &CharProps::default(), out);
                    }
                    write!(out, "{run}<w:fldChar w:fldCharType=\"end\"/></w:r>").ok();
                }
                Inline::FootnoteRef(id) => {
                    if ctx.in_note {
                        write!(out, "{run}<w:footnoteRef/></w:r>").ok();
                    } else if let Some(mark) = ctx.doc.footnotes.iter().find(|n| n.id == *id).and_then(|n| n.mark.clone()) {
                        // A custom mark stands in for the number, in the reference's own run.
                        let mut marked = String::new();
                        write_text_run(&run, &mark, &CharProps { clear: None, ..(*props).clone() }, &mut marked);
                        let reference = format!("{run}<w:footnoteReference w:customMarkFollows=\"1\" w:id=\"{id}\"/>");
                        if marked.is_empty() {
                            write!(out, "{reference}</w:r>").ok();
                        } else {
                            out.push_str(&marked.replacen(&run, &reference, 1));
                        }
                    } else {
                        write!(out, "{run}<w:footnoteReference w:id=\"{id}\"/></w:r>").ok();
                    }
                }
                Inline::EndnoteRef(id) => {
                    if ctx.in_note {
                        write!(out, "{run}<w:endnoteRef/></w:r>").ok();
                    } else {
                        write!(out, "{run}<w:endnoteReference w:id=\"{id}\"/></w:r>").ok();
                    }
                }
                Inline::CommentRef(id) => {
                    write!(out, "{run}<w:commentReference w:id=\"{id}\"/></w:r>").ok();
                }
                Inline::Shape(sh) if sh.source_xml.contains(MEDIA_PLACEHOLDER) => {
                    let mut x = sh.source_xml.to_string();
                    while let Some(i) = x.find(MEDIA_PLACEHOLDER) {
                        let name_at = i + MEDIA_PLACEHOLDER.len();
                        let Some(end) = x[name_at..].find('"') else { break };
                        let name = x[name_at..name_at + end].to_owned();
                        let rid = ctx.media_rid(&name, media_prefix);
                        x.replace_range(i..name_at + end, &rid);
                    }
                    write!(out, "{run}{x}</w:r>").ok();
                }
                Inline::Shape(sh) => {
                    write!(out, "{run}{}</w:r>", sh.source_xml).ok();
                }
                Inline::Eq(eq) => {
                    let code_tag = code_tag();
                    write!(out, "{run}<w:fldChar w:fldCharType=\"begin\"/></w:r>").ok();
                    for (i, part) in eq.code.runs.iter().enumerate() {
                        let text = escape(&eq.code.text[eq.code.run_range(i)]);
                        write!(out, "<w:r>{}<{code_tag} xml:space=\"preserve\">{text}</{code_tag}></w:r>", rpr_xml(&part.props)).ok();
                    }
                    write!(out, "{run}<w:fldChar w:fldCharType=\"end\"/></w:r>").ok();
                }
                Inline::Ruby(r) => {
                    write!(out, "{run}{}</w:r>", r.source_xml).ok();
                }
                Inline::Opaque(x) => {
                    if x.starts_with("<m:") {
                        close_link(&mut open_link, out);
                        out.push_str(x);
                    } else {
                        write!(out, "{run}{x}</w:r>").ok();
                    }
                }
            }
        }
        write_text_run(&run, &seg[last..], &props, out);
    }
    put_markers(usize::MAX, false, &mut open_link, &mut open_rev, out);
    close_rev(&mut open_rev, out);
    close_link(&mut open_link, out);
    out.push_str("</w:p>");
}

/// `w:pPr` and `w:rPr` of a style.
pub(super) fn style_props_xml(para: &ParaProps, chars: &CharProps) -> String {
    let mut dummy = Ctx { doc: &Document::default(), rels: Vec::new(), next_rel: 0, media_rids: BTreeMap::new(), used_media: HashSet::new(), hf_rids: Vec::new(), drawing_id: 900_000, in_note: false };
    ppr_xml(&mut dummy, para, None, None) + &rpr_xml(chars)
}

fn style_xml(s: &Style) -> String {
    if !s.dirty
        && let Some(x) = &s.source_xml
    {
        return x.to_string();
    }
    let ty = match s.kind {
        StyleKind::Paragraph => "paragraph",
        StyleKind::Character => "character",
        StyleKind::Table => "table",
        StyleKind::Numbering => "numbering",
    };
    let mut out = format!("<w:style w:type=\"{ty}\"{} w:styleId=\"{}\">", if s.is_default { " w:default=\"1\"" } else { "" }, escape(&s.id));
    write!(out, "<w:name w:val=\"{}\"/>", escape(&s.name)).ok();
    if let Some(b) = &s.based_on {
        write!(out, "<w:basedOn w:val=\"{}\"/>", escape(b)).ok();
    }
    if let Some(n) = &s.next {
        write!(out, "<w:next w:val=\"{}\"/>", escape(n)).ok();
    }
    if let Some(l) = &s.link {
        write!(out, "<w:link w:val=\"{}\"/>", escape(l)).ok();
    }
    if let Some(u) = s.ui_priority {
        write!(out, "<w:uiPriority w:val=\"{u}\"/>").ok();
    }
    if s.hidden {
        out.push_str("<w:semiHidden/>");
    }
    if s.q_format {
        out.push_str("<w:qFormat/>");
    }
    out.push_str(&style_props_xml(&s.para, &s.chars));
    if let Some(t) = &s.table {
        out.push_str(&tblpr_xml(t));
    }
    out.push_str("</w:style>");
    out
}

fn styles_xml(doc: &Document) -> String {
    let st = &doc.styles;
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\"{}>", extra_decls(&["w", "r"]));
    match (&st.defaults_xml, st.defaults_dirty) {
        (Some(x), false) => out.push_str(x),
        _ => {
            out.push_str("<w:docDefaults><w:rPrDefault>");
            out.push_str(&rpr_xml(&st.default_chars));
            out.push_str("</w:rPrDefault><w:pPrDefault>");
            let mut dummy = Ctx { doc, rels: Vec::new(), next_rel: 0, media_rids: BTreeMap::new(), used_media: HashSet::new(), hf_rids: Vec::new(), drawing_id: 900_000, in_note: false };
            out.push_str(&ppr_xml(&mut dummy, &st.default_para, None, None));
            out.push_str("</w:pPrDefault></w:docDefaults>");
        }
    }
    if let Some(ls) = &doc.preserved.latent_styles {
        out.push_str(ls);
    }
    for s in &st.styles {
        out.push_str(&style_xml(s));
    }
    out.push_str("</w:styles>");
    out
}

fn level_xml(l: &Level) -> String {
    if let Some(x) = &l.source_xml {
        return x.to_string();
    }
    let mut out = format!("<w:lvl w:ilvl=\"{}\">", l.ilvl);
    write!(out, "<w:start w:val=\"{}\"/><w:numFmt w:val=\"{}\"/>", l.start, l.format.as_ooxml()).ok();
    if let Some(r) = l.restart {
        write!(out, "<w:lvlRestart w:val=\"{r}\"/>").ok();
    }
    if let Some(ps) = &l.p_style {
        write!(out, "<w:pStyle w:val=\"{}\"/>", escape(ps)).ok();
    }
    if l.is_legal {
        out.push_str("<w:isLgl/>");
    }
    match l.suffix {
        Suffix::Tab => {}
        Suffix::Space => out.push_str("<w:suff w:val=\"space\"/>"),
        Suffix::Nothing => out.push_str("<w:suff w:val=\"nothing\"/>"),
    }
    // A symbol-font bullet goes back out in its own font and code points.
    let (text, chars) = match &l.symbol {
        Some((font, raw)) if !font.is_empty() => (raw.clone(), CharProps { fonts: Fonts::all(font), ..l.chars.clone() }),
        Some((_, raw)) => (raw.clone(), l.chars.clone()),
        None => (l.text.clone(), l.chars.clone()),
    };
    let picture = l.picture.as_ref().map_or(String::new(), |p| format!("<w:lvlPicBulletId w:val=\"{}\"/>", p.id));
    write!(out, "<w:lvlText w:val=\"{}\"/>{picture}<w:lvlJc w:val=\"{}\"/>", escape(&text), l.align.as_ooxml().replace("both", "left")).ok();
    let mut dummy = Ctx { doc: &Document::default(), rels: Vec::new(), next_rel: 0, media_rids: BTreeMap::new(), used_media: HashSet::new(), hf_rids: Vec::new(), drawing_id: 900_000, in_note: false };
    out.push_str(&ppr_xml(&mut dummy, &l.para, None, None));
    out.push_str(&rpr_xml(&chars));
    out.push_str("</w:lvl>");
    out
}

/// The picture bullets of lists that have none kept from the file.
fn picture_bullets_xml(ctx: &mut Ctx, n: &Numbering) -> String {
    let own = n.abstracts.iter().flat_map(|a| &a.levels);
    let changed = n.nums.iter().flat_map(|n| &n.overrides).filter_map(|o| o.level.as_ref());
    let mut bullets: Vec<&PictureBullet> = own.chain(changed).filter(|l| l.source_xml.is_none()).filter_map(|l| l.picture.as_ref()).collect();
    bullets.sort_by_key(|b| b.id);
    bullets.dedup_by_key(|b| b.id);
    let mut out = String::new();
    for b in bullets {
        if n.extra_xml.as_ref().is_some_and(|x| x.contains(&format!("w:numPicBulletId=\"{}\"", b.id))) {
            continue;
        }
        write!(out, "<w:numPicBullet w:numPicBulletId=\"{}\"><w:pict>", b.id).ok();
        let size = b.media.as_ref().and_then(|name| ctx.doc.media.iter().find(|m| m.name == *name)).map(|m| crate::metafile::natural_size(&m.data).map_or(10.0, |s| s.1));
        if let (Some(name), Some(size)) = (&b.media, size) {
            let rid = ctx.media_rid(name, "");
            write!(out, "<v:shape style=\"width:{}pt;height:{}pt\" o:bullet=\"t\"><v:imagedata r:id=\"{rid}\" o:title=\"\"/></v:shape>", b.scale[0] * size, b.scale[1] * size).ok();
        } else {
            out.push_str("<v:shape style=\"width:9pt;height:9pt\" o:bullet=\"t\"/>");
        }
        out.push_str("</w:pict></w:numPicBullet>");
    }
    out
}

fn numbering_xml(n: &Numbering, bullets: &str) -> String {
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\"{}>", extra_decls(&["w", "r"]));
    // ECMA-376 CT_Numbering sequence: numPicBullet*, abstractNum*, num*, numIdMacAtCleanup?.
    let mut leading_extra = String::new();
    let mut trailing_extra = String::new();
    if let Some(x) = &n.extra_xml {
        let wrapped = format!(
            "<x xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\"{}>{x}</x>",
            extra_decls(&["w", "r"])
        );
        if let Ok(root) = xml::parse(wrapped.as_bytes()) {
            for e in root.elements() {
                if e.name == "w:numPicBullet" {
                    e.write_to(&mut leading_extra);
                } else {
                    e.write_to(&mut trailing_extra);
                }
            }
        } else {
            leading_extra.push_str(x);
        }
    }
    out.push_str(&leading_extra);
    out.push_str(bullets);
    for a in &n.abstracts {
        if let Some(x) = &a.source_xml {
            out.push_str(x);
            continue;
        }
        write!(out, "<w:abstractNum w:abstractNumId=\"{}\">", a.id).ok();
        if let Some(m) = &a.multi_level_type {
            write!(out, "<w:multiLevelType w:val=\"{}\"/>", escape(m)).ok();
        }
        if let Some(sl) = &a.style_link {
            write!(out, "<w:styleLink w:val=\"{}\"/>", escape(sl)).ok();
        }
        if let Some(nsl) = &a.num_style_link {
            write!(out, "<w:numStyleLink w:val=\"{}\"/>", escape(nsl)).ok();
        }
        for l in &a.levels {
            out.push_str(&level_xml(l));
        }
        out.push_str("</w:abstractNum>");
    }
    for num in &n.nums {
        write!(out, "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{}\"/>", num.id, num.abstract_id).ok();
        for o in &num.overrides {
            write!(out, "<w:lvlOverride w:ilvl=\"{}\">", o.ilvl).ok();
            if let Some(s) = o.start {
                write!(out, "<w:startOverride w:val=\"{s}\"/>").ok();
            }
            if let Some(l) = &o.level {
                out.push_str(&level_xml(l));
            }
            out.push_str("</w:lvlOverride>");
        }
        out.push_str("</w:num>");
    }
    out.push_str(&trailing_extra);
    out.push_str("</w:numbering>");
    out
}

/// Namespace declarations for every canonical prefix except `skip`.
fn extra_decls(skip: &[&str]) -> String {
    let mut s = xml::all_ooxml_decls();
    for p in skip {
        if let Some(u) = xml::ns_uri(p) {
            s = s.replace(&format!(" xmlns:{p}=\"{u}\""), "");
        }
    }
    s
}

/// The `<w:document …>` start tag: the source's (keeping `mc:Ignorable` and its namespaces)
/// with any canonical prefix it lacks added.
fn document_root(doc: &Document) -> String {
    let base = doc.preserved.document_root.as_deref().filter(|r| r.starts_with('<') && r.ends_with('>'));
    match base {
        Some(r) => {
            let mut tag = r.trim_end_matches("/>").trim_end_matches('>').to_owned();
            // Normalize the root's own prefix to w:.
            if !tag.starts_with("<w:document") {
                tag = format!("<w:document xmlns:w=\"{W_NS}\"{}", &tag[tag.find(' ').unwrap_or(tag.len())..]);
            }
            for (p, u) in xml::NAMESPACES {
                if u.starts_with("urn:oasis") || u.starts_with("http://purl.oclc") || matches!(*p, "rel" | "ct" | "xlink" | "dc" | "manifest" | "loext" | "quire") {
                    continue;
                }
                if !tag.contains(&format!("xmlns:{p}=")) {
                    write!(tag, " xmlns:{p}=\"{u}\"").ok();
                }
            }
            tag.push('>');
            tag
        }
        None => format!("<w:document{}>", xml::all_ooxml_decls()),
    }
}

/// Stands in for a relationship id in importers' drawing XML: `quire-media:NAME` becomes the
/// media's rId when the document is saved.
const MEDIA_PLACEHOLDER: &str = "quire-media:";

// Shape constructors have no document, and one drawing may be inserted more
// than once. Allocate each occurrence only after all stories have been written,
// so a new shape can never claim a later drawing's ID.
fn assign_shape_ids(files: &mut BTreeMap<String, Vec<u8>>) -> Result<(), Error> {
    use quick_xml::events::Event;
    if !files.values().any(|b| std::str::from_utf8(b).is_ok_and(|s| s.contains(NEW_DOC_PR))) {
        return Ok(());
    }
    let mut used = HashSet::new();
    let mut pending = Vec::new();
    for (path, bytes) in files {
        if !path.ends_with(".xml") || !std::str::from_utf8(bytes).is_ok_and(|s| s.contains("docPr")) {
            continue;
        }
        let mut offsets = Vec::new();
        let mut reader = quick_xml::Reader::from_reader(bytes.as_slice());
        loop {
            let at = reader.buffer_position() as usize;
            match reader.read_event().map_err(|e| Error::Format(format!("{path}: {e}")))? {
                Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == b"docPr" => {
                    if bytes[at..].starts_with(NEW_DOC_PR.as_bytes()) {
                        offsets.push(at);
                    } else if let Ok(Some(attr)) = e.try_get_attribute("id")
                        && let Ok(value) = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        && let Ok(id) = value.trim().parse::<u32>()
                    {
                        used.insert(id);
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        if !offsets.is_empty() {
            pending.push((bytes, offsets));
        }
    }
    let mut next = (1..=u32::MAX).filter(|id| !used.contains(id));
    for (bytes, offsets) in pending {
        let mut out = Vec::with_capacity(bytes.len());
        let mut start = 0;
        for at in offsets {
            out.extend_from_slice(&bytes[start..at]);
            let id = next.next().ok_or_else(|| Error::Format("too many drawings".into()))?;
            write!(out, "<wp:docPr id=\"{id}\"")?;
            start = at + NEW_DOC_PR.len();
        }
        out.extend_from_slice(&bytes[start..]);
        *bytes = out;
    }
    Ok(())
}

/// A text box like [`text_box`] holding formatted `blocks` (paragraph and run properties kept in
/// its `w:txbxContent`), for importers whose text boxes carry rich text.
pub fn rich_text_box(doc: &Document, blocks: Vec<Block>, width_pt: f32, height_pt: f32) -> Drawing {
    let plain: Vec<String> = blocks.iter().filter_map(|b| b.as_para()).map(|p| p.plain_text()).collect();
    let mut d = text_box(&plain.join("\n"), width_pt, height_pt);
    if blocks.is_empty() {
        return d;
    }
    let mut ctx = Ctx { doc, rels: Vec::new(), next_rel: 0, media_rids: BTreeMap::new(), used_media: HashSet::new(), hf_rids: Vec::new(), drawing_id: 900_000, in_note: false };
    let mut inner = String::new();
    write_blocks(&mut ctx, &blocks, "media/", false, &mut inner);
    // This context's relationships go nowhere: pictures name their media for the real save.
    for (name, rid) in &ctx.media_rids {
        inner = inner.replace(&format!("\"{rid}\""), &format!("\"{MEDIA_PLACEHOLDER}{name}\""));
    }
    if let (Some(a), Some(b)) = (d.source_xml.find("<w:txbxContent>"), d.source_xml.find("</w:txbxContent>")) {
        let mut x = d.source_xml.to_string();
        x.replace_range(a + "<w:txbxContent>".len()..b, &inner);
        d.source_xml = x.into();
    }
    d.parts[0].text = blocks;
    d
}

/// Builds a clean inline WordprocessingML text box drawing (`wps:wsp`) ready for DOCX save
/// and on-screen/PDF rendering.
pub fn text_box(text: &str, width_pt: f32, height_pt: f32) -> Drawing {
    let cx = units::pt_to_emu(width_pt);
    let cy = units::pt_to_emu(height_pt);
    let lines: Vec<&str> = text.split('\n').collect();
    let blocks: Vec<Block> = lines
        .iter()
        .map(|l| Block::para(Paragraph::new(l, Arc::default())))
        .collect();
    let mut txbx = String::new();
    for l in &lines {
        write!(txbx, "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", escape(l)).ok();
    }
    let xml = format!(
        "<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
        <wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>\
        {NEW_DOC_PR} name=\"Text Box\"/><wp:cNvGraphicFramePr/>\
        <a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">\
        <a:graphicData uri=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\">\
        <wps:wsp xmlns:wps=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\">\
        <wps:cNvSpPr txBox=\"1\"/>\
        <wps:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
        <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom>\
        <a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill>\
        <a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"5F6368\"/></a:solidFill></a:ln></wps:spPr>\
        <wps:txbx><w:txbxContent>{txbx}</w:txbxContent></wps:txbx>\
        <wps:bodyPr lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" wrap=\"square\" anchor=\"t\"/>\
        </wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing>"
    );
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset("rect".into(), Vec::new()),
        fill: Some(0xFFFFFFFF),
        line: Some(0x5F6368FF),
        line_w: 0.75,
        image: None,
        text: blocks,
        insets: [7.2, 3.6, 7.2, 3.6],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects { text_box: Some(TextBox::default()), ..Default::default() },
    };
    Drawing { cx, cy, anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: xml.into() }
}

/// Builds a clean inline DrawingML preset shape (`rect`, `roundRect`, `ellipse`, `diamond`,
/// `rightArrow`, `star5`, `wedgeRoundRectCallout`, `line`, etc.) with optional centered text,
/// ready for immediate rendering and lossless DOCX save.
pub fn preset_shape(
    prst: &str,
    label: &str,
    width_pt: f32,
    height_pt: f32,
    fill: Option<Rgb>,
    stroke: Option<Rgb>,
    stroke_pt: f32,
) -> Drawing {
    let cx = units::pt_to_emu(width_pt.max(12.0));
    let cy = units::pt_to_emu(height_pt.max(8.0));
    let is_line = prst == "line" || prst == "straightConnector1";
    let fill_xml = match fill {
        Some(rgb) if !is_line => format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", rgb.hex()),
        _ => "<a:noFill/>".into(),
    };
    let ln_w = (stroke_pt.max(0.25) * 12_700.0).round() as i64;
    let tail_xml = if is_line { "<a:tailEnd type=\"triangle\"/>" } else { "" };
    let ln_xml = match stroke {
        Some(rgb) => format!("<a:ln w=\"{ln_w}\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>{tail_xml}</a:ln>", rgb.hex()),
        None => "<a:ln><a:noFill/></a:ln>".into(),
    };
    let blocks: Vec<Block> = if label.is_empty() || is_line {
        Vec::new()
    } else {
        label
            .split('\n')
            .map(|l| {
                let mut p = Paragraph::new(l, Arc::default());
                p.props.align = Some(Align::Center);
                Block::para(p)
            })
            .collect()
    };
    let txbx_xml = if blocks.is_empty() {
        String::new()
    } else {
        let mut inner = String::new();
        for l in label.split('\n') {
            write!(inner, "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", escape(l)).ok();
        }
        format!("<wps:txbx><w:txbxContent>{inner}</w:txbxContent></wps:txbx>")
    };
    let xml = format!(
        "<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
        <wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>\
        {NEW_DOC_PR} name=\"Shape\"/><wp:cNvGraphicFramePr/>\
        <a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">\
        <a:graphicData uri=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\">\
        <wps:wsp xmlns:wps=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\">\
        <wps:cNvSpPr/>\
        <wps:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
        <a:prstGeom prst=\"{}\"><a:avLst/></a:prstGeom>{fill_xml}{ln_xml}</wps:spPr>\
        {txbx_xml}\
        <wps:bodyPr lIns=\"72000\" tIns=\"36000\" rIns=\"72000\" bIns=\"36000\" wrap=\"square\" anchor=\"ctr\"/>\
        </wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing>",
        escape(prst)
    );
    let mut effects = ShapeEffects::default();
    if is_line {
        effects.tail_end = ArrowEnd::Triangle;
    }
    let part = ShapePart {
        rect: [0.0, 0.0, 1.0, 1.0],
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom: Geom::Preset(prst.into(), Vec::new()),
        fill: if is_line { None } else { fill.map(|r| (r.0 << 8) | 0xFF) },
        line: stroke.map(|r| (r.0 << 8) | 0xFF),
        line_w: if stroke.is_some() { stroke_pt.max(0.25) } else { 0.0 },
        image: None,
        text: blocks,
        insets: [5.67, 2.83, 5.67, 2.83],
        v_align: VAlign::Center,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects,
    };
    Drawing { cx, cy, anchor: None, parts: vec![part], chart_data: None, pad: [0.0; 4], source_xml: xml.into() }
}

/// Builds OOXML `c:chartSpace` XML for a chart's data.
pub fn chart_space_xml(kind: &str, title: &str, categories: &[String], series: &[(String, Vec<f64>)]) -> String {
    let mut sers_xml = String::new();
    for (si, (name, vals)) in series.iter().enumerate() {
        write!(sers_xml, "<c:ser><c:idx val=\"{si}\"/><c:order val=\"{si}\"/><c:tx><c:strRef><c:strCache><c:pt idx=\"0\"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>{}<c:cat><c:strRef><c:strCache>", escape(name), if kind == "line" { "<c:marker/>" } else { "" }).ok();
        for (i, c) in categories.iter().enumerate() {
            write!(sers_xml, "<c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>", escape(c)).ok();
        }
        sers_xml.push_str("</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:numCache>");
        for (i, v) in vals.iter().enumerate() {
            write!(sers_xml, "<c:pt idx=\"{i}\"><c:v>{v}</c:v></c:pt>").ok();
        }
        sers_xml.push_str("</c:numCache></c:numRef></c:val>");
        // (Left out, Word smooths a line.)
        sers_xml.push_str(if kind == "line" { "<c:smooth val=\"0\"/></c:ser>" } else { "</c:ser>" });
    }
    let plot_xml = match kind {
        "bar" => format!("<c:barChart><c:barDir val=\"bar\"/><c:grouping val=\"clustered\"/>{sers_xml}</c:barChart><c:catAx/><c:valAx><c:majorGridlines/></c:valAx>"),
        "line" => format!("<c:lineChart><c:grouping val=\"standard\"/>{sers_xml}</c:lineChart><c:catAx/><c:valAx><c:majorGridlines/></c:valAx>"),
        "pie" => format!("<c:pieChart><c:varyColors val=\"1\"/>{sers_xml}<c:dLbls><c:showPercent val=\"1\"/></c:dLbls></c:pieChart>"),
        _ => format!("<c:barChart><c:barDir val=\"col\"/><c:grouping val=\"clustered\"/>{sers_xml}</c:barChart><c:catAx/><c:valAx><c:majorGridlines/></c:valAx>"),
    };
    let title_xml = if title.is_empty() {
        String::new()
    } else {
        format!("<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr/></a:pPr><a:r><a:rPr sz=\"1300\" b=\"1\"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx></c:title>", escape(title))
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
        <c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">\
        <c:spPr><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill><a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"D9D9D9\"/></a:solidFill></a:ln></c:spPr>\
        <c:chart>{title_xml}<c:plotArea>{plot_xml}</c:plotArea><c:legend><c:legendPos val=\"b\"/></c:legend></c:chart></c:chartSpace>"
    )
}

/// Builds a native DrawingML chart (`col`, `bar`, `line`, `pie`) from tabular data, rendered by
/// `docx::chart::chart_parts` and serialized as a grouped WordprocessingML drawing (`wpg:wgp`)
/// so it opens identically in Microsoft Word, LibreOffice, and Quire with 0% round-trip drift.
pub fn chart_drawing(
    kind: &str,
    title: &str,
    categories: &[String],
    series: &[(String, Vec<f64>)],
    width_pt: f32,
    height_pt: f32,
) -> Drawing {
    let chart_xml = chart_space_xml(kind, title, categories, series);
    let accents = [0x4285F4FF, 0xEA4335FF, 0xFBBC04FF, 0x34A853FF, 0xFF6D01FF, 0x46BDC6FF];
    let resolve_col = |e: &crate::xml::El| -> Option<u32> {
        let hex = e.child("a:srgbClr")?.attr("val")?;
        let rgb = Rgb::from_hex(hex)?;
        Some((rgb.0 << 8) | 0xFF)
    };
    let parts = crate::xml::parse(chart_xml.as_bytes())
        .map(|el| super::chart::chart_parts(&el, width_pt, height_pt, &resolve_col, accents))
        .unwrap_or_default();
    let cx = units::pt_to_emu(width_pt);
    let cy = units::pt_to_emu(height_pt);
    let xml = drawing_group_xml(&parts, cx, cy);
    Drawing {
        cx,
        cy,
        anchor: None,
        parts,
        chart_data: Some(ChartData {
            kind: kind.into(),
            title: title.to_owned(),
            categories: categories.to_vec(),
            series: series.to_vec(),
            part_path: None,
            dirty: false,
        }),
        pad: [0.0; 4],
        source_xml: xml.into(),
    }
}

/// Updates an existing chart [`Drawing`] in place with edited [`ChartData`], regenerating its
/// rendered parts (and its inline drawing XML when not backed by an external chart part).
pub fn update_chart_drawing(d: &mut Drawing, kind: &str, title: &str, categories: &[String], series: &[(String, Vec<f64>)]) {
    let w_pt = units::emu_to_pt(d.cx).max(120.0);
    let h_pt = units::emu_to_pt(d.cy).max(80.0);
    let part_path = d.chart_data.as_ref().and_then(|c| c.part_path.clone());
    let updated = chart_drawing(kind, title, categories, series, w_pt, h_pt);
    d.parts = updated.parts;
    if part_path.is_none() {
        d.source_xml = updated.source_xml;
    }
    d.chart_data = Some(ChartData {
        kind: kind.into(),
        title: title.to_owned(),
        categories: categories.to_vec(),
        series: series.to_vec(),
        part_path,
        dirty: true,
    });
}

/// A geometry as `a:prstGeom` or `a:custGeom`.
fn geom_xml(geom: &Geom, text_rect: Option<[f32; 4]>) -> String {
    match geom {
        Geom::Preset(name, adj) => {
            if adj.is_empty() {
                format!("<a:prstGeom prst=\"{}\"><a:avLst/></a:prstGeom>", escape(name))
            } else {
                let mut s = format!("<a:prstGeom prst=\"{}\"><a:avLst>", escape(name));
                for (k, v) in adj {
                    write!(s, "<a:gd name=\"{}\" fmla=\"val {v}\"/>", escape(k)).ok();
                }
                s.push_str("</a:avLst></a:prstGeom>");
                s
            }
        }
        Geom::Paths(paths) => {
            let (mut guides, mut rect) = ("<a:gdLst/>".to_owned(), String::new());
            if let Some(r) = text_rect {
                let gd = |(i, v): (usize, f32)| format!("<a:gd name=\"t{i}\" fmla=\"*/ {} {} 100000\"/>", ["w", "h"][i % 2], (v * 100_000.0).round() as i64);
                guides = format!("<a:gdLst>{}</a:gdLst>", r.into_iter().enumerate().map(gd).collect::<String>());
                rect = "<a:rect l=\"t0\" t=\"t1\" r=\"t2\" b=\"t3\"/>".into();
            }
            let mut pl = format!("<a:custGeom><a:avLst/>{guides}<a:ahLst/><a:cxnLst/>{rect}<a:pathLst>");
            for (pw, ph, d, fill, stroke) in paths {
                let iw = (*pw * 100.0).round().max(1.0) as i64;
                let ih = (*ph * 100.0).round().max(1.0) as i64;
                let fa = if *fill { "" } else { " fill=\"none\"" };
                let sa = if *stroke { "" } else { " stroke=\"0\"" };
                write!(pl, "<a:path w=\"{iw}\" h=\"{ih}\"{fa}{sa}>").ok();
                // Parse M/L/C/Z tokens cleanly into OOXML a:moveTo / a:lnTo / a:cubicBezTo / a:close.
                let mut it = d.split_whitespace().peekable();
                let mut mode = 'M';
                while let Some(t) = it.next() {
                    if t == "Z" {
                        pl.push_str("<a:close/>");
                        continue;
                    }
                    let (cmd, rest) = if t.starts_with(['M', 'L', 'C']) {
                        (t.chars().next().unwrap(), &t[1..])
                    } else {
                        (mode, t)
                    };
                    mode = cmd;
                    let mut nums = (!rest.is_empty()).then_some(rest).into_iter().chain(&mut it);
                    let mut n = || (nums.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) * 100.0).round() as i64;
                    let mut pt = || format!("<a:pt x=\"{}\" y=\"{}\"/>", n(), n());
                    match cmd {
                        'M' => {
                            write!(pl, "<a:moveTo>{}</a:moveTo>", pt()).ok();
                            mode = 'L';
                        }
                        'C' => {
                            write!(pl, "<a:cubicBezTo>{}{}{}</a:cubicBezTo>", pt(), pt(), pt()).ok();
                        }
                        _ => {
                            write!(pl, "<a:lnTo>{}</a:lnTo>", pt()).ok();
                        }
                    }
                }
                pl.push_str("</a:path>");
            }
            pl.push_str("</a:pathLst></a:custGeom>");
            pl
        }
    }
}

/// The attributes of an `a:xfrm` turned and mirrored so.
fn turned(rot: f32, flip_h: bool, flip_v: bool) -> String {
    let mut xfrm = String::new();
    if rot != 0.0 {
        write!(xfrm, " rot=\"{}\"", (rot * 60_000.0).round() as i64).ok();
    }
    if flip_h {
        xfrm.push_str(" flipH=\"1\"");
    }
    if flip_v {
        xfrm.push_str(" flipV=\"1\"");
    }
    xfrm
}

/// The contents of a lone shape's `wps:spPr`: its box turned and flipped, geometry and paint.
pub fn sp_pr_xml(p: &ShapePart, cx: i64, cy: i64) -> String {
    let color = |c: u32| {
        let alpha = match c & 0xFF {
            0xFF => String::new(),
            a => format!("<a:alpha val=\"{}\"/>", a * 100_000 / 255),
        };
        format!("<a:srgbClr val=\"{:06X}\">{alpha}</a:srgbClr>", c >> 8)
    };
    let solid = |c: u32| format!("<a:solidFill>{}</a:solidFill>", color(c));
    let xfrm = turned(p.rot, p.flip_h, p.flip_v);
    let end = |tag: &str, a: ArrowEnd, size: ArrowSize| {
        let kind = match a {
            ArrowEnd::None => return String::new(),
            ArrowEnd::Triangle => "triangle",
            ArrowEnd::Stealth => "stealth",
            ArrowEnd::Open => "arrow",
            ArrowEnd::Diamond => "diamond",
            ArrowEnd::Oval => "oval",
        };
        let name = |size: u8| ["sm", "med", "lg"][size.min(2) as usize];
        let size = if size == ArrowSize::default() { String::new() } else { format!(" w=\"{}\" len=\"{}\"", name(size.width), name(size.len)) };
        format!("<a:{tag} type=\"{kind}\"{size}/>")
    };
    let ln = match p.line {
        Some(c) => {
            let dash = match (&p.effects.dashes, p.effects.line_dash) {
                (Some(own), _) => {
                    let ds = |c: &[f32]| format!("<a:ds d=\"{:.0}\" sp=\"{:.0}\"/>", c[0] * 100_000.0, c[1] * 100_000.0);
                    format!("<a:custDash>{}</a:custDash>", own.chunks_exact(2).map(ds).collect::<String>())
                }
                (_, LineDash::Solid) => String::new(),
                (_, d) => format!("<a:prstDash val=\"{}\"/>", d.name()),
            };
            let w = (p.line_w * 12_700.0).round() as i64;
            let (cap, join) = pen_xml(p.effects.pen);
            format!("<a:ln w=\"{w}\"{cap}>{}{dash}{join}{}{}</a:ln>", solid(c), end("headEnd", p.effects.head_end, p.effects.head_size), end("tailEnd", p.effects.tail_end, p.effects.tail_size))
        }
        None => "<a:ln><a:noFill/></a:ln>".to_owned(),
    };
    let mut effects = p.effects.glow.map_or(String::new(), |(r, c)| format!("<a:glow rad=\"{}\">{}</a:glow>", (r * 12_700.0).round() as i64, color(c)));
    if let Some(s) = p.effects.shadow {
        let dist = (s.dx.hypot(s.dy) * 12_700.0).round() as i64;
        let dir = (s.dy.atan2(s.dx).to_degrees().rem_euclid(360.0) * 60_000.0).round() as i64;
        let blur = (s.blur * 12_700.0).round() as i64;
        effects += &format!("<a:outerShdw blurRad=\"{blur}\" dist=\"{dist}\" dir=\"{dir}\" algn=\"ctr\" rotWithShape=\"{}\">{}</a:outerShdw>", s.turns as u8, color(s.color));
    }
    if !effects.is_empty() {
        effects = format!("<a:effectLst>{effects}</a:effectLst>");
    }
    format!(
        "<a:xfrm{xfrm}><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>{}{}{ln}{effects}",
        geom_xml(&p.geom, p.effects.text_rect),
        p.fill.map_or("<a:noFill/>".to_owned(), solid)
    )
}

/// The attribute for the ends of an outline and the element for its corners, where they aren't Word's own.
fn pen_xml(pen: LinePen) -> (&'static str, &'static str) {
    let cap = match pen.cap {
        PenEnd::Flat => "",
        PenEnd::Round => " cap=\"rnd\"",
        PenEnd::Sharp => " cap=\"sq\"",
    };
    let join = match pen.join {
        PenEnd::Round => "",
        PenEnd::Flat => "<a:bevel/>",
        PenEnd::Sharp => "<a:miter lim=\"800000\"/>",
    };
    (cap, join)
}

/// Serializes a list of [`ShapePart`]s into a valid WordprocessingML grouped drawing (`wpg:wgp`).
fn drawing_group_xml(parts: &[ShapePart], cx: i64, cy: i64) -> String {
    let mut children = String::new();
    for (idx, p) in parts.iter().enumerate() {
        let ox = (p.rect[0] * cx as f32).round() as i64;
        let oy = (p.rect[1] * cy as f32).round() as i64;
        let ex = (p.rect[2] * cx as f32).round().max(1.0) as i64;
        let ey = (p.rect[3] * cy as f32).round().max(1.0) as i64;
        let geom_xml = geom_xml(&p.geom, p.effects.text_rect);
        let fill_xml = match p.fill {
            Some(c) => format!("<a:solidFill><a:srgbClr val=\"{:06X}\"/></a:solidFill>", c >> 8),
            None => "<a:noFill/>".into(),
        };
        let ln_xml = match p.line {
            Some(c) => {
                let w = (p.line_w.max(0.25) * 12_700.0).round() as i64;
                format!("<a:ln w=\"{w}\"><a:solidFill><a:srgbClr val=\"{:06X}\"/></a:solidFill></a:ln>", c >> 8)
            }
            None => "<a:ln><a:noFill/></a:ln>".into(),
        };
        let txbx_xml = if p.text.is_empty() {
            String::new()
        } else {
            let mut inner = String::new();
            for b in &p.text {
                if let Block::Para(para) = b {
                    let jc = match para.props.align {
                        Some(Align::Center) => "center",
                        Some(Align::Right) => "right",
                        _ => "left",
                    };
                    let cp = para.runs.first().map(|r| &*r.props).unwrap_or(&*para.mark);
                    let sz = cp.size.unwrap_or(18);
                    let col = cp.color.and_then(Color::rgb).map_or("595959".into(), |r| r.hex());
                    let bold = if cp.bold == Some(true) { "<w:b/>" } else { "" };
                    write!(
                        inner,
                        "<w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:jc w:val=\"{jc}\"/></w:pPr>\
                        <w:r><w:rPr>{bold}<w:color w:val=\"{col}\"/><w:sz w:val=\"{sz}\"/><w:szCs w:val=\"{sz}\"/></w:rPr>\
                        <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        escape(&para.text)
                    )
                    .ok();
                }
            }
            format!("<wps:txbx><w:txbxContent>{inner}</w:txbxContent></wps:txbx>")
        };
        let id = 200 + idx;
        write!(
            children,
            "<wps:wsp><wps:cNvPr id=\"{id}\" name=\"Part {id}\"/><wps:cNvSpPr/>\
            <wps:spPr><a:xfrm><a:off x=\"{ox}\" y=\"{oy}\"/><a:ext cx=\"{ex}\" cy=\"{ey}\"/></a:xfrm>{geom_xml}{fill_xml}{ln_xml}</wps:spPr>\
            {txbx_xml}<wps:bodyPr lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" wrap=\"none\" anchor=\"ctr\"/></wps:wsp>"
        )
        .ok();
    }
    format!(
        "<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
        <wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>\
        {NEW_DOC_PR} name=\"Chart\"/><wp:cNvGraphicFramePr/>\
        <a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">\
        <a:graphicData uri=\"http://schemas.microsoft.com/office/word/2010/wordprocessingGroup\">\
        <wpg:wgp xmlns:wpg=\"http://schemas.microsoft.com/office/word/2010/wordprocessingGroup\" xmlns:wps=\"http://schemas.microsoft.com/office/word/2010/wordprocessingShape\">\
        <wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/>\
        <a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm></wpg:grpSpPr>\
        {children}</wpg:wgp></a:graphicData></a:graphic></wp:inline></w:drawing>"
    )
}

/// Replaces the text inside `drawing.parts[part_idx]` (preserving its first paragraph/run style)
/// and patches `<w:txbxContent>` (or `<a:txBody>`) inside `drawing.source_xml` so DOCX round-trip
/// saves the edited text while keeping all shape geometry, fills, and anchors intact.
pub fn set_shape_text(drawing: &mut Drawing, part_idx: usize, new_text: &str) {
    let Some(part) = drawing.parts.get_mut(part_idx) else { return };
    let first_p = part.text.iter().find_map(|b| b.as_para());
    let para_props = first_p.map(|p| p.props.clone()).unwrap_or_default();
    let run_props = first_p
        .and_then(|p| p.runs.first().map(|r| r.props.clone()).or_else(|| Some(p.mark.clone())))
        .unwrap_or_default();
    let lines: Vec<&str> = new_text.split('\n').collect();
    part.text = lines
        .iter()
        .map(|l| {
            let mut p = Paragraph::new(l, run_props.clone());
            p.props = para_props.clone();
            Block::para(p)
        })
        .collect();

    // Patch the preserved XML so saving back to DOCX writes the updated text.
    if drawing.source_xml.is_empty() {
        return;
    }
    let wrapped = format!("<root{}>{}</root>", xml::all_ooxml_decls(), drawing.source_xml);
    let Ok(mut root) = xml::parse(wrapped.as_bytes()) else { return };
    let Some(xml::Node::El(mut top)) = root.children.pop() else { return };
    // Patch Choice and Fallback branches independently so both modern and legacy Word match.
    if top.name == "mc:AlternateContent" {
        for branch in &mut top.children {
            if let xml::Node::El(b) = branch {
                let mut seen = 0usize;
                patch_shape_text_el(b, part_idx, &mut seen, &lines);
            }
        }
    } else {
        let mut seen = 0usize;
        patch_shape_text_el(&mut top, part_idx, &mut seen, &lines);
    }
    drawing.source_xml = top.to_xml().into();
}

fn patch_shape_text_el(el: &mut El, target: usize, seen: &mut usize, lines: &[&str]) -> bool {
    if el.name == "w:txbxContent" {
        if *seen == target {
            let ppr = el.child("w:p").and_then(|p| p.child("w:pPr")).cloned();
            let rpr = el.child("w:p").and_then(|p| p.child("w:r")).and_then(|r| r.child("w:rPr")).cloned();
            el.children = lines
                .iter()
                .map(|line| {
                    let mut p = El::new("w:p");
                    if let Some(pp) = &ppr {
                        p.children.push(xml::Node::El(pp.clone()));
                    }
                    let mut r = El::new("w:r");
                    if let Some(rp) = &rpr {
                        r.children.push(xml::Node::El(rp.clone()));
                    }
                    let mut t = El::new("w:t");
                    t.attrs.push(("xml:space".into(), "preserve".into()));
                    t.children.push(xml::Node::Text((*line).to_owned()));
                    r.children.push(xml::Node::El(t));
                    p.children.push(xml::Node::El(r));
                    xml::Node::El(p)
                })
                .collect();
            *seen += 1;
            return true;
        }
        *seen += 1;
        return false;
    }
    if el.name == "a:txBody" || el.name == "dsp:txBody" {
        if *seen == target {
            let keep: Vec<xml::Node> = el
                .children
                .iter()
                .filter(|n| matches!(n, xml::Node::El(c) if matches!(c.name.as_str(), "a:bodyPr" | "a:lstStyle")))
                .cloned()
                .collect();
            let ppr = el.child("a:p").and_then(|p| p.child("a:pPr")).cloned();
            let rpr = el.child("a:p").and_then(|p| p.child("a:r")).and_then(|r| r.child("a:rPr")).cloned();
            el.children = keep;
            for line in lines {
                let mut p = El::new("a:p");
                if let Some(pp) = &ppr {
                    p.children.push(xml::Node::El(pp.clone()));
                }
                let mut r = El::new("a:r");
                if let Some(rp) = &rpr {
                    r.children.push(xml::Node::El(rp.clone()));
                }
                let mut t = El::new("a:t");
                t.children.push(xml::Node::Text((*line).to_owned()));
                r.children.push(xml::Node::El(t));
                p.children.push(xml::Node::El(r));
                el.children.push(xml::Node::El(p));
            }
            *seen += 1;
            return true;
        }
        *seen += 1;
        return false;
    }
    for c in &mut el.children {
        if let xml::Node::El(ce) = c
            && patch_shape_text_el(ce, target, seen, lines)
        {
            return true;
        }
    }
    false
}

/// Patches `drawing.source_xml` in place to reflect updated size (`cx`, `cy`), anchor/wrap mode,
/// and optionally a new primary fill color (`Some(Some(rgb))` for solid fill, `Some(None)` for no fill),
/// keeping all other OOXML shape metadata and schema element ordering intact.
pub fn patch_shape_geometry(drawing: &mut Drawing, fill: Option<Option<Rgb>>) {
    if drawing.source_xml.is_empty() {
        return;
    }
    let wrapped = format!("<root{}>{}</root>", xml::all_ooxml_decls(), drawing.source_xml);
    let Ok(mut root) = xml::parse(wrapped.as_bytes()) else { return };
    let Some(xml::Node::El(mut top)) = root.children.pop() else { return };

    fn patch_branch(el: &mut El, d: &Drawing, fill: Option<Option<Rgb>>) {
        let mut old_ext: Option<(i64, i64)> = None;
        patch_drawing_tree(el, d, &mut old_ext);
        if let Some(new_fill) = fill {
            patch_first_sppr_fill(el, new_fill);
        }
    }

    if top.name == "mc:AlternateContent" {
        for branch in &mut top.children {
            if let xml::Node::El(b) = branch {
                patch_branch(b, drawing, fill);
            }
        }
    } else {
        patch_branch(&mut top, drawing, fill);
    }
    drawing.source_xml = top.to_xml().into();
}

fn patch_drawing_tree(el: &mut El, d: &Drawing, old_ext: &mut Option<(i64, i64)>) {
    if matches!(el.name.as_str(), "wp:inline" | "wp:anchor") {
        // Record old extent before overwriting it.
        if let Some(ext) = el.child("wp:extent") {
            let ocx = ext.int("cx").unwrap_or(d.cx);
            let ocy = ext.int("cy").unwrap_or(d.cy);
            *old_ext = Some((ocx, ocy));
        }
        // Rewrite inline <-> anchor wrapper + positioning + wrap elements in valid OOXML order.
        let mut extent_el: Option<El> = None;
        let mut effect_el: Option<El> = None;
        let mut doc_pr_el: Option<El> = None;
        let mut cnv_el: Option<El> = None;
        let mut graphic_el: Option<El> = None;
        let mut other_tail: Vec<xml::Node> = Vec::new();
        for node in std::mem::take(&mut el.children) {
            if let xml::Node::El(mut c) = node {
                match c.name.as_str() {
                    "wp:simplePos"
                    | "wp:positionH"
                    | "wp:positionV"
                    | "wp:wrapNone"
                    | "wp:wrapSquare"
                    | "wp:wrapTight"
                    | "wp:wrapThrough"
                    | "wp:wrapTopAndBottom" => {}
                    "wp:extent" => {
                        set_attr(&mut c, "cx", d.cx.to_string());
                        set_attr(&mut c, "cy", d.cy.to_string());
                        extent_el = Some(c);
                    }
                    "wp:effectExtent" => effect_el = Some(c),
                    "wp:docPr" => doc_pr_el = Some(c),
                    "wp:cNvGraphicFramePr" => cnv_el = Some(c),
                    "a:graphic" => graphic_el = Some(c),
                    _ => other_tail.push(xml::Node::El(c)),
                }
            }
        }
        let extent = extent_el.unwrap_or_else(|| {
            let mut e = El::new("wp:extent");
            e.attrs.push(("cx".into(), d.cx.to_string()));
            e.attrs.push(("cy".into(), d.cy.to_string()));
            e
        });
        let effect = effect_el.unwrap_or_else(|| {
            let mut e = El::new("wp:effectExtent");
            for k in ["l", "t", "r", "b"] {
                e.attrs.push((k.into(), "0".into()));
            }
            e
        });
        if let Some(a) = &d.anchor {
            el.name = "wp:anchor".into();
            for (name, dist) in ["distT", "distB", "distL", "distR"].into_iter().zip(a.dist) {
                set_attr(el, name, dist.to_string());
            }
            let flag = |on: bool| if on { "1" } else { "0" }.to_owned();
            set_attr(el, "simplePos", flag(false));
            set_attr(el, "relativeHeight", a.relative_height().to_string());
            set_attr(el, "behindDoc", flag(a.behind));
            if el.attr("locked").is_none() {
                set_attr(el, "locked", flag(false));
            }
            set_attr(el, "layoutInCell", flag(a.layout_in_cell));
            set_attr(el, "allowOverlap", flag(a.allow_overlap));
            let mut sp = El::new("wp:simplePos");
            sp.attrs.push(("x".into(), "0".into()));
            sp.attrs.push(("y".into(), "0".into()));
            let mut ph = El::new("wp:positionH");
            ph.attrs.push(("relativeFrom".into(), rel_from_h(a.rel_x).into()));
            if let Some(al) = a.align_x {
                let mut ae = El::new("wp:align");
                ae.children.push(xml::Node::Text(
                    match al {
                        PosAlign::Start => "left",
                        PosAlign::Center => "center",
                        PosAlign::Inside => "inside",
                        PosAlign::Outside => "outside",
                        PosAlign::End => "right",
                    }
                    .into(),
                ));
                ph.children.push(xml::Node::El(ae));
            } else {
                let mut po = El::new("wp:posOffset");
                po.children.push(xml::Node::Text(a.x.to_string()));
                ph.children.push(xml::Node::El(po));
            }
            let mut pv = El::new("wp:positionV");
            pv.attrs.push(("relativeFrom".into(), rel_from_v(a.rel_y).into()));
            if let Some(al) = a.align_y {
                let mut ae = El::new("wp:align");
                ae.children.push(xml::Node::Text(
                    match al {
                        PosAlign::Start => "top",
                        PosAlign::Center => "center",
                        PosAlign::Inside => "inside",
                        PosAlign::Outside => "outside",
                        PosAlign::End => "bottom",
                    }
                    .into(),
                ));
                pv.children.push(xml::Node::El(ae));
            } else {
                let mut po = El::new("wp:posOffset");
                po.children.push(xml::Node::Text(a.y.to_string()));
                pv.children.push(xml::Node::El(po));
            }
            let wrap = match a.wrap {
                Wrap::None => El::new("wp:wrapNone"),
                Wrap::TopBottom => El::new("wp:wrapTopAndBottom"),
                Wrap::Square | Wrap::Tight | Wrap::Through => {
                    let mut w = El::new("wp:wrapSquare");
                    w.attrs.push(("wrapText".into(), "bothSides".into()));
                    w
                }
            };
            el.children.push(xml::Node::El(sp));
            el.children.push(xml::Node::El(ph));
            el.children.push(xml::Node::El(pv));
            el.children.push(xml::Node::El(extent));
            el.children.push(xml::Node::El(effect));
            el.children.push(xml::Node::El(wrap));
        } else {
            el.name = "wp:inline".into();
            el.attrs = vec![
                ("distT".into(), "0".into()),
                ("distB".into(), "0".into()),
                ("distL".into(), "0".into()),
                ("distR".into(), "0".into()),
            ];
            el.children.push(xml::Node::El(extent));
            el.children.push(xml::Node::El(effect));
        }
        if let Some(dp) = doc_pr_el {
            el.children.push(xml::Node::El(dp));
        }
        if let Some(cnv) = cnv_el {
            el.children.push(xml::Node::El(cnv));
        }
        if let Some(mut g) = graphic_el {
            patch_drawing_tree(&mut g, d, old_ext);
            el.children.push(xml::Node::El(g));
        }
        el.children.extend(other_tail);
        return;
    }
    if el.name == "a:ext"
        && let Some((ocx, ocy)) = *old_ext
    {
        let cur_cx = el.int("cx");
        let cur_cy = el.int("cy");
        if cur_cx == Some(ocx) && cur_cy == Some(ocy) {
            set_attr(el, "cx", d.cx.to_string());
            set_attr(el, "cy", d.cy.to_string());
        }
    }
    for n in &mut el.children {
        if let xml::Node::El(c) = n {
            patch_drawing_tree(c, d, old_ext);
        }
    }
}

fn set_attr(el: &mut El, key: &str, val: String) {
    if let Some((_, v)) = el.attrs.iter_mut().find(|(k, _)| k == key) {
        *v = val;
    } else {
        el.attrs.push((key.to_owned(), val));
    }
}

fn rel_from_h(r: AnchorRel) -> &'static str {
    match r {
        AnchorRel::StartMargin => "leftMargin",
        AnchorRel::EndMargin => "rightMargin",
        AnchorRel::InsideMargin => "insideMargin",
        AnchorRel::OutsideMargin => "outsideMargin",
        AnchorRel::Page => "page",
        AnchorRel::Margin => "margin",
        AnchorRel::Column => "column",
        AnchorRel::Paragraph | AnchorRel::Line => "character",
    }
}

fn rel_from_v(r: AnchorRel) -> &'static str {
    match r {
        AnchorRel::StartMargin => "topMargin",
        AnchorRel::EndMargin => "bottomMargin",
        AnchorRel::InsideMargin => "insideMargin",
        AnchorRel::OutsideMargin => "outsideMargin",
        AnchorRel::Page => "page",
        AnchorRel::Margin | AnchorRel::Column => "margin",
        AnchorRel::Paragraph => "paragraph",
        AnchorRel::Line => "line",
    }
}

fn patch_first_sppr_fill(el: &mut El, fill: Option<Rgb>) -> bool {
    if matches!(el.name.as_str(), "wps:spPr" | "a:spPr") {
        el.children.retain(|n| {
            !matches!(
                n,
                xml::Node::El(c) if matches!(c.name.as_str(), "a:solidFill" | "a:noFill" | "a:gradFill" | "a:pattFill")
            )
        });
        let fill_el = match fill {
            Some(c) => {
                let mut sf = El::new("a:solidFill");
                let mut clr = El::new("a:srgbClr");
                clr.attrs.push(("val".into(), c.hex()));
                sf.children.push(xml::Node::El(clr));
                sf
            }
            None => El::new("a:noFill"),
        };
        // Insert right before `a:ln` / `a:effectLst` (after `a:xfrm` and `a:prstGeom`/`a:custGeom`).
        let pos = el
            .children
            .iter()
            .position(|n| {
                matches!(
                    n,
                    xml::Node::El(c) if matches!(c.name.as_str(), "a:ln" | "a:effectLst" | "a:scene3d" | "a:sp3d" | "a:extLst")
                )
            })
            .unwrap_or(el.children.len());
        el.children.insert(pos, xml::Node::El(fill_el));
        return true;
    }
    if el.name == "a:ln" {
        return false;
    }
    for n in &mut el.children {
        if let xml::Node::El(c) = n
            && patch_first_sppr_fill(c, fill)
        {
            return true;
        }
    }
    false
}

// Relationship order is immaterial, but each Id must still bind to exactly
// the same type, target and mode. Check the source directly: rels_of normalizes
// strict types and skips incomplete records, which could hide a change.
fn unchanged_rels<'a>(raw: &'a [u8], rels: &[Rel]) -> Option<&'a [u8]> {
    use quick_xml::events::Event;
    use quick_xml::name::{Namespace, ResolveResult};
    use quick_xml::{NsReader, XmlVersion};
    let package_ns = ResolveResult::Bound(Namespace(b"http://schemas.openxmlformats.org/package/2006/relationships"));
    let mut by_id: HashMap<_, _> = rels.iter().map(|r| (r.id.as_str(), r)).collect();
    if by_id.len() != rels.len() {
        return None;
    }
    let mut reader = NsReader::from_reader(raw);
    reader.config_mut().expand_empty_elements = true;
    reader.config_mut().trim_text(true);
    let mut depth = 0;
    let mut closed = false;
    loop {
        let (ns, event) = reader.read_resolved_event().ok()?;
        match event {
            Event::Start(e) if !closed && ns == package_ns => {
                match (depth, e.local_name().as_ref()) {
                    (0, b"Relationships") => {}
                    (1, b"Relationship") => {
                        let (mut id, mut ty, mut target, mut mode) = (None, None, None, None);
                        for a in e.attributes() {
                            let a = a.ok()?;
                            let field = match a.key.as_ref() {
                                b"Id" => &mut id,
                                b"Type" => &mut ty,
                                b"Target" => &mut target,
                                b"TargetMode" => &mut mode,
                                _ => continue,
                            };
                            *field = Some(a.normalized_value(XmlVersion::Implicit1_0).ok()?);
                        }
                        let r = by_id.remove(id?.as_ref())?;
                        let expected_mode = if r.external { "External" } else { "Internal" };
                        if ty? != r.ty || target? != r.target || mode.as_deref().unwrap_or("Internal") != expected_mode {
                            return None;
                        }
                    }
                    _ => return None,
                }
                depth += 1;
            }
            Event::End(_) if depth > 0 => {
                depth -= 1;
                closed = depth == 0;
            }
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) => {}
            Event::Eof if closed && by_id.is_empty() => return Some(raw),
            _ => return None,
        }
    }
}

fn write_rels(files: &mut BTreeMap<String, Vec<u8>>, src: Option<&Package>, part: &str, rels: &[Rel]) {
    let path = Package::rels_path(part);
    let original = src.and_then(|p| p.raw(&path)).and_then(|raw| unchanged_rels(raw, rels));
    files.insert(path, original.map_or_else(|| rels_xml(rels).into_bytes(), <[u8]>::to_vec));
}

pub(super) fn rels_xml(rels: &[Rel]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for r in rels {
        write!(out, "<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{}/>", escape(&r.id), escape(&r.ty), escape(&r.target), if r.external { " TargetMode=\"External\"" } else { "" }).ok();
    }
    out.push_str("</Relationships>");
    out
}

const CT_DOCUMENT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";
const CT_STYLES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml";
const CT_WEB_SETTINGS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.webSettings+xml";
const CT_FONT_TABLE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml";
const CT_NUMBERING: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";
const CT_HEADER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";
const CT_FOOTER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml";
const CT_FOOTNOTES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml";
const CT_ENDNOTES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml";
const CT_COMMENTS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml";
const CT_SETTINGS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml";
const CT_CORE: &str = "application/vnd.openxmlformats-package.core-properties+xml";
const CT_APP: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";

fn notes_xml(ctx: &mut Ctx, tag: &str, notes: &[Note], original: Option<&[u8]>) -> String {
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:{tag}s{}>", xml::all_ooxml_decls());
    // Keep the source's separator notes (settings.xml refers to their ids).
    let mut wrote_separators = false;
    if let Some(src) = original.and_then(|b| xml::parse(b).ok()) {
        for n in src.elements() {
            if n.attr("w:type").is_some_and(|t| t != "normal") {
                out.push_str(&n.to_xml());
                wrote_separators = true;
            }
        }
    }
    if !wrote_separators {
        let doc = ctx.doc;
        let separators = if tag == "footnote" { &doc.footnote_separators } else { &doc.endnote_separators };
        for ((ty, id), blocks) in [("separator", -1), ("continuationSeparator", 0)].into_iter().zip(separators.iter()) {
            write!(out, "<w:{tag} w:type=\"{ty}\" w:id=\"{id}\">").ok();
            write_blocks(ctx, blocks, "", false, &mut out);
            write!(out, "</w:{tag}>").ok();
        }
    }
    for n in notes {
        write!(out, "<w:{tag} w:id=\"{}\">", n.id).ok();
        write_blocks(ctx, &n.blocks, "", false, &mut out);
        write!(out, "</w:{tag}>").ok();
    }
    write!(out, "</w:{tag}s>").ok();
    out
}

/// The paragraph id a comment's last paragraph carries (its own, or one made from its id).
fn comment_para_id(c: &Comment) -> u32 {
    c.para_id.unwrap_or(0x1000_0000 + c.id) & 0x7FFF_FFFF
}

fn comments_xml(ctx: &mut Ctx, comments: &[Comment]) -> String {
    let mut out = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:comments{}>", xml::all_ooxml_decls());
    for c in comments {
        write!(out, "<w:comment w:id=\"{}\" w:author=\"{}\" w:initials=\"{}\"", c.id, escape(&c.author), escape(&c.initials)).ok();
        if let Some(d) = &c.date {
            write!(out, " w:date=\"{}\"", escape(d)).ok();
        }
        out.push('>');
        let mut body = String::new();
        write_blocks(ctx, &c.blocks, "", false, &mut body);
        if c.blocks.is_empty() {
            body.push_str("<w:p></w:p>");
        }
        // The last paragraph carries the id commentsExtended refers to.
        if let Some(i) = body.rfind("<w:p>").max(body.rfind("<w:p ")) {
            body.insert_str(i + 4, &format!(" w14:paraId=\"{:08X}\" w14:textId=\"77777777\"", comment_para_id(c)));
        }
        out.push_str(&body);
        out.push_str("</w:comment>");
    }
    out.push_str("</w:comments>");
    out
}

fn comment_durable_id(c: &Comment) -> u32 {
    c.durable_id.unwrap_or((0x2000_0000 + c.id) ^ 0x5A3C_1E79) & 0x7FFF_FFFF
}

/// `commentsIds.xml`: stable `w16cid:durableId` mapped from each comment's `paraId`.
fn comments_ids_xml(comments: &[Comment]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w16cid:commentsIds xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" xmlns:w16cid=\"http://schemas.microsoft.com/office/word/2016/wordml/cid\" mc:Ignorable=\"w16cid\">");
    for c in comments {
        write!(out, "<w16cid:commentId w16cid:paraId=\"{:08X}\" w16cid:durableId=\"{:08X}\"/>", comment_para_id(c), comment_durable_id(c)).ok();
    }
    out.push_str("</w16cid:commentsIds>");
    out
}

/// `commentsExtensible.xml`: `w16cex:dateUtc` metadata keyed by `durableId`.
fn comments_extensible_xml(comments: &[Comment]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w16cex:commentsExtensible xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" xmlns:w16cex=\"http://schemas.microsoft.com/office/word/2018/wordml/cex\" mc:Ignorable=\"w16cex\">");
    for c in comments {
        write!(out, "<w16cex:commentExtensible w16cex:durableId=\"{:08X}\"", comment_durable_id(c)).ok();
        if let Some(d) = c.date_utc.as_deref().or(c.date.as_deref()) {
            write!(out, " w16cex:dateUtc=\"{}\"", escape(d)).ok();
        }
        out.push_str("/>");
    }
    out.push_str("</w16cex:commentsExtensible>");
    out
}

/// `commentsExtended.xml`: replies' parents and resolved state.
fn comments_ext_xml(comments: &[Comment]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w15:commentsEx xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" mc:Ignorable=\"w15\">");
    for c in comments {
        write!(out, "<w15:commentEx w15:paraId=\"{:08X}\"", comment_para_id(c)).ok();
        if let Some(p) = c.parent.and_then(|p| comments.iter().find(|x| x.id == p)) {
            write!(out, " w15:paraIdParent=\"{:08X}\"", comment_para_id(p)).ok();
        }
        write!(out, " w15:done=\"{}\"/>", if c.done { 1 } else { 0 }).ok();
    }
    out.push_str("</w15:commentsEx>");
    out
}

fn note_restart_val(r: NoteRestart) -> &'static str {
    match r {
        NoteRestart::Continuous => "continuous",
        NoteRestart::EachSect => "eachSect",
        NoteRestart::EachPage => "eachPage",
    }
}

fn note_props_xml(tag: &str, np: &NoteProps) -> String {
    let mut s = format!("<{tag}>");
    if let Some(pos) = &np.pos {
        write!(s, "<w:pos w:val=\"{}\"/>", escape(pos)).ok();
    }
    if let Some(fmt) = &np.fmt {
        write!(s, "<w:numFmt w:val=\"{}\"/>", escape(fmt.as_ooxml())).ok();
    }
    if let Some(st) = np.start {
        write!(s, "<w:numStart w:val=\"{st}\"/>").ok();
    }
    if let Some(r) = np.restart {
        write!(s, "<w:numRestart w:val=\"{}\"/>", note_restart_val(r)).ok();
    }
    write!(s, "</{tag}>").ok();
    s
}

/// Settings XML brought in line with the document: the page colour shown, odd and even headers.
fn patch_settings(x: &str, doc: &Document, fresh: bool) -> String {
    let mut x = x.to_owned();
    if doc.settings.page_color().is_some() && !x.contains("<w:displayBackgroundShape") {
        let after_display_bg = [
            "<w:printPostScriptOverText", "<w:printFractionalCharacterWidth", "<w:printFormsData",
            "<w:embedTrueTypeFonts", "<w:embedSystemFonts", "<w:saveSubsetFonts", "<w:saveFormsData",
            "<w:mirrorMargins", "<w:alignBordersAndEdges", "<w:bordersDoNotSurroundHeader",
            "<w:bordersDoNotSurroundFooter", "<w:gutterAtTop", "<w:hideSpellingErrors",
            "<w:hideGrammaticalErrors", "<w:activeWritingStyle", "<w:proofState", "<w:formsDesign",
            "<w:attachedTemplate", "<w:linkStyles", "<w:stylePaneFormatFilter", "<w:stylePaneSortMethod",
            "<w:documentType", "<w:mailMerge", "<w:revisionView", "<w:trackRevisions",
            "<w:doNotTrackMoves", "<w:doNotTrackFormatting", "<w:documentProtection",
            "<w:autoFormatOverride", "<w:styleLockTheme", "<w:styleLockQFSet", "<w:defaultTabStop",
            "<w:autoHyphenation", "<w:consecutiveHyphenLimit", "<w:hyphenationZone",
            "<w:doNotHyphenateCaps", "<w:evenAndOddHeaders", "<w:characterSpacingControl",
            "<w:hdrShapeDefaults", "<w:footnotePr", "<w:endnotePr", "<w:compat", "<w:docVars",
            "<w:rsids", "<m:mathPr", "<w:themeFontLang", "<w:clrSchemeMapping", "<w:shapeDefaults",
            "</w:settings>",
        ];
        if let Some(at) = after_display_bg.iter().filter_map(|t| x.find(t)).min() {
            x.insert_str(at, "<w:displayBackgroundShape/>");
        }
    }
    let toggle_setting = |x: &mut String, tag: &str, want: bool, later: &[&str]| {
        let open = format!("<{tag}");
        let has = x.contains(&open);
        if want && !has {
            if let Some(at) = later.iter().filter_map(|t| x.find(t)).min() {
                x.insert_str(at, &format!("<{tag}/>"));
            }
        } else if !want && has {
            if let Some(a) = x.find(&open)
                && let Some(e) = x[a..].find("/>")
            {
                let snippet = &x[a..a + e + 2];
                // Keep explicit false tags untouched so unmodified settings.xml stays byte-identical.
                if !snippet.contains("=\"0\"") && !snippet.contains("=\"false\"") {
                    x.replace_range(a..a + e + 2, "");
                }
            }
        }
    };
    let after_even_odd = [
        "<w:bookFold", "<w:drawingGrid", "<w:displayHorizontalDrawingGrid", "<w:displayVerticalDrawingGrid", "<w:doNotUseMarginsForDrawingGridOrigin", "<w:doNotShadeFormData", "<w:noPunctuationKerning",
        "<w:characterSpacingControl", "<w:printTwoOnOne", "<w:strictFirstAndLastChars", "<w:noLineBreaks", "<w:savePreviewPicture", "<w:doNotValidateAgainstSchema", "<w:saveInvalidXml", "<w:ignoreMixedContent",
        "<w:alwaysShowPlaceholderText", "<w:doNotDemarcateInvalidXml", "<w:saveXmlDataOnly", "<w:useXSLTWhenSaving", "<w:saveThroughXslt", "<w:showXMLTags", "<w:alwaysMergeEmptyNamespace", "<w:updateFields",
        "<w:hdrShapeDefaults", "<w:footnotePr", "<w:endnotePr", "<w:compat", "<w:docVars", "<w:rsids", "<m:mathPr", "<w:attachedSchema", "<w:themeFontLang", "<w:clrSchemeMapping", "<w:doNotIncludeSubdocsInStats",
        "<w:doNotAutoCompressPictures", "<w:forceUpgrade", "<w:captions", "<w:readModeInkLockDown", "<w:smartTagType", "<sl:schemaLibrary", "<w:shapeDefaults", "<w:doNotEmbedSmartTags", "<w:decimalSymbol", "<w:listSeparator", "</w:settings>",
    ];
    let after_mirror = [
        "<w:hideSpellingErrors", "<w:hideGrammaticalErrors", "<w:activeWritingStyle", "<w:proofState", "<w:formsDesign", "<w:attachedTemplate", "<w:linkStyles", "<w:stylePaneFormatFilter",
        "<w:stylePaneSortMethod", "<w:documentType", "<w:mailMerge", "<w:revisionView", "<w:trackRevisions", "<w:doNotTrackMoves", "<w:doNotTrackFormatting", "<w:documentProtection",
        "<w:autoFormatOverride", "<w:styleLockTheme", "<w:styleLockQFSet", "<w:defaultTabStop", "<w:autoHyphenation", "<w:consecutiveHyphenLimit", "<w:hyphenationZone", "<w:doNotHyphenateCaps",
        "<w:showEnvelope", "<w:summaryLength", "<w:clickAndTypeStyle", "<w:defaultTableStyle", "<w:evenAndOddHeaders", "<w:characterSpacingControl", "<w:compat", "</w:settings>",
    ];
    let after_gutter_top = [
        "<w:hideSpellingErrors", "<w:hideGrammaticalErrors", "<w:activeWritingStyle", "<w:proofState", "<w:formsDesign", "<w:attachedTemplate", "<w:linkStyles", "<w:stylePaneFormatFilter",
        "<w:stylePaneSortMethod", "<w:documentType", "<w:mailMerge", "<w:revisionView", "<w:trackRevisions", "<w:doNotTrackMoves", "<w:doNotTrackFormatting", "<w:documentProtection",
        "<w:autoFormatOverride", "<w:styleLockTheme", "<w:styleLockQFSet", "<w:defaultTabStop", "<w:evenAndOddHeaders", "<w:characterSpacingControl", "<w:compat", "</w:settings>",
    ];
    toggle_setting(&mut x, "w:mirrorMargins", doc.settings.mirror_margins, &after_mirror);
    toggle_setting(&mut x, "w:gutterAtTop", doc.settings.gutter_at_top, &after_gutter_top);
    toggle_setting(&mut x, "w:evenAndOddHeaders", doc.settings.even_and_odd_headers, &after_even_odd);
    toggle_setting(&mut x, "w:autoHyphenation", doc.settings.auto_hyphenation, &after_mirror[21..]);
    // Footnote & endnote document properties (ECMA-376 CT_Settings: footnotePr, endnotePr, compat).
    let after_ftn = [
        "<w:endnotePr", "<w:compat", "<w:docVars", "<w:rsids", "<m:mathPr", "<w:attachedSchema",
        "<w:themeFontLang", "<w:clrSchemeMapping", "<w:shapeDefaults", "<w:decimalSymbol", "</w:settings>",
    ];
    let has_ftn_pr = doc.settings.footnote_fmt.is_some()
        || doc.settings.footnote_start > 1
        || doc.settings.footnote_restart != NoteRestart::Continuous;
    if (has_ftn_pr || fresh) && (fresh || !x.contains("<w:footnotePr")) {
        let mut s = String::from("<w:footnotePr>");
        if fresh {
            s.push_str("<w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/>");
        }
        if let Some(fmt) = &doc.settings.footnote_fmt {
            write!(s, "<w:numFmt w:val=\"{}\"/>", escape(fmt.as_ooxml())).ok();
        }
        if doc.settings.footnote_start > 1 {
            write!(s, "<w:numStart w:val=\"{}\"/>", doc.settings.footnote_start).ok();
        }
        if doc.settings.footnote_restart != NoteRestart::Continuous {
            write!(s, "<w:numRestart w:val=\"{}\"/>", note_restart_val(doc.settings.footnote_restart)).ok();
        }
        s.push_str("</w:footnotePr>");
        if let Some(at) = after_ftn.iter().filter_map(|t| x.find(t)).min() {
            x.insert_str(at, &s);
        }
    }
    let after_edn = &after_ftn[1..];
    let has_edn_pr = doc.settings.endnotes_at_section_end
        || doc.settings.endnote_fmt.is_some()
        || doc.settings.endnote_start > 1
        || doc.settings.endnote_restart != NoteRestart::Continuous;
    if (has_edn_pr || fresh) && (fresh || !x.contains("<w:endnotePr")) {
        let mut s = String::from("<w:endnotePr>");
        if fresh {
            s.push_str("<w:endnote w:id=\"-1\"/><w:endnote w:id=\"0\"/>");
        }
        if doc.settings.endnotes_at_section_end {
            s.push_str("<w:pos w:val=\"sectEnd\"/>");
        }
        if let Some(fmt) = &doc.settings.endnote_fmt {
            write!(s, "<w:numFmt w:val=\"{}\"/>", escape(fmt.as_ooxml())).ok();
        }
        if doc.settings.endnote_start > 1 {
            write!(s, "<w:numStart w:val=\"{}\"/>", doc.settings.endnote_start).ok();
        }
        if doc.settings.endnote_restart != NoteRestart::Continuous {
            write!(s, "<w:numRestart w:val=\"{}\"/>", note_restart_val(doc.settings.endnote_restart)).ok();
        }
        s.push_str("</w:endnotePr>");
        if let Some(at) = after_edn.iter().filter_map(|t| x.find(t)).min() {
            x.insert_str(at, &s);
        }
    }
    x
}

/// Settings for a document without a source `settings.xml` (new, or imported from DOC/ODT):
/// keep its compatibility mode and default tab so the saved file lays out the same.
fn default_settings(doc: &Document) -> String {
    let st = &doc.settings;
    let tab = st.default_tab;
    let mode = if st.compat_mode > 0 { st.compat_mode } else { 15 };
    // The compatibility options the model knows, in CT_Compat order.
    let mut compat = String::new();
    for (on, name) in [
        (st.use_single_border_for_contiguous_cells, "useSingleBorderforContiguousCells"),
        (st.no_leading, "noLeading"),
        (st.balance_double_byte, "balanceSingleByteDoubleByteWidth"),
        (st.ul_trail_space, "ulTrailSpace"),
        (st.do_not_expand_shift_return, "doNotExpandShiftReturn"),
        (st.suppress_top_spacing, "suppressTopSpacing"),
        (st.suppress_top_spacing_wp, "suppressTopSpacingWP"),
        (st.suppress_sp_bf_after_pg_brk, "suppressSpBfAfterPgBrk"),
        (st.footnote_layout_like_ww8, "footnoteLayoutLikeWW8"),
        (st.grid_in_tables, "adjustLineHeightInTable"),
        (st.do_not_use_html_auto_spacing, "doNotUseHTMLParagraphAutoSpacing"),
        (st.dont_break_wrapped_tables, "doNotBreakWrappedTables"),
        (st.no_indent_number_tab, "doNotUseIndentAsNumberingTabStop"),
        (st.space_same_style_in_table, "allowSpaceOfSameStyleInTable"),
        (st.split_pg_break_and_para_mark, "splitPgBreakAndParaMark"),
        (st.dont_align_cell_with_float, "doNotVertAlignCellWithSp"),
    ] {
        if on {
            write!(compat, "<w:{name}/>").ok();
        }
    }
    // A source without a compatibility mode keeps having none (Word places its tables the old way).
    if !st.no_compat_mode {
        write!(compat, "<w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"{mode}\"/>").ok();
    }
    if st.no_ligatures != (st.no_compat_mode || mode < 15) {
        write!(compat, "<w:compatSetting w:name=\"enableOpenTypeFeatures\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"{}\"/>", u8::from(!st.no_ligatures)).ok();
    }
    if st.reflow_track_bottom_word {
        compat.push_str(r#"<w:compatSetting w:name="useWord2013TrackBottomHyphenation" w:uri="http://schemas.microsoft.com/office/word" w:val="0"/>"#);
    }
    let spacing = if st.compress_punctuation { "compressPunctuation" } else { "doNotCompress" };
    let no_kerning = if st.no_punctuation_kerning { "<w:noPunctuationKerning/>" } else { "" };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"{W_NS}\"><w:defaultTabStop w:val=\"{tab}\"/>{no_kerning}<w:characterSpacingControl w:val=\"{spacing}\"/><w:compat>{compat}</w:compat></w:settings>"
    )
}

fn core_xml(doc: &Document) -> String {
    let title = doc.title.as_deref().map(escape).unwrap_or_default();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{title}</dc:title><dc:creator>Quire</dc:creator></cp:coreProperties>"
    )
}

/// Serializes `doc` as a DOCX package.
pub fn write(doc: &Document) -> Result<Vec<u8>, Error> {
    ONE_SIZE.with(|o| o.set(doc.styles.default_chars.cs_size.is_none()));
    let mut loose = HashSet::new();
    let notes = doc.footnotes.iter().chain(doc.endnotes.iter()).map(|n| &n.blocks);
    let stories = std::iter::once(&doc.body).chain(doc.header_footers.iter().map(|h| &h.blocks)).chain(notes).chain(doc.comments.iter().map(|c| &c.blocks));
    for blocks in stories {
        let mut open = Vec::new();
        loose_fields(blocks, &mut open, &mut loose);
        loose.extend(open);
    }
    LOOSE_FIELDS.set(loose);
    let paragraphs = doc.stories().into_iter().flat_map(|s| doc.para_paths(s).into_iter().filter_map(move |path| doc.para(s, &path)));
    COMMENT_REFS.set(if doc.comments.is_empty() { HashSet::new() } else { paragraphs.flat_map(|p| &p.objects).filter_map(|o| if let Inline::CommentRef(id) = o { Some(*id) } else { None }).collect() });
    let src = Package::from_document(doc);
    let main = src.as_ref().map(|p| p.main.clone()).unwrap_or_else(|| "word/document.xml".into());
    let word_dir = main.rsplit_once('/').map_or("word".to_owned(), |(d, _)| d.to_owned());
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut content_overrides: BTreeMap<String, String> = BTreeMap::new();

    // A part whose content hasn't changed since it was read is saved as it was.
    let original = doc.preserved.original.as_deref().filter(|_| src.is_some());
    let as_read = |ty: &str, path: &str, same: &dyn Fn(&Document) -> bool| -> Option<Vec<u8>> {
        let p = src.as_ref()?;
        let known = p.rels_of(&main).iter().any(|r| r.ty == ty && !r.external && p.resolve(&main, &r.target) == path);
        original.filter(|o| known && same(o)).and_then(|_| p.raw(path)).map(|raw| raw.to_vec())
    };

    // Document relationships: keep the source's, minus what we regenerate.
    // Keep REL_HYPERLINK so preserved DrawingML (<a:hlinkClick>, <a1611:picAttrSrcUrl>) and
    // shape textbox (<w:hyperlink>) r:id references stay valid; add_rel deduplicates matching links.
    let mut ctx = Ctx {
        doc,
        rels: src.as_ref().map(|p| p.rels_of(&main)).unwrap_or_default().into_iter().filter(|r| !super::REGENERATED.contains(&r.ty.as_str())).collect(),
        next_rel: 0,
        media_rids: BTreeMap::new(),
        used_media: HashSet::new(),
        hf_rids: Vec::new(),
        drawing_id: 1000,
        in_note: false,
    };
    // Reserve imported IDs before allocating new ones. Only keep bindings
    // actually requested by this save (a header or list may have gone away).
    let mut unused = HashSet::new();
    for (ty, target, id) in &doc.preserved.document_part_ids {
        if !id.is_empty() && !ctx.rels.iter().any(|r| r.id == *id) {
            ctx.rels.push(Rel { ty: ty.clone(), target: target.clone(), id: id.clone(), external: false });
            unused.insert(id.clone());
        }
    }
    let mut part_rel = |ctx: &mut Ctx<'_>, ty: &str, target: &str| {
        let id = ctx.add_rel(ty, target, false);
        unused.remove(&id);
        id
    };
    // Existing image relationships are reused for the same media.
    if let Some(p) = &src {
        for r in &ctx.rels.clone() {
            if r.ty == REL_IMAGE && !r.external {
                let path = p.resolve(&main, &r.target);
                let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
                ctx.media_rids.entry(name).or_insert_with(|| r.id.clone());
            }
        }
    }
    // Headers and footers.
    let mut old_hf_parts: HashSet<String> = HashSet::new();
    if let Some(p) = &src {
        for r in p.rels_of(&main) {
            if r.ty == REL_HEADER || r.ty == REL_FOOTER {
                old_hf_parts.insert(p.resolve(&main, &r.target));
            }
        }
    }
    let mut hf_written = Vec::new();
    for (i, hf) in doc.header_footers.iter().enumerate() {
        let (kind_name, ty, ct) = match hf.kind {
            HfKind::Header => ("header", REL_HEADER, CT_HEADER),
            HfKind::Footer => ("footer", REL_FOOTER, CT_FOOTER),
        };
        let path = doc
            .preserved
            .hf_paths
            .get(i)
            .filter(|p| !p.is_empty())
            .map(|p| p.to_string())
            .unwrap_or_else(|| format!("{word_dir}/{kind_name}{}.xml", i + 1));
        let target = path.strip_prefix(&format!("{word_dir}/")).unwrap_or(&path).to_owned();
        let rid = part_rel(&mut ctx, ty, &target);
        ctx.hf_rids.push((rid, path.clone()));
        hf_written.push((i, path, ct));
    }
    for (i, path, ct) in hf_written {
        let hf = &doc.header_footers[i];
        // Leave untouched stories and their local relationships for the
        // package copy pass. A body edit must not normalize field codes or
        // discard header markup the editor does not understand.
        if doc.preserved.hf_paths.get(i).is_some_and(|p| **p == path)
            && doc.preserved.original_header_footers.get(i) == Some(hf)
            && src.as_ref().is_some_and(|p| p.raw(&path).is_some())
        {
            old_hf_parts.remove(&path);
            content_overrides.insert(format!("/{path}"), ct.into());
            continue;
        }
        // Each header part has its own relationships (images, links).
        let mut sub = Ctx {
            doc,
            rels: src.as_ref().map(|p| p.rels_of(&path)).unwrap_or_default(),
            next_rel: 0,
            media_rids: BTreeMap::new(),
            used_media: HashSet::new(),
            hf_rids: Vec::new(),
            drawing_id: 100_000 * (i as u32 + 1),
            in_note: false,
        };
        if let Some(p) = &src {
            for r in sub.rels.clone() {
                if r.ty == REL_IMAGE {
                    let rp = p.resolve(&path, &r.target);
                    sub.media_rids.insert(rp.rsplit('/').next().unwrap_or(&rp).to_owned(), r.id.clone());
                }
            }
        }
        let tag = if hf.kind == HfKind::Header { "w:hdr" } else { "w:ftr" };
        let mut body = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<{tag}{}>", xml::all_ooxml_decls());
        write_blocks(&mut sub, &hf.blocks, "", false, &mut body);
        if hf.blocks.is_empty() {
            body.push_str("<w:p/>");
        }
        write!(body, "</{tag}>").ok();
        ctx.used_media.extend(sub.used_media.iter().cloned());
        files.insert(path.clone(), body.into_bytes());
        if !sub.rels.is_empty() {
            write_rels(&mut files, src.as_ref(), &path, &sub.rels);
        }
        content_overrides.insert(format!("/{path}"), ct.into());
        old_hf_parts.remove(&path);
    }

    // The document body.
    let mut body = String::with_capacity(64 * 1024);
    body.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    body.push_str(&document_root(doc));
    if let Some(bg) = doc.settings.background {
        let theme = doc.settings.background_theme.as_deref().unwrap_or_default();
        if let Some(vml) = &doc.settings.background_vml {
            write!(body, "<w:background w:color=\"{}\"{theme}>{vml}</w:background>", bg.hex()).ok();
        } else {
            write!(body, "<w:background w:color=\"{}\"{theme}/>", bg.hex()).ok();
        }
    }
    body.push_str("<w:body>");
    write_blocks(&mut ctx, &doc.body, "", true, &mut body);
    let fs = sect_xml(&mut ctx, &doc.final_section);
    body.push_str(&fs);
    body.push_str("</w:body></w:document>");
    let same = original.is_some_and(|o| {
        let background = |d: &Document| (d.settings.background, d.settings.background_theme.clone(), d.settings.background_vml.clone());
        o.body == doc.body && o.final_section == doc.final_section && background(o) == background(doc)
    });
    let as_it_was = src.as_ref().filter(|_| same).and_then(|p| p.raw(&main)).map(|raw| raw.to_vec());
    let untouched = as_it_was.is_some();
    let bytes = as_it_was.unwrap_or_else(|| body.into_bytes());
    files.insert(main.clone(), bytes);
    content_overrides.insert(format!("/{main}"), CT_DOCUMENT.into());

    // Styles, numbering, notes, comments.
    let styles_path = format!("{word_dir}/styles.xml");
    let styles = as_read(REL_STYLES, &styles_path, &|o| o.styles == doc.styles);
    files.insert(styles_path.clone(), styles.unwrap_or_else(|| styles_xml(doc).into_bytes()));
    part_rel(&mut ctx, REL_STYLES, "styles.xml");
    content_overrides.insert(format!("/{styles_path}"), CT_STYLES.into());
    // Imported documents can carry font substitutions without an original DOCX font table.
    // Preserve existing font tables verbatim, including embedded font relationships.
    if !(doc.font_alts.is_empty() && doc.listed_fonts.is_empty()) && !ctx.rels.iter().any(|r| r.ty == REL_FONT_TABLE) {
        let path = format!("{word_dir}/fontTable.xml");
        let mut xml = format!("<w:fonts xmlns:w=\"{W_NS}\" xmlns:r=\"{R_NS}\">");
        let alt = |name: &str| doc.font_alts.iter().find(|(n, _)| **n == *name).map(|(_, a)| format!("<w:altName w:val=\"{}\"/>", escape(a))).unwrap_or_default();
        let mut font_rels = Vec::new();
        for f in doc.listed_fonts.iter() {
            let family = if f.roman { "roman" } else { "swiss" };
            write!(xml, "<w:font w:name=\"{}\">{}<w:charset w:val=\"{:02X}\"/><w:family w:val=\"{family}\"/>", escape(&f.name), alt(&f.name), f.charset).ok();
            let mut own: Vec<_> = doc.embedded_fonts.iter().filter(|e| e.family == f.name).map(|e| (font_style(&e.data), &e.data)).collect();
            own.sort_by_key(|e| e.0);
            own.dedup_by_key(|e| e.0);
            for (style, data) in own {
                let n = font_rels.len() + 1;
                let tag = ["Regular", "Bold", "Italic", "BoldItalic"][style];
                write!(xml, "<w:embed{tag} r:id=\"rId{n}\" w:fontKey=\"{{51554952-4546-4F4E-8453-51554952452E}}\"/>").ok();
                // §17.8.1: the first 32 bytes are XORed with the key's bytes from the last to the first.
                let key = 0x51554952_4546_4F4E_8453_51554952452E_u128.to_le_bytes();
                let mut data = data.to_vec();
                data.iter_mut().take(32).zip(key.iter().cycle()).for_each(|(b, k)| *b ^= k);
                files.insert(format!("{word_dir}/fonts/font{n}.odttf"), data);
                font_rels.push(Rel { id: format!("rId{n}"), ty: REL_FONT.into(), target: format!("fonts/font{n}.odttf"), external: false });
            }
            xml.push_str("</w:font>");
        }
        if !font_rels.is_empty() {
            write_rels(&mut files, src.as_ref(), &path, &font_rels);
        }
        for (name, _) in doc.font_alts.iter().filter(|(n, _)| !doc.listed_fonts.iter().any(|f| f.name == *n)) {
            write!(xml, "<w:font w:name=\"{}\">{}</w:font>", escape(name), alt(name)).ok();
        }
        xml.push_str("</w:fonts>");
        files.insert(path.clone(), xml.into_bytes());
        ctx.add_rel(REL_FONT_TABLE, "fontTable.xml", false);
        content_overrides.insert(format!("/{path}"), CT_FONT_TABLE.into());
    }
    // (A DOCX keeps its own.)
    if !doc.settings.divs.is_empty() && !ctx.rels.iter().any(|r| r.ty == REL_WEB_SETTINGS) {
        let path = format!("{word_dir}/webSettings.xml");
        let xml = format!("<w:webSettings xmlns:w=\"{W_NS}\">{}</w:webSettings>", divs_xml("w:divs", &doc.settings.divs, None));
        files.insert(path.clone(), xml.into_bytes());
        ctx.add_rel(REL_WEB_SETTINGS, "webSettings.xml", false);
        content_overrides.insert(format!("/{path}"), CT_WEB_SETTINGS.into());
    }
    if !doc.numbering.nums.is_empty() || !doc.numbering.abstracts.is_empty() {
        let p = format!("{word_dir}/numbering.xml");
        if let Some(raw) = as_read(REL_NUMBERING, &p, &|o| o.numbering == doc.numbering) {
            files.insert(p.clone(), raw);
        } else {
            let mut sub = Ctx { doc, rels: src.as_ref().map(|s| s.rels_of(&p)).unwrap_or_default(), next_rel: 0, media_rids: BTreeMap::new(), used_media: HashSet::new(), hf_rids: Vec::new(), drawing_id: 900_000, in_note: false };
            let bullets = picture_bullets_xml(&mut sub, &doc.numbering);
            files.insert(p.clone(), numbering_xml(&doc.numbering, &bullets).into_bytes());
            if !bullets.is_empty() {
                write_rels(&mut files, src.as_ref(), &p, &sub.rels);
                ctx.used_media.extend(sub.used_media);
            }
        }
        part_rel(&mut ctx, REL_NUMBERING, "numbering.xml");
        content_overrides.insert(format!("/{p}"), CT_NUMBERING.into());
    }
    for (notes, name, ty, ct, tag) in [
        (&doc.footnotes, "footnotes.xml", REL_FOOTNOTES, CT_FOOTNOTES, "footnote"),
        (&doc.endnotes, "endnotes.xml", REL_ENDNOTES, CT_ENDNOTES, "endnote"),
    ] {
        let p = format!("{word_dir}/{name}");
        let source = src.as_ref().and_then(|s| s.raw(&p)).map(|b| b.to_vec());
        if notes.is_empty() && source.is_none() {
            continue;
        }
        if let Some(raw) = as_read(ty, &p, &|o| if tag == "footnote" { o.footnotes == doc.footnotes } else { o.endnotes == doc.endnotes }) {
            files.insert(p.clone(), raw);
            part_rel(&mut ctx, ty, name);
            content_overrides.insert(format!("/{p}"), ct.into());
            continue;
        }
        let mut sub = Ctx { doc, rels: src.as_ref().map(|s| s.rels_of(&p)).unwrap_or_default(), next_rel: 0, media_rids: BTreeMap::new(), used_media: HashSet::new(), hf_rids: Vec::new(), drawing_id: 900_000, in_note: true };
        let x = notes_xml(&mut sub, tag, notes, source.as_deref());
        files.insert(p.clone(), x.into_bytes());
        if !sub.rels.is_empty() {
            write_rels(&mut files, src.as_ref(), &p, &sub.rels);
        }
        ctx.used_media.extend(sub.used_media);
        part_rel(&mut ctx, ty, name);
        content_overrides.insert(format!("/{p}"), ct.into());
    }
    if !doc.comments.is_empty() {
        let p = format!("{word_dir}/comments.xml");
        let mut sub = Ctx {
            doc,
            rels: src.as_ref().map(|s| s.rels_of(&p)).unwrap_or_default(),
            next_rel: 0,
            media_rids: BTreeMap::new(),
            used_media: HashSet::new(),
            hf_rids: Vec::new(),
            drawing_id: 900_000,
            in_note: false,
        };
        if let Some(sp) = &src {
            for r in sub.rels.clone() {
                if r.ty == REL_IMAGE && !r.external {
                    let rp = sp.resolve(&p, &r.target);
                    sub.media_rids.insert(rp.rsplit('/').next().unwrap_or(&rp).to_owned(), r.id.clone());
                }
            }
        }
        files.insert(p.clone(), comments_xml(&mut sub, &doc.comments).into_bytes());
        if !sub.rels.is_empty() {
            write_rels(&mut files, src.as_ref(), &p, &sub.rels);
        }
        ctx.used_media.extend(sub.used_media);
        part_rel(&mut ctx, REL_COMMENTS, "comments.xml");
        content_overrides.insert(format!("/{p}"), CT_COMMENTS.into());
        // Threads and resolved state; an existing part (any name) is replaced.
        let ext_target = ctx.rels.iter().find(|r| r.ty == REL_COMMENTS_EXT).map(|r| r.target.clone()).unwrap_or_else(|| "commentsExtended.xml".into());
        let ext_path = format!("{word_dir}/{ext_target}");
        files.insert(ext_path.clone(), comments_ext_xml(&doc.comments).into_bytes());
        ctx.add_rel(REL_COMMENTS_EXT, &ext_target, false);
        content_overrides.insert(format!("/{ext_path}"), "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml".into());
        // Synchronize modern Word 2019+/365 `commentsIds.xml` and `commentsExtensible.xml` when present or populated.
        if let Some(ids_target) = ctx.rels.iter().find(|r| r.ty == REL_COMMENTS_IDS).map(|r| r.target.clone()).or_else(|| doc.comments.iter().any(|c| c.durable_id.is_some()).then(|| "commentsIds.xml".into())) {
            let ids_path = format!("{word_dir}/{ids_target}");
            files.insert(ids_path.clone(), comments_ids_xml(&doc.comments).into_bytes());
            ctx.add_rel(REL_COMMENTS_IDS, &ids_target, false);
            content_overrides.insert(format!("/{ids_path}"), "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsIds+xml".into());
        }
        if let Some(cex_target) = ctx.rels.iter().find(|r| r.ty == REL_COMMENTS_EXTENSIBLE).map(|r| r.target.clone()).or_else(|| doc.comments.iter().any(|c| c.date_utc.is_some()).then(|| "commentsExtensible.xml".into())) {
            let cex_path = format!("{word_dir}/{cex_target}");
            files.insert(cex_path.clone(), comments_extensible_xml(&doc.comments).into_bytes());
            ctx.add_rel(REL_COMMENTS_EXTENSIBLE, &cex_target, false);
            content_overrides.insert(format!("/{cex_path}"), "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtensible+xml".into());
        }
    }
    // Settings: the source's verbatim, or a minimal one; a page colour needs Word told to show it.
    if let Some(r) = ctx.rels.iter().find(|r| r.ty == REL_SETTINGS).cloned() {
        let path = src.as_ref().map(|p| p.resolve(&main, &r.target)).unwrap_or_default();
        if let Some(raw) = src.as_ref().and_then(|p| p.raw(&path)) {
            let x = String::from_utf8_lossy(raw).into_owned();
            let patched = patch_settings(&x, doc, false);
            if patched != x {
                files.insert(path, patched.into_bytes());
            }
        }
    } else {
        let p = format!("{word_dir}/settings.xml");
        let x = patch_settings(&default_settings(doc), doc, true);
        files.insert(p.clone(), x.into_bytes());
        ctx.add_rel(REL_SETTINGS, "settings.xml", false);
        content_overrides.insert(format!("/{p}"), CT_SETTINGS.into());
    }
    assign_shape_ids(&mut files)?;
    // Media.
    for m in doc.media.iter().filter(|m| *m.name != *super::background::TILE && !m.name.starts_with(super::pattern::PREFIX) && !m.name.starts_with(OLE_PRINT_PREFIX)) {
        files.insert(format!("{word_dir}/media/{}", m.name), m.data.to_vec());
    }
    ctx.rels.retain(|r| untouched || !unused.contains(&r.id));
    write_rels(&mut files, src.as_ref(), &main, &ctx.rels);

    // Package-level parts.
    if src.as_ref().is_none_or(|p| p.raw("_rels/.rels").is_none()) {
        files.insert("docProps/core.xml".into(), core_xml(doc).into_bytes());
        content_overrides.insert("/docProps/core.xml".into(), CT_CORE.into());
        files.insert(
            "docProps/app.xml".into(),
            b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>Quire</Application></Properties>".to_vec(),
        );
        content_overrides.insert("/docProps/app.xml".into(), CT_APP.into());
        let root_rels = vec![
            Rel { id: "rId1".into(), ty: REL_DOCUMENT.into(), target: main.clone(), external: false },
            Rel { id: "rId2".into(), ty: REL_CORE.into(), target: "docProps/core.xml".into(), external: false },
            Rel { id: "rId3".into(), ty: REL_APP.into(), target: "docProps/app.xml".into(), external: false },
        ];
        files.insert("_rels/.rels".into(), rels_xml(&root_rels).into_bytes());
    }
    // Patch any DOCX chart parts whose cached data was edited in-app.
    for story in doc.stories() {
        for path in doc.para_paths(story) {
            if let Some(p) = doc.para(story, &path) {
                for obj in &p.objects {
                    if let Inline::Shape(d) = obj
                        && let Some(cd) = &d.chart_data
                        && cd.dirty
                        && let Some(part_path) = &cd.part_path
                    {
                        let xml = chart_space_xml(&cd.kind, &cd.title, &cd.categories, &cd.series);
                        files.insert(part_path.trim_start_matches('/').to_owned(), xml.into_bytes());
                    }
                }
            }
        }
    }
    // Everything else from the source, verbatim.
    let mut defaults: BTreeMap<String, String> = BTreeMap::new();
    let mut original_overrides = BTreeMap::new();
    let mut original_types = None;
    if let Some(p) = &src {
        if let Some(raw) = p.raw("[Content_Types].xml")
            && let Ok(ct) = xml::parse(raw)
        {
            for e in ct.elements() {
                match e.local() {
                    "Default" => {
                        if let (Some(x), Some(c)) = (e.attr("Extension"), e.attr("ContentType")) {
                            defaults.insert(x.to_ascii_lowercase(), c.to_owned());
                        }
                    }
                    "Override" => {
                        if let (Some(n), Some(c)) = (e.attr("PartName"), e.attr("ContentType")) {
                            original_overrides.entry(n.to_owned()).or_insert_with(|| c.to_owned());
                        }
                    }
                    _ => {}
                }
            }
            for (n, c) in &original_overrides {
                content_overrides.entry(n.clone()).or_insert_with(|| c.clone());
            }
            if ct.local() == "Types" && ct.elements().count() == defaults.len() + original_overrides.len()
                && raw.windows(CT_NAMESPACE.len()).any(|s| s == CT_NAMESPACE.as_bytes()) {
                original_types = Some(&raw[..]);
            }
        }
        for (path, data) in &p.parts {
            let path = path.trim_start_matches('/');
            if path == "[Content_Types].xml" || files.contains_key(path) || old_hf_parts.contains(path) {
                continue;
            }
            // Old header/footer relationship files go with their parts.
            if old_hf_parts.iter().any(|h| Package::rels_path(h) == path) {
                continue;
            }
            files.insert(path.to_owned(), data.to_vec());
        }
    }
    // A text edit doesn't require new defaults for unused media formats. Keep
    // the original manifest, including its spelling and order, while it covers
    // every output part and none of its overrides have changed or gone stale.
    content_overrides.retain(|name, _| files.contains_key(name.trim_start_matches('/')));
    let original_types = original_types.filter(|_| {
        content_overrides == original_overrides && files.keys().all(|path| {
            path.rsplit_once('.').is_some_and(|(_, ext)| defaults.contains_key(&ext.to_ascii_lowercase()))
                || content_overrides.contains_key(&format!("/{path}"))
        })
    });
    let generated;
    let types = match original_types {
        Some(raw) => raw,
        None => {
            generated = content_types_xml(defaults, content_overrides);
            generated.as_bytes()
        }
    };

    // Zip: content types first, as Office expects.
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zw.start_file("[Content_Types].xml", opts).map_err(|e| Error::Format(e.to_string()))?;
        zw.write_all(types).map_err(Error::Io)?;
        for (path, data) in &files {
            let stored = path.ends_with(".png") || path.ends_with(".jpg") || path.ends_with(".jpeg");
            let o = if stored { opts.compression_method(zip::CompressionMethod::Stored) } else { opts };
            zw.start_file(path.as_str(), o).map_err(|e| Error::Format(e.to_string()))?;
            zw.write_all(data).map_err(Error::Io)?;
        }
        zw.finish().map_err(|e| Error::Format(e.to_string()))?;
    }
    Ok(buf.into_inner())
}

const CT_NAMESPACE: &str = "http://schemas.openxmlformats.org/package/2006/content-types";

pub(super) fn content_types_xml(mut defaults: BTreeMap<String, String>, content_overrides: BTreeMap<String, String>) -> String {
    for (ext, ct) in [
        ("rels", "application/vnd.openxmlformats-package.relationships+xml"),
        ("xml", "application/xml"),
        ("png", "image/png"),
        ("jpeg", "image/jpeg"),
        ("jpg", "image/jpeg"),
        ("gif", "image/gif"),
        ("bmp", "image/bmp"),
        ("svg", "image/svg+xml"),
        ("webp", "image/webp"),
        ("tif", "image/tiff"),
        ("tiff", "image/tiff"),
        ("emf", "image/x-emf"),
        ("wmf", "image/x-wmf"),
        ("odttf", "application/vnd.openxmlformats-officedocument.obfuscatedFont"),
    ] {
        defaults.entry(ext.into()).or_insert_with(|| ct.into());
    }
    let mut ct = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"{CT_NAMESPACE}\">");
    for (e, c) in &defaults {
        write!(ct, "<Default Extension=\"{}\" ContentType=\"{}\"/>", escape(e), escape(c)).ok();
    }
    for (n, c) in &content_overrides {
        write!(ct, "<Override PartName=\"{}\" ContentType=\"{}\"/>", escape(n), escape(c)).ok();
    }
    ct.push_str("</Types>");

    ct
}
