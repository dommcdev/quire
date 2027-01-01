//! ODT → model.

use std::collections::HashMap;
use std::sync::Arc;

use quire_model::numbering::*;
use quire_model::style::*;
use quire_model::units::parse_length_twips;
use quire_model::*;

use super::{from_odf_style_id, parse_color};
use crate::Error;
use crate::xml::{self, El, Node};

pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    let parts: HashMap<String, Blob> = crate::lazy_zip_parts(bytes)?.into_iter().collect();
    let content = parts.get("content.xml").ok_or_else(|| Error::Format("no content.xml".into()))?;
    let content = xml::parse(content).map_err(|e| Error::Format(e.0))?;
    let styles = parts.get("styles.xml").and_then(|b| xml::parse(b).ok());
    let mut r = Reader { parts: &parts, auto: HashMap::new(), named: HashMap::new(), default_graphic: None, lists: HashMap::new(), doc: Document::default(), list_ids: HashMap::new(), page_layouts: HashMap::new(), masters: HashMap::new(), note_id: 0, comment_id: 0, regions: HashMap::new(), insert_rev: None, in_list_header: false, in_body: false, break_after: false, breaks: Vec::new() };
    r.doc.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), Vec::new()));
    r.doc.numbering = Arc::new(Numbering::default());
    if let Some(st) = &styles {
        if let Some(fs) = st.child("office:styles") {
            r.read_named_styles(fs);
        }
        if let Some(a) = st.child("office:automatic-styles") {
            r.read_auto_styles(a);
        }
    }
    if let Some(a) = content.child("office:automatic-styles") {
        r.read_auto_styles(a);
    }
    // Any hyphenated paragraph turns on Word's automatic hyphenation (the rest suppress it).
    Arc::make_mut(&mut r.doc.settings).auto_hyphenation = r.named.values().chain(r.auto.values()).any(|s| s.para.suppress_auto_hyphens == Some(false));
    r.build_stylesheet();
    // Word draws a symbol-set OpenSymbol (LibreOffice's bullet font, which it lacks) in Segoe UI
    // Symbol (measured in Word).
    let faces = [styles.as_ref().and_then(|s| s.child("office:font-face-decls")), content.child("office:font-face-decls")];
    if faces.iter().flatten().flat_map(|d| d.children_named("style:font-face")).any(|f| f.attr("style:name") == Some("OpenSymbol") && f.attr("style:font-charset") == Some("x-symbol")) {
        r.doc.font_alts = Arc::new(vec![(Arc::from("OpenSymbol"), Arc::from("Segoe UI Symbol"))]);
    }
    r.doc.listed_fonts = Arc::new(
        faces
            .iter()
            .flatten()
            .flat_map(|d| d.children_named("style:font-face"))
            .filter_map(|f| Some(ListedFont { name: f.attr("style:name")?.into(), roman: f.attr("style:font-family-generic") == Some("roman"), charset: 0 }))
            .collect(),
    );
    if let Some(st) = &styles
        && let Some(ms) = st.child("office:master-styles")
    {
        r.read_masters(ms);
    }
    let text = content.child("office:body").and_then(|b| b.child("office:text")).ok_or_else(|| Error::Format("no office:text".into()))?;
    // Tracked changes: insertions are bracketed in the text, deletions' text kept here.
    if let Some(tc) = text.child("text:tracked-changes") {
        for (n, reg) in tc.children_named("text:changed-region").enumerate() {
            let Some(id) = reg.attr("text:id").or_else(|| reg.attr("xml:id")) else { continue };
            let (kind, el) = match (reg.child("text:insertion"), reg.child("text:deletion")) {
                (Some(i), _) => (RevKind::Insert, i),
                (None, Some(d)) => (RevKind::Delete, d),
                _ => continue,
            };
            let info = el.child("office:change-info");
            let author = info.and_then(|i| i.child("dc:creator")).map(|c| c.text()).unwrap_or_default();
            let date = info.and_then(|i| i.child("dc:date")).map(|c| c.text());
            let deleted: Vec<String> = el.elements().filter(|e| matches!(e.name.as_str(), "text:p" | "text:h")).map(|p| p.text()).collect();
            r.regions.insert(id.to_owned(), (Arc::new(Revision { kind, id: n as u32 + 1, author: author.into(), date: date.map(Into::into) }), deleted));
        }
    }
    let mut blocks = Vec::new();
    r.in_body = true;
    r.read_blocks(text, &mut blocks, None);
    if blocks.is_empty() {
        blocks.push(Block::para(Paragraph::default()));
    }
    r.doc.body = r.into_sections(blocks);
    if let Some(meta) = parts.get("meta.xml").and_then(|b| xml::parse(b).ok()) {
        r.doc.title = meta.find("dc:title").map(|t| t.text()).filter(|t| !t.trim().is_empty()).map(Into::into);
    }
    let mut doc = r.doc;
    doc.preserved = Arc::new(Preserved { format: SourceFormat::Odt, ..Default::default() });
    doc.styles_changed();
    Ok(doc)
}

/// A style as ODF defines it, before resolving into our model.
#[derive(Clone, Default)]
struct OdfStyle {
    family: String,
    /// A graphic style's properties (frames: placement, wrapping, crop, colour).
    graphic: Option<El>,
    parent: Option<String>,
    display: Option<String>,
    next: Option<String>,
    para: ParaProps,
    chars: CharProps,
    /// The master page it starts, and the number of its first page.
    master_page: Option<String>,
    page_number: Option<Option<u32>>,
    break_after: Option<String>,
    list_style: Option<String>,
    table: TableProps,
    cell: CellProps,
    column_width: Option<i32>,
    row_height: Option<(i32, bool)>,
    outline: Option<u8>,
}

struct Reader<'a> {
    parts: &'a HashMap<String, Blob>,
    auto: HashMap<String, OdfStyle>,
    named: HashMap<String, OdfStyle>,
    /// The default graphic style's properties.
    default_graphic: Option<El>,
    lists: HashMap<String, El>,
    doc: Document,
    /// List style name → numId.
    list_ids: HashMap<String, i32>,
    page_layouts: HashMap<String, Section>,
    masters: HashMap<String, Master>,
    note_id: u32,
    comment_id: u32,
    /// Tracked changes by id: the suggestion, and the paragraph texts a deletion took out.
    regions: HashMap<String, (Arc<Revision>, Vec<String>)>,
    /// The suggested insertion the text being read is part of.
    insert_rev: Option<Arc<Revision>>,
    /// Reading a `text:list-header` (an unnumbered list item).
    in_list_header: bool,
    /// Reading the document's own text, not a table's, a note's or a frame's.
    in_body: bool,
    /// The last paragraph read ends its page.
    break_after: bool,
    /// Where master pages start: the block, the master and its first page's number.
    breaks: Vec<(usize, String, Option<u32>)>,
}

/// A master page: its page layout, the master that follows its first page, and its headers and
/// footers.
#[derive(Clone, Default)]
struct Master {
    layout: String,
    next: Option<String>,
    header: HfRefs,
    footer: HfRefs,
}

fn len(e: &El, a: &str) -> Option<i32> {
    e.attr(a).and_then(parse_length_twips)
}

fn border_of(v: &str) -> Option<Border> {
    // "0.5pt solid #000000"
    let v = v.trim();
    if v == "none" || v.is_empty() {
        return None;
    }
    let mut width = 0.5f32;
    let mut style = BorderStyle::Single;
    let mut color = Color::Auto;
    for part in v.split_whitespace() {
        if let Some(t) = parse_length_twips(part) {
            width = t as f32 / 20.0;
        } else if part.starts_with('#') {
            color = parse_color(part).map_or(Color::Auto, Color::Rgb);
        } else {
            style = match part {
                "double" => BorderStyle::Double,
                "dotted" => BorderStyle::Dotted,
                "dashed" => BorderStyle::Dashed,
                "none" | "hidden" => BorderStyle::None,
                _ => BorderStyle::Single,
            };
        }
    }
    Some(Border { style, size: (width * 8.0).round().clamp(2.0, 96.0) as u16, space: 0, color })
}

impl Reader<'_> {
    fn read_style(&self, s: &El) -> OdfStyle {
        let mut o = OdfStyle {
            family: s.attr("style:family").unwrap_or("paragraph").to_owned(),
            parent: s.attr("style:parent-style-name").map(str::to_owned),
            display: s.attr("style:display-name").map(str::to_owned),
            next: s.attr("style:next-style-name").map(str::to_owned),
            master_page: s.attr("style:master-page-name").filter(|m| !m.is_empty()).map(str::to_owned),
            list_style: s.attr("style:list-style-name").filter(|m| !m.is_empty()).map(str::to_owned),
            outline: s.attr("style:default-outline-level").and_then(|v| v.parse::<u8>().ok()).filter(|v| *v > 0).map(|v| v - 1),
            ..Default::default()
        };
        o.graphic = s.child("style:graphic-properties").cloned();
        if let Some(p) = s.child("style:paragraph-properties") {
            read_para_props(p, &mut o.para);
            o.page_number = p.attr("style:page-number").map(|n| n.parse().ok());
            o.break_after = p.attr("fo:break-after").map(str::to_owned);
            if p.attr("fo:break-before") == Some("page") {
                o.para.page_break_before = Some(true);
            }
        }
        if let Some(t) = s.child("style:text-properties") {
            read_text_props(t, &mut o.chars);
            // Hyphenation is per paragraph in Word (`w:suppressAutoHyphens`).
            if let Some(h) = t.attr("fo:hyphenate") {
                o.para.suppress_auto_hyphens = Some(h != "true");
            }
        }
        if let Some(t) = s.child("style:table-properties") {
            if let Some(w) = len(t, "style:width") {
                o.table.width = TblWidth { w, kind: WidthType::Dxa };
            }
            o.table.align = match t.attr("table:align") {
                Some("center") => Some(Align::Center),
                Some("right") => Some(Align::Right),
                _ => None,
            };
            if let Some(m) = len(t, "fo:margin-left") {
                o.table.indent = Some(m);
            }
            o.table.shading = t.attr("fo:background-color").and_then(parse_color);
        }
        if let Some(c) = s.child("style:table-column-properties") {
            o.column_width = len(c, "style:column-width");
        }
        if let Some(c) = s.child("style:table-row-properties") {
            if let Some(h) = len(c, "style:min-row-height") {
                o.row_height = Some((h, false));
            } else if let Some(h) = len(c, "style:row-height") {
                o.row_height = Some((h, true));
            }
        }
        if let Some(c) = s.child("style:table-cell-properties") {
            o.cell.shading = c.attr("fo:background-color").and_then(parse_color).map(Some);
            let all = c.attr("fo:border").and_then(border_of);
            o.cell.borders = Borders {
                top: c.attr("fo:border-top").and_then(border_of).or(all),
                bottom: c.attr("fo:border-bottom").and_then(border_of).or(all),
                left: c.attr("fo:border-left").and_then(border_of).or(all),
                right: c.attr("fo:border-right").and_then(border_of).or(all),
                ..Default::default()
            };
            let pad = len(c, "fo:padding");
            o.cell.margins = Margins {
                top: len(c, "fo:padding-top").or(pad),
                bottom: len(c, "fo:padding-bottom").or(pad),
                left: len(c, "fo:padding-left").or(pad),
                right: len(c, "fo:padding-right").or(pad),
            };
            o.cell.v_align = match c.attr("style:vertical-align") {
                Some("middle") => VAlign::Center,
                Some("bottom") => VAlign::Bottom,
                _ => VAlign::Top,
            };
        }
        o
    }

    fn read_named_styles(&mut self, s: &El) {
        // Without `fo:widows` and `fo:orphans` lines may stand alone (Word goes by ODF's default).
        Arc::make_mut(&mut self.doc.styles).default_para.widow_control = Some(false);
        for e in s.elements() {
            match e.name.as_str() {
                "style:style" => {
                    if let Some(n) = e.attr("style:name") {
                        let st = self.read_style(e);
                        self.named.insert(n.to_owned(), st);
                    }
                }
                "style:default-style" if e.attr("style:family") == Some("graphic") => {
                    self.default_graphic = e.child("style:graphic-properties").cloned();
                }
                "style:default-style" if e.attr("style:family") == Some("paragraph") => {
                    let st = self.read_style(e);
                    if let Some(t) = e.child("style:paragraph-properties").and_then(|p| len(p, "style:tab-stop-distance")).filter(|t| *t > 0) {
                        Arc::make_mut(&mut self.doc.settings).default_tab = t;
                    }
                    let sheet = Arc::make_mut(&mut self.doc.styles);
                    sheet.default_para = ParaProps { widow_control: st.para.widow_control.or(Some(false)), ..st.para };
                    sheet.default_chars = st.chars;
                }
                "text:list-style" => {
                    if let Some(n) = e.attr("style:name") {
                        self.lists.insert(n.to_owned(), e.clone());
                    }
                }
                "text:outline-style" => {
                    self.lists.insert("__outline".into(), e.clone());
                }
                _ => {}
            }
        }
    }

    fn read_auto_styles(&mut self, s: &El) {
        for e in s.elements() {
            match e.name.as_str() {
                "style:style" => {
                    if let Some(n) = e.attr("style:name") {
                        let st = self.read_style(e);
                        self.auto.insert(n.to_owned(), st);
                    }
                }
                "text:list-style" => {
                    if let Some(n) = e.attr("style:name") {
                        self.lists.insert(n.to_owned(), e.clone());
                    }
                }
                "style:page-layout" => {
                    if let (Some(n), Some(p)) = (e.attr("style:name"), e.child("style:page-layout-properties")) {
                        let mut s = Section::default();
                        if let Some(w) = len(p, "fo:page-width") {
                            s.page_w = w;
                        }
                        if let Some(h) = len(p, "fo:page-height") {
                            s.page_h = h;
                        }
                        s.landscape = p.attr("style:print-orientation") == Some("landscape");
                        s.margin_top = len(p, "fo:margin-top").unwrap_or(1440);
                        s.margin_bottom = len(p, "fo:margin-bottom").unwrap_or(1440);
                        s.margin_left = len(p, "fo:margin-left").unwrap_or(1440);
                        s.margin_right = len(p, "fo:margin-right").unwrap_or(1440);
                        if let Some(c) = p.child("style:columns") {
                            s.columns = c.attr("fo:column-count").and_then(|v| v.parse().ok()).unwrap_or(1u16).max(1);
                            s.column_space = len(c, "fo:column-gap").unwrap_or(720);
                            s.column_sep = c.child("style:column-sep").is_some();
                        }
                        let all_b = p.attr("fo:border").and_then(border_of);
                        let pb = Borders {
                            top: p.attr("fo:border-top").and_then(border_of).or(all_b),
                            bottom: p.attr("fo:border-bottom").and_then(border_of).or(all_b),
                            left: p.attr("fo:border-left").and_then(border_of).or(all_b),
                            right: p.attr("fo:border-right").and_then(border_of).or(all_b),
                            ..Default::default()
                        };
                        if !pb.is_empty() {
                            s.page_borders = Some(PageBorders {
                                borders: pb,
                                offset_from: PageBorderOffset::Text,
                                first_page_only: false,
                                not_first_page: false,
                                back: false,
                            });
                        }
                        // ODF margins don't include the header. Word puts a header with a height at
                        // the top margin and the body below that height (not its spacing); one
                        // without a height at its default 0.5in, leaving the body at the margin
                        // (measured in Word).
                        let hdr = e.child("style:header-style").and_then(|h| h.child("style:header-footer-properties"));
                        if let Some(h) = hdr {
                            let min_h = len(h, "fo:min-height").unwrap_or(0);
                            if min_h > 0 {
                                s.header_dist = s.margin_top;
                                s.margin_top += min_h;
                            } else {
                                s.header_dist = 720;
                            }
                        }
                        let ftr = e.child("style:footer-style").and_then(|h| h.child("style:header-footer-properties"));
                        if let Some(f) = ftr {
                            let min_h = len(f, "fo:min-height").unwrap_or(0);
                            let gap = len(f, "fo:margin-top").unwrap_or(0);
                            s.footer_dist = s.margin_bottom;
                            s.margin_bottom += min_h + gap;
                        }
                        s.sanitize_geometry();
                        self.page_layouts.insert(n.to_owned(), s);
                    }
                }
                _ => {}
            }
        }
    }

    /// Turns ODF named paragraph/text styles into our style sheet.
    fn build_stylesheet(&mut self) {
        let mut styles = Vec::new();
        let names: Vec<String> = self.named.keys().cloned().collect();
        for n in names {
            let o = self.named[&n].clone();
            let kind = match o.family.as_str() {
                "paragraph" => StyleKind::Paragraph,
                "text" => StyleKind::Character,
                "table" => StyleKind::Table,
                _ => continue,
            };
            let id = from_odf_style_id(&n);
            let display = o.display.clone().unwrap_or_else(|| n.replace("_20_", " "));
            let mut st = Style::para(&id, &display);
            st.kind = kind;
            st.based_on = o.parent.as_deref().map(from_odf_style_id).map(Into::into);
            st.next = o.next.as_deref().map(from_odf_style_id).map(Into::into);
            st.para = o.para.clone();
            st.para.outline_level = st.para.outline_level.or(o.outline);
            st.chars = o.chars.clone();
            st.is_default = id == "Normal";
            st.q_format = true;
            if let Some(l) = &o.list_style
                && let Some(num) = self.list_num(l)
            {
                st.para.numbering = Some(Some(NumRef { num_id: num, level: 0 }));
            }
            styles.push(st);
        }
        // Every document needs a default paragraph style.
        if !styles.iter().any(|s| s.is_default) {
            let mut n = Style::para("Normal", "Normal");
            n.is_default = true;
            styles.push(n);
        }
        let defaults = (self.doc.styles.default_chars.clone(), self.doc.styles.default_para.clone());
        self.doc.styles = Arc::new(StyleSheet::new(defaults.0, defaults.1, styles));
    }

    /// The numbering instance for an ODF list style (created on first use).
    fn list_num(&mut self, name: &str) -> Option<i32> {
        if let Some(&id) = self.list_ids.get(name) {
            return Some(id);
        }
        let ls = self.lists.get(name)?.clone();
        let numbering = Arc::make_mut(&mut self.doc.numbering);
        let aid = numbering.abstracts.iter().map(|a| a.id).max().map_or(0, |m| m + 1);
        let mut levels = Vec::new();
        for (i, lvl) in ls.elements().enumerate() {
            let ilvl = lvl.attr("text:level").and_then(|v| v.parse::<u8>().ok()).unwrap_or(i as u8 + 1).saturating_sub(1).min(8);
            let (left, first) = lvl
                .child("style:list-level-properties")
                .map(|p| {
                    if let Some(a) = p.child("style:list-level-label-alignment") {
                        (len(a, "fo:margin-left").unwrap_or(720 * (ilvl as i32 + 1)), len(a, "fo:text-indent").unwrap_or(-360))
                    } else {
                        let space = len(p, "text:space-before").unwrap_or(0);
                        let width = len(p, "text:min-label-width").unwrap_or(0);
                        (space + width, -width)
                    }
                })
                .unwrap_or((720 * (ilvl as i32 + 1), -360));
            let mut level = match lvl.name.as_str() {
                "text:list-level-style-bullet" => {
                    let c = lvl.attr("text:bullet-char").unwrap_or("•");
                    Level::new(ilvl, NumFormat::Bullet, c, left, -first)
                }
                "text:list-level-style-number" | "text:outline-level-style" => {
                    let fmt = match lvl.attr("style:num-format").unwrap_or("1") {
                        "a" => NumFormat::LowerLetter,
                        "A" => NumFormat::UpperLetter,
                        "i" => NumFormat::LowerRoman,
                        "I" => NumFormat::UpperRoman,
                        "" => NumFormat::None,
                        _ => NumFormat::Decimal,
                    };
                    let display = lvl.attr("text:display-levels").and_then(|v| v.parse::<u8>().ok()).unwrap_or(1).clamp(1, ilvl + 1);
                    let mut t = lvl.attr("style:num-prefix").unwrap_or("").to_owned();
                    for l in (ilvl + 1 - display)..=ilvl {
                        if l > ilvl + 1 - display {
                            t.push('.');
                        }
                        t.push_str(&format!("%{}", l + 1));
                    }
                    t.push_str(lvl.attr("style:num-suffix").unwrap_or(""));
                    let mut lv = Level::new(ilvl, fmt, &t, left, -first);
                    lv.start = lvl.attr("text:start-value").and_then(|v| v.parse().ok()).unwrap_or(1);
                    lv
                }
                _ => continue,
            };
            // The label's character style (LibreOffice's "Bullet Symbols", "Numbering Symbols").
            if let Some(st) = lvl.attr("text:style-name").and_then(|n| self.named.get(n)) {
                level.chars = st.chars.clone();
            }
            if let Some(tp) = lvl.child("style:text-properties") {
                read_text_props(tp, &mut level.chars);
            }
            levels.push(level);
        }
        if levels.is_empty() {
            return None;
        }
        numbering.abstracts.push(AbstractNum { id: aid, levels, multi_level_type: None, style_link: None, num_style_link: None, source_xml: None });
        let nid = numbering.nums.iter().map(|n| n.id).max().map_or(1, |m| m + 1);
        numbering.nums.push(Num { id: nid, abstract_id: aid, overrides: Vec::new() });
        self.list_ids.insert(name.to_owned(), nid);
        Some(nid)
    }

    fn read_masters(&mut self, ms: &El) {
        for m in ms.children_named("style:master-page") {
            let Some(name) = m.attr("style:name") else { continue };
            let mut read = |kind: HfKind, tag: &str| {
                m.child(tag).filter(|h| h.attr("style:display") != Some("false")).map(|h| {
                    let mut b = Vec::new();
                    self.read_inner(h, &mut b);
                    if b.is_empty() {
                        b.push(Block::para(Paragraph::default()));
                    }
                    let hfs = Arc::make_mut(&mut self.doc.header_footers);
                    hfs.push(HeaderFooter { kind, blocks: b });
                    (hfs.len() - 1) as u32
                })
            };
            let mut refs = |kind: HfKind, tag: &str| HfRefs {
                default: read(kind, tag),
                first: read(kind, &format!("{tag}-first")),
                even: read(kind, &format!("{tag}-left")),
            };
            let (header, footer) = (refs(HfKind::Header, "style:header"), refs(HfKind::Footer, "style:footer"));
            let layout = m.attr("style:page-layout-name").unwrap_or("").to_owned();
            let next = m.attr("style:next-style-name").filter(|n| *n != name).map(str::to_owned);
            self.masters.insert(name.to_owned(), Master { layout, next, header, footer });
        }
    }

    /// The section master page `name` makes. A master with another next is that one's first page,
    /// on its own page layout throughout; what follows is blank if that has a next too (measured in
    /// Word).
    fn master_section(&self, name: &str, page_num_start: Option<u32>) -> Section {
        let Some(m) = self.masters.get(name) else { return Section::default() };
        let mut s = self.page_layouts.get(&m.layout).cloned().unwrap_or_default();
        (s.headers, s.footers) = (m.header, m.footer);
        if let Some(next) = m.next.as_ref().and_then(|n| self.masters.get(n)) {
            let (header, footer) = if next.next.is_none() { (next.header, next.footer) } else { Default::default() };
            s.headers = HfRefs { first: m.header.default, ..header };
            s.footers = HfRefs { first: m.footer.default, ..footer };
            s.title_page = true;
        }
        s.title_page |= s.headers.first.is_some() || s.footers.first.is_some();
        s.page_num_start = page_num_start;
        s
    }

    /// Splits the text into sections where master pages start; it opens on "Standard" (measured in
    /// Word).
    fn into_sections(&mut self, blocks: Vec<Block>) -> Vec<Block> {
        let mut breaks = std::mem::take(&mut self.breaks).into_iter().peekable();
        let mut sect = match breaks.next_if(|b| b.0 == 0) {
            Some((_, name, number)) => self.master_section(&name, number),
            None => self.master_section("Standard", None),
        };
        let mut out = Vec::with_capacity(blocks.len());
        for (i, b) in blocks.into_iter().enumerate() {
            if let Some((_, name, number)) = breaks.next_if(|b| b.0 == i) {
                if !matches!(out.last(), Some(Block::Para(_))) {
                    out.push(Block::para(Paragraph::default()));
                }
                let next = self.master_section(&name, number);
                if let Some(Block::Para(p)) = out.last_mut() {
                    Arc::make_mut(p).section = Some(Arc::new(std::mem::replace(&mut sect, next)));
                }
            }
            out.push(b);
        }
        if self.masters.values().any(|m| m.header.even.is_some() || m.footer.even.is_some()) {
            Arc::make_mut(&mut self.doc.settings).even_and_odd_headers = true;
        }
        self.doc.final_section = Arc::new(sect);
        out
    }

    // ---- content ------------------------------------------------------------------------------

    /// Paragraph properties of style `name`: an automatic style is direct formatting over its
    /// parent named style.
    fn para_style(&mut self, name: Option<&str>) -> (ParaProps, CharProps) {
        let Some(name) = name else { return Default::default() };
        if let Some(a) = self.auto.get(name).cloned() {
            let mut p = a.para.clone();
            p.style = a.parent.as_deref().map(from_odf_style_id).map(Into::into);
            if let Some(l) = &a.list_style
                && let Some(num) = self.list_num(l)
            {
                p.numbering = Some(Some(NumRef { num_id: num, level: 0 }));
            }
            return (p, a.chars);
        }
        let p = ParaProps { style: Some(from_odf_style_id(name).into()), ..Default::default() };
        (p, CharProps::default())
    }

    fn text_style(&self, name: Option<&str>) -> CharProps {
        let Some(name) = name else { return CharProps::default() };
        if let Some(a) = self.auto.get(name) {
            let mut c = a.chars.clone();
            if let Some(p) = &a.parent {
                c.style = Some(from_odf_style_id(p).into());
            }
            return c;
        }
        CharProps { style: Some(from_odf_style_id(name).into()), ..Default::default() }
    }

    /// The master page a paragraph of style `name` starts, and the number of its first page. Word
    /// only goes by automatic styles, though those get both from their parents too.
    fn starts_master(&self, name: Option<&str>) -> Option<(String, Option<u32>)> {
        let a = self.auto.get(name?)?;
        let mut parent = a.parent.as_ref().and_then(|p| self.named.get(p));
        let (mut master, mut number) = (a.master_page.as_ref(), a.page_number);
        for _ in 0..20 {
            let Some(p) = parent else { break };
            master = master.or(p.master_page.as_ref());
            number = number.or(p.page_number);
            parent = p.parent.as_ref().and_then(|p| self.named.get(p));
        }
        Some((master.filter(|m| self.masters.contains_key(*m))?.clone(), number.flatten()))
    }

    /// Starts `next` on a new page if the paragraph before it ends its page.
    fn end_page(&mut self, next: Option<&mut Block>) {
        let Some(mut next) = next.filter(|_| std::mem::take(&mut self.break_after)) else { return };
        while let Block::Table(t) = next {
            let cell = Arc::make_mut(t).rows.first_mut().and_then(|r| r.cells.first_mut());
            let Some(b) = cell.and_then(|c| c.blocks.first_mut()) else { return };
            next = b;
        }
        if let Block::Para(p) = next {
            Arc::make_mut(p).props.page_break_before = Some(true);
        }
    }

    /// Reads the blocks of a table cell, a note, a frame, a header or a footer.
    fn read_inner(&mut self, parent: &El, out: &mut Vec<Block>) {
        let outer = std::mem::replace(&mut self.in_body, false);
        self.read_blocks(parent, out, None);
        self.in_body = outer;
    }

    fn read_blocks(&mut self, parent: &El, out: &mut Vec<Block>, list: Option<(i32, u8)>) {
        for e in parent.elements() {
            match e.name.as_str() {
                "text:p" | "text:h" => {
                    let master = self.starts_master(e.attr("text:style-name")).filter(|_| self.in_body);
                    let (first, starts) = (out.len(), master.is_some());
                    if let Some((master, number)) = master {
                        self.breaks.push((first, master, number));
                        self.break_after = false;
                    }
                    for p in self.read_para(e, list) {
                        out.push(Block::para(p));
                    }
                    if self.in_body {
                        self.end_page(out.get_mut(first));
                        // Starting a master page, even an "auto" break after it is one (measured in
                        // Word). Like the master, the break only comes from an automatic style.
                        let own = e.attr("text:style-name").and_then(|n| self.auto.get(n)).and_then(|a| a.break_after.as_deref());
                        self.break_after = own.is_some_and(|b| starts || b == "page");
                    }
                }
                "text:list" => {
                    let style = e.attr("text:style-name");
                    let (num, level) = match (style.and_then(|s| self.list_num(s)), list) {
                        (Some(n), Some((pn, l))) if n == pn => (n, l + 1),
                        (Some(n), Some((_, l))) => (n, l + 1),
                        (Some(n), None) => (n, 0),
                        (None, Some((pn, l))) => (pn, l + 1),
                        (None, None) => {
                            let id = self.default_list();
                            (id, 0)
                        }
                    };
                    for item in e.elements().filter(|i| matches!(i.name.as_str(), "text:list-item" | "text:list-header")) {
                        let header = item.name == "text:list-header";
                        let before = out.len();
                        let outer = std::mem::replace(&mut self.in_list_header, header);
                        self.read_blocks(item, out, Some((num, level.min(8))));
                        self.in_list_header = outer;
                        if header {
                            for b in &mut out[before..] {
                                if let Block::Para(p) = b {
                                    Arc::make_mut(p).props.numbering = Some(None);
                                }
                            }
                        }
                    }
                }
                "table:table" => {
                    if let Some(t) = self.read_table(e) {
                        out.push(Block::Table(Arc::new(t)));
                        if self.in_body {
                            self.end_page(out.last_mut());
                        }
                    }
                }
                "text:section" | "text:index-body" | "text:table-of-content" | "text:alphabetical-index" | "text:illustration-index" | "text:bibliography" => {
                    let inner = e.child("text:index-body").unwrap_or(e);
                    self.read_blocks(inner, out, list);
                }
                _ => {}
            }
        }
    }

    fn default_list(&mut self) -> i32 {
        if let Some(&id) = self.list_ids.get("__default") {
            return id;
        }
        let id = Arc::make_mut(&mut self.doc.numbering).add_list(ListKind::Bullet);
        self.list_ids.insert("__default".into(), id);
        id
    }

    fn read_para(&mut self, e: &El, list: Option<(i32, u8)>) -> Vec<Paragraph> {
        let (mut props, mark) = self.para_style(e.attr("text:style-name"));
        if e.name == "text:h" {
            let level = e.attr("text:outline-level").and_then(|v| v.parse::<u8>().ok()).unwrap_or(1).clamp(1, 9);
            if props.style.is_none() || props.style.as_deref() == Some("Normal") {
                props.style = Some(format!("Heading{level}").into());
            }
            props.outline_level = Some(level - 1);
        }
        if let Some((num, level)) = list
            && !matches!(props.numbering, Some(None))
        {
            props.numbering = Some(Some(NumRef { num_id: num, level }));
            // ODF list indents live on the list style; drop paragraph overrides that zero them on
            // numbered items (an unnumbered list header keeps its own indent, as in Word).
            if props.indent_left == Some(0) && !self.in_list_header {
                props.indent_left = None;
            }
        }
        let p = Paragraph { props, mark: Arc::new(mark.clone()), ..Default::default() };
        let mut paras = vec![p];
        self.read_inline(e, &mut paras, &mark);
        // An insertion spanning past `</text:p>` marks a suggested paragraph break.
        if let Some(r) = &self.insert_rev
            && let Some(last) = paras.last_mut()
        {
            let mut m = (*last.mark).clone();
            m.rev = Some(r.clone());
            last.mark = Arc::new(m);
        }
        for p in &mut paras {
            p.normalize_runs();
        }
        paras
    }

    fn push_text(p: &mut Paragraph, s: &str, c: &CharProps) {
        if !s.is_empty() {
            let at = p.len();
            p.insert_str(at, s, &Arc::new(c.clone()));
        }
    }

    fn read_inline(&mut self, e: &El, paras: &mut Vec<Paragraph>, base: &CharProps) {
        for (ci, n) in e.children.iter().enumerate() {
            // Text inside a suggested insertion carries it.
            let owned;
            let base = match &self.insert_rev {
                Some(r) => {
                    let mut c = base.clone();
                    c.rev = Some(r.clone());
                    owned = c;
                    &owned
                }
                None => base,
            };
            let p = paras.last_mut().expect("paragraph");
            match n {
                Node::Text(t) => {
                    // ODF collapses runs of whitespace in text content.
                    let mut s = String::with_capacity(t.len());
                    let mut prev_space = p.text.ends_with(' ');
                    for ch in t.chars() {
                        if ch.is_whitespace() {
                            if !prev_space {
                                s.push(' ');
                            }
                            prev_space = true;
                        } else {
                            s.push(ch);
                            prev_space = false;
                        }
                    }
                    Self::push_text(p, &s, base);
                }
                Node::El(c) => match c.name.as_str() {
                    "text:span" => {
                        let mut cp = base.clone();
                        cp.merge_from(&self.text_style(c.attr("text:style-name")));
                        self.read_inline(c, paras, &cp);
                    }
                    "text:a" => {
                        let mut cp = base.clone();
                        if let Some(h) = c.attr("xlink:href") {
                            cp.link = Some(h.into());
                            cp.style = Some("Hyperlink".into());
                            ensure_hyperlink_style(&mut self.doc);
                        }
                        self.read_inline(c, paras, &cp);
                    }
                    "text:s" => {
                        let n = c.attr("text:c").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(1000);
                        Self::push_text(p, &" ".repeat(n), base);
                    }
                    "text:tab" => Self::push_text(p, "\t", base),
                    "text:change-start" => {
                        self.insert_rev = c.attr("text:change-id").and_then(|id| self.regions.get(id)).filter(|r| r.0.kind == RevKind::Insert).map(|r| r.0.clone());
                    }
                    "text:change-end" => self.insert_rev = None,
                    "text:change" => {
                        if let Some((rev, del_paras)) = c.attr("text:change-id").and_then(|id| self.regions.get(id)).cloned()
                            && rev.kind == RevKind::Delete
                        {
                            let mut cp = base.clone();
                            cp.rev = Some(rev.clone());
                            if del_paras.len() <= 1 {
                                if let Some(t) = del_paras.first() {
                                    Self::push_text(p, t, &cp);
                                }
                            } else {
                                // Multi-paragraph deletion includes a suggested paragraph break deletion.
                                Self::push_text(p, &del_paras[0], &cp);
                                let props_tpl = p.props.clone();
                                let mark_tpl = p.mark.clone();
                                let mut m = (*p.mark).clone();
                                m.rev = Some(rev.clone());
                                p.mark = Arc::new(m);
                                for mid in &del_paras[1..del_paras.len() - 1] {
                                    let mut np = Paragraph { props: props_tpl.clone(), mark: Arc::new(CharProps { rev: Some(rev.clone()), ..(*mark_tpl).clone() }), ..Default::default() };
                                    Self::push_text(&mut np, mid, &cp);
                                    paras.push(np);
                                }
                                let tail = &del_paras[del_paras.len() - 1];
                                let has_more = e.children[ci + 1..].iter().any(|x| match x {
                                    Node::Text(t) => !t.is_empty(),
                                    Node::El(_) => true,
                                });
                                if !tail.is_empty() || has_more {
                                    let mut np = Paragraph { props: props_tpl, mark: mark_tpl, ..Default::default() };
                                    Self::push_text(&mut np, tail, &cp);
                                    paras.push(np);
                                }
                            }
                        }
                    }
                    "text:line-break" => Self::push_text(p, "\n", base),
                    "text:page-number" => {
                        let at = p.len();
                        p.insert_object(at, Inline::Field(Field { kind: FieldKind::Page, instr: "PAGE".into(), result: c.text().into(), form: None }), &Arc::new(base.clone()));
                    }
                    "text:page-count" => {
                        let at = p.len();
                        p.insert_object(at, Inline::Field(Field { kind: FieldKind::NumPages, instr: "NUMPAGES".into(), result: c.text().into(), form: None }), &Arc::new(base.clone()));
                    }
                    "text:bookmark" | "text:bookmark-start" => {
                        if let Some(n) = c.attr("text:name") {
                            let id = p.markers.len() as u32 + 1000;
                            p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::BookmarkStart { id, name: n.into() } });
                        }
                    }
                    "text:note" => {
                        let id = {
                            self.note_id += 1;
                            self.note_id
                        };
                        let mut blocks = Vec::new();
                        if let Some(body) = c.child("text:note-body") {
                            self.read_inner(body, &mut blocks);
                        }
                        let endnote = c.attr("text:note-class") == Some("endnote");
                        let mut cp = base.clone();
                        cp.vert_align = Some(VertAlign::Super);
                        // The note's own text starts with its number.
                        if let Some(Block::Para(first)) = blocks.first_mut() {
                            let f = Arc::make_mut(first);
                            let num = Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() });
                            f.insert_object(0, if endnote { Inline::EndnoteRef(id) } else { Inline::FootnoteRef(id) }, &num);
                            f.insert_str(3, " ", &Arc::new(CharProps::default()));
                        }
                        let p = paras.last_mut().expect("paragraph");
                        let at = p.len();
                        if endnote {
                            Arc::make_mut(&mut self.doc.endnotes).push(Note { mark: None, id, blocks });
                            p.insert_object(at, Inline::EndnoteRef(id), &Arc::new(cp));
                        } else {
                            Arc::make_mut(&mut self.doc.footnotes).push(Note { mark: None, id, blocks });
                            p.insert_object(at, Inline::FootnoteRef(id), &Arc::new(cp));
                        }
                    }
                    "office:annotation" => {
                        let id = self.comment_id;
                        self.comment_id += 1;
                        let author = c.child("dc:creator").map(|a| a.text()).unwrap_or_default();
                        let date = c.child("dc:date").map(|a| a.text());
                        let mut blocks = Vec::new();
                        self.read_inner(c, &mut blocks);
                        let initials: String = author.split_whitespace().filter_map(|w| w.chars().next()).collect();
                        Arc::make_mut(&mut self.doc.comments).push(Comment { id, author: author.into(), initials: initials.into(), date: date.map(Into::into), blocks, done: false, parent: None, para_id: None, durable_id: None, date_utc: None });
                        let p = paras.last_mut().expect("paragraph");
                        p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::CommentStart(id) });
                        if c.attr("office:name").is_none() {
                            p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::CommentEnd(id) });
                        }
                    }
                    "draw:frame" | "draw:a" => {
                        // (A formula comes with a picture of it too.)
                        // Word sets it as the paragraph is, in the paragraph's text formatting.
                        let p = paras.last().expect("paragraph");
                        let jc = match self.doc.styles.resolve_para(&p.props, &self.doc.numbering).align {
                            Some(Align::Center) => "center",
                            Some(Align::Right) => "right",
                            _ => "left",
                        };
                        if let Some(omml) = c.find("draw:object").and_then(|obj| self.read_math_object(obj, jc)) {
                            let p = paras.last_mut().expect("paragraph");
                            let at = p.len();
                            let props = p.mark.clone();
                            p.insert_object(at, Inline::Opaque(omml.into()), &props);
                        } else if let Some(img) = self.read_frame(c) {
                            let p = paras.last_mut().expect("paragraph");
                            let at = p.len();
                            p.insert_object(at, Inline::Image(img), &Arc::new(base.clone()));
                        } else if let Some(tb) = c.find("draw:text-box") {
                            let w_pt = len(c, "svg:width").map_or(216.0, |t| t as f32 / 20.0);
                            let h_pt = len(c, "svg:height").map_or(72.0, |t| t as f32 / 20.0);
                            let mut box_blocks = Vec::new();
                            self.read_inner(tb, &mut box_blocks);
                            let mut dr = crate::docx::rich_text_box(&self.doc, box_blocks, w_pt, h_pt);
                            dr.anchor = self.frame_anchor(c);
                            // The frame's own outline and fill.
                            let gp = c.attr("draw:style-name").and_then(|n| self.auto.get(n).or_else(|| self.named.get(n))).and_then(|s| s.graphic.clone());
                            let mut fill = None;
                            if let Some(g) = &gp {
                                if g.attr("draw:stroke") == Some("none") || g.attr("fo:border").is_some_and(|b| b.trim() == "none") {
                                    dr.parts[0].line = None;
                                    dr.source_xml = dr.source_xml.replacen("<a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"5F6368\"/></a:solidFill></a:ln>", "<a:ln><a:noFill/></a:ln>", 1).into();
                                }
                                if g.attr("draw:fill") == Some("none") {
                                    dr.parts[0].fill = None;
                                    fill = Some(None);
                                }
                            }
                            // Word pads the text only as told, and lets a "no-wrap" frame (LibreOffice's
                            // default style) be as wide as its text instead of `svg:width`.
                            let chain = self.graphic_props(c);
                            let g = |n: &str| chain.iter().find_map(|g| g.attr(n));
                            let pad = |side: &str| g(&format!("fo:padding-{side}")).or_else(|| g("fo:padding")).and_then(parse_length_twips).map_or(0.0, |t| t as f32 / 20.0);
                            dr.parts[0].insets = ["left", "top", "right", "bottom"].map(pad);
                            dr.parts[0].no_wrap = g("fo:wrap-option") == Some("no-wrap");
                            let [l, t, r, b] = dr.parts[0].insets.map(units::pt_to_emu);
                            let wrap = if dr.parts[0].no_wrap { "none" } else { "square" };
                            dr.source_xml = dr
                                .source_xml
                                .replacen(
                                    "<wps:bodyPr lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" wrap=\"square\"",
                                    &format!("<wps:bodyPr lIns=\"{l}\" tIns=\"{t}\" rIns=\"{r}\" bIns=\"{b}\" wrap=\"{wrap}\""),
                                    1,
                                )
                                .into();
                            turn_frame(c, &mut dr);
                            // The saved XML takes the anchor and fill too.
                            crate::docx::patch_shape_geometry(&mut dr, fill);
                            let p = paras.last_mut().expect("paragraph");
                            let at = p.len();
                            p.insert_object(at, Inline::Shape(Arc::new(dr)), &Arc::new(base.clone()));
                        }
                    }
                    "draw:custom-shape" | "draw:rect" | "draw:ellipse" => {
                        let w_pt = len(c, "svg:width").map_or(144.0, |t| t as f32 / 20.0);
                        let h_pt = len(c, "svg:height").map_or(72.0, |t| t as f32 / 20.0);
                        let mut box_blocks = Vec::new();
                        self.read_inner(c, &mut box_blocks);
                        let mut dr = crate::docx::rich_text_box(&self.doc, box_blocks, w_pt, h_pt);
                        let chain = self.graphic_props(c);
                        let g = |n: &str| chain.iter().find_map(|g| g.attr(n));
                        let color = |c: Rgb| (c.0 << 8) | 0xFF;
                        let part = &mut dr.parts[0];
                        (part.geom, part.effects.text_rect) = match (c.name.as_str(), c.child("draw:enhanced-geometry")) {
                            ("draw:ellipse", _) => (Geom::Preset("ellipse".into(), Vec::new()), None),
                            (_, Some(e)) => super::enhanced::geometry(e, w_pt, h_pt),
                            _ => (Geom::Preset("rect".into(), Vec::new()), None),
                        };
                        part.fill = (g("draw:fill") != Some("none")).then(|| color(g("draw:fill-color").and_then(parse_color).unwrap_or(Rgb(0x729FCF))));
                        part.line = (g("draw:stroke") != Some("none")).then(|| color(g("svg:stroke-color").and_then(parse_color).unwrap_or(Rgb(0x3465A4))));
                        // (Word draws LibreOffice's hairline 1pt wide.)
                        part.line_w = g("svg:stroke-width").and_then(parse_length_twips).filter(|t| *t > 0).map_or(1.0, |t| t as f32 / 20.0);
                        let pad = |side: &str| g(&format!("fo:padding-{side}")).or_else(|| g("fo:padding")).and_then(parse_length_twips).map_or(0.0, |t| t as f32 / 20.0);
                        part.insets = ["left", "top", "right", "bottom"].map(pad);
                        part.no_wrap = g("fo:wrap-option") == Some("no-wrap");
                        let anchor;
                        (part.v_align, anchor) = match g("draw:textarea-vertical-align") {
                            Some("middle") => (VAlign::Center, "ctr"),
                            Some("bottom") => (VAlign::Bottom, "b"),
                            _ => (VAlign::Top, "t"),
                        };
                        let wrap = if part.no_wrap { "none" } else { "square" };
                        let [l, t, r, b] = part.insets.map(units::pt_to_emu);
                        let mut x = dr.source_xml.replacen("<wps:cNvSpPr txBox=\"1\"/>", "<wps:cNvSpPr/>", 1).replacen(
                            "<wps:bodyPr lIns=\"91440\" tIns=\"45720\" rIns=\"91440\" bIns=\"45720\" wrap=\"square\" anchor=\"t\"",
                            &format!("<wps:bodyPr lIns=\"{l}\" tIns=\"{t}\" rIns=\"{r}\" bIns=\"{b}\" wrap=\"{wrap}\" anchor=\"{anchor}\""),
                            1,
                        );
                        if let (Some(a), Some(b)) = (x.find("<wps:spPr>"), x.find("</wps:spPr>")) {
                            x.replace_range(a + "<wps:spPr>".len()..b, &crate::docx::sp_pr_xml(part, dr.cx, dr.cy));
                        }
                        dr.source_xml = x.into();
                        dr.anchor = self.frame_anchor(c);
                        turn_frame(c, &mut dr);
                        crate::docx::patch_shape_geometry(&mut dr, None);
                        let p = paras.last_mut().expect("paragraph");
                        let at = p.len();
                        p.insert_object(at, Inline::Shape(Arc::new(dr)), &Arc::new(base.clone()));
                    }
                    "text:soft-page-break" | "text:bookmark-end" | "office:annotation-end" | "text:sequence-decls" => {}
                    // Fields and other inline wrappers: keep their visible text.
                    _ => self.read_inline(c, paras, base),
                },
            }
        }
    }

    /// Converts an embedded ODF MathML `draw:object` (`./Object N/content.xml`) into an OMML
    /// equation, set to `jc` when it has a line to itself.
    fn read_math_object(&self, obj: &El, jc: &str) -> Option<String> {
        let href = obj.attr("xlink:href")?.trim_start_matches("./").trim_end_matches('/');
        let path = format!("{href}/content.xml");
        let bytes = self.parts.get(&path)?;
        let root = xml::parse(bytes).ok()?;
        let mut inner = String::new();
        super::mathml::to_omml(&root, &mut inner);
        if inner.is_empty() {
            return None;
        }
        Some(format!(
            "<m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:oMathParaPr><m:jc m:val=\"{jc}\"/></m:oMathParaPr><m:oMath>{inner}</m:oMath></m:oMathPara>"
        ))
    }

    /// A frame's graphic properties, nearest first: its style's, the parent styles' ("Graphics",
    /// "Frame") and the default style's.
    fn graphic_props(&self, f: &El) -> Vec<&El> {
        let mut chain = Vec::new();
        let mut st = f.attr("draw:style-name").and_then(|n| self.auto.get(n).or_else(|| self.named.get(n)));
        while let Some(s) = st.filter(|_| chain.len() < 8) {
            chain.extend(s.graphic.as_ref());
            st = s.parent.as_deref().and_then(|n| self.named.get(n));
        }
        chain.extend(self.default_graphic.as_ref());
        chain
    }

    /// A frame's anchored placement (`None`: in line with text).
    fn frame_anchor(&self, f: &El) -> Option<Anchor> {
        let chain = self.graphic_props(f);
        let g = |n: &str| chain.iter().find_map(|g| g.attr(n)).map(str::to_owned);
        match f.attr("text:anchor-type") {
            Some("as-char") | None => None,
            Some(kind) => {
                let x = len(f, "svg:x").unwrap_or(0);
                let y = len(f, "svg:y").unwrap_or(0);
                let rel = |v: Option<String>, dflt: AnchorRel| match v.as_deref() {
                    Some("page") => AnchorRel::Page,
                    Some("page-content" | "page-start-margin" | "page-end-margin") => AnchorRel::Margin,
                    Some(_) => dflt,
                    None if kind == "page" => AnchorRel::Page,
                    None => dflt,
                };
                let align = |v: Option<String>| match v.as_deref() {
                    Some("left" | "top" | "inside") => Some(PosAlign::Start),
                    Some("center" | "middle") => Some(PosAlign::Center),
                    Some("right" | "bottom" | "outside") => Some(PosAlign::End),
                    _ => None,
                };
                let (wrap, wrap_side) = match g("style:wrap").as_deref() {
                    Some("run-through") => (Wrap::None, WrapSide::BothSides),
                    Some("none") | None => (Wrap::TopBottom, WrapSide::BothSides),
                    Some("left") => (Wrap::Square, WrapSide::Left),
                    Some("right") => (Wrap::Square, WrapSide::Right),
                    Some("biggest") => (Wrap::Square, WrapSide::Largest),
                    Some(_) => (Wrap::Square, WrapSide::BothSides),
                };
                Some(Anchor {
                    wrap,
                    wrap_side,
                    behind: wrap == Wrap::None && g("style:run-through").as_deref() == Some("background"),
                    x: x as i64 * 635,
                    y: y as i64 * 635,
                    rel_x: rel(g("style:horizontal-rel"), AnchorRel::Column),
                    rel_y: rel(g("style:vertical-rel"), AnchorRel::Paragraph),
                    align_x: align(g("style:horizontal-pos")),
                    align_y: align(g("style:vertical-pos")),
                    ..Default::default()
                })
            }
        }
    }

    fn read_frame(&mut self, f: &El) -> Option<Image> {
        let f = if f.name == "draw:a" { f.child("draw:frame")? } else { f };
        let img = f.child("draw:image")?;
        let href = img.attr("xlink:href")?;
        let data = self.parts.get(href.trim_start_matches("./"))?.clone();
        let name = href.rsplit('/').next().unwrap_or(href);
        let ext = name.rsplit('.').next().unwrap_or("png").to_ascii_lowercase();
        let mime = match ext.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            "bmp" => "image/bmp",
            _ => "image/png",
        };
        let media: Arc<str> = match self.doc.media.iter().find(|m| *m.name == *name) {
            Some(m) => m.name.clone(),
            None => {
                Arc::make_mut(&mut self.doc.media).push(Media { name: name.into(), mime: mime.into(), data });
                name.into()
            }
        };
        let w = len(f, "svg:width").unwrap_or(2880);
        let h = len(f, "svg:height").unwrap_or(2160);
        let gp = f.attr("draw:style-name").and_then(|n| self.auto.get(n).or_else(|| self.named.get(n))).and_then(|s| s.graphic.clone());
        let g = |n: &str| gp.as_ref().and_then(|g| g.attr(n)).map(str::to_owned);
        let anchor = self.frame_anchor(f);
        // Crop: lengths off the picture's own size (its pixels at 96 dpi).
        let mut crop = [0.0f32; 4];
        if let Some(clip) = g("fo:clip").and_then(|c| c.trim().strip_prefix("rect(").and_then(|c| c.strip_suffix(')')).map(str::to_owned))
            && let Some((pw, ph)) = self.doc.media(&media).and_then(|m| crate::metafile::raster_size(&m.data))
        {
            let v: Vec<f32> = clip.split([',', ' ']).filter(|t| !t.is_empty()).map(|t| parse_length_twips(t).map_or(0.0, |tw| tw as f32 / 20.0)).collect();
            if let [t, r, b, l] = v[..] {
                let (iw, ih) = (pw as f32 * 0.75, ph as f32 * 0.75);
                crop = [l / iw, t / ih, r / iw, b / ih].map(|c| c.clamp(-1.0, 0.99));
            }
        }
        let pct = |n: &str| g(n).and_then(|v| v.trim().trim_end_matches('%').parse::<f32>().ok()).map(|v| v / 100.0);
        let duotone = g("quire:duotone").and_then(|v| {
            let mut cols = v.split_whitespace().filter_map(parse_color);
            Some([cols.next()?, cols.next()?])
        });
        let adjust = ImageAdjust {
            transparency: pct("draw:image-opacity").map_or(0.0, |o| (1.0 - o).clamp(0.0, 1.0)),
            bright: pct("draw:luminance").unwrap_or(if g("draw:color-mode").as_deref() == Some("watermark") { 0.7 } else { 0.0 }),
            contrast: pct("draw:contrast").unwrap_or(if g("draw:color-mode").as_deref() == Some("watermark") { -0.7 } else { 0.0 }),
            gray: duotone.is_none() && g("draw:color-mode").as_deref() == Some("greyscale"),
            duotone,
            ..Default::default()
        };
        Some(Image {
            media,
            cx: w as i64 * 635,
            cy: h as i64 * 635,
            xfrm: [0, 0],
            effect: [0, 0, 0, 0],
            alt: f.child("svg:desc").or_else(|| f.child("svg:title")).map(|d| d.text().into()),
            crop,
            adjust,
            anchor,
            source_xml: None,
        })
    }

    fn read_table(&mut self, t: &El) -> Option<Table> {
        let tstyle = t.attr("table:style-name").and_then(|n| self.auto.get(n).or_else(|| self.named.get(n))).cloned().unwrap_or_default();
        let mut grid = Vec::new();
        let mut rows_el = Vec::new();
        let collect = |e: &El, grid: &mut Vec<i32>, rows: &mut Vec<El>, this: &Self| {
            for c in e.elements() {
                match c.name.as_str() {
                    "table:table-column" => {
                        let w = c.attr("table:style-name").and_then(|n| this.auto.get(n)).and_then(|s| s.column_width).unwrap_or(0);
                        let rep = c.attr("table:number-columns-repeated").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(64);
                        grid.extend(std::iter::repeat_n(w, rep));
                    }
                    "table:table-row" => rows.push(c.clone()),
                    _ => {}
                }
            }
        };
        collect(t, &mut grid, &mut rows_el, self);
        for g in ["table:table-header-rows", "table:table-rows", "table:table-columns"] {
            if let Some(c) = t.child(g) {
                let before = rows_el.len();
                collect(c, &mut grid, &mut rows_el, self);
                if g == "table:table-header-rows" {
                    for r in &mut rows_el[before..] {
                        r.attrs.push(("quire:header".into(), "1".into()));
                    }
                }
            }
        }
        // Rows: covered cells continue a span above (vertical merge) or to the left.
        let ncols = grid.len().max(1);
        let mut rows = Vec::new();
        let mut pending_v: Vec<u32> = vec![0; ncols];
        for r in &rows_el {
            let mut props = RowProps { header: r.attr("quire:header").is_some(), ..Default::default() };
            if let Some(h) = r.attr("table:style-name").and_then(|n| self.auto.get(n)).and_then(|s| s.row_height) {
                props.height = Some((h.0, if h.1 { HeightRule::Exact } else { HeightRule::AtLeast }));
            }
            let mut cells = Vec::new();
            let mut col = 0usize;
            for c in r.elements() {
                let covered = c.name == "table:covered-table-cell";
                if !covered && c.name != "table:table-cell" {
                    continue;
                }
                let rep = c.attr("table:number-columns-repeated").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(64);
                for _ in 0..rep {
                    if covered {
                        if col < ncols && pending_v[col] > 0 {
                            pending_v[col] -= 1;
                            let w = grid.get(col).copied().unwrap_or(0);
                            cells.push(Cell { props: CellProps { width: TblWidth { w, kind: WidthType::Dxa }, grid_span: 1, v_merge: VMerge::Continue, ..Default::default() }, blocks: vec![Block::para(Paragraph::default())] });
                            col += 1;
                        }
                        // Horizontally covered cells are absorbed by the span before them.
                        continue;
                    }
                    let span = c.attr("table:number-columns-spanned").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).max(1);
                    let vspan = c.attr("table:number-rows-spanned").and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).max(1);
                    let mut cp = c.attr("table:style-name").and_then(|n| self.auto.get(n)).map(|s| s.cell.clone()).unwrap_or_default();
                    cp.grid_span = span as u16;
                    let w: i32 = grid.iter().skip(col).take(span).sum();
                    cp.width = TblWidth { w, kind: WidthType::Dxa };
                    if vspan > 1 {
                        cp.v_merge = VMerge::Restart;
                        if col < ncols {
                            pending_v[col] = vspan - 1;
                        }
                    }
                    let mut blocks = Vec::new();
                    self.read_inner(c, &mut blocks);
                    if !matches!(blocks.last(), Some(Block::Para(_))) {
                        blocks.push(Block::para(Paragraph::default()));
                    }
                    cells.push(Cell { props: cp, blocks });
                    col += span;
                }
            }
            if !cells.is_empty() {
                rows.push(Row { props, cells });
            }
        }
        if rows.is_empty() {
            return None;
        }
        // Tables default to a thin grid in LibreOffice; borders live on cells.
        let mut props = tstyle.table.clone();
        // DOCX tables have no background of their own that shows: it's the cells'.
        if let Some(c) = props.shading.take() {
            for cell in rows.iter_mut().flat_map(|r| &mut r.cells) {
                cell.props.shading.get_or_insert(Some(c));
            }
        }
        props.cell_margins = Margins { left: Some(100), right: Some(100), top: Some(0), bottom: Some(0) };
        Some(Table { props, grid, rows, rev: next_rev() })
    }
}

fn ensure_hyperlink_style(doc: &mut Document) {
    if doc.styles.get("Hyperlink").is_none() {
        let st = StyleSheet::google_docs_defaults().get("Hyperlink").cloned();
        if let Some(st) = st {
            Arc::make_mut(&mut doc.styles).upsert(st);
        }
    }
}

pub(super) fn read_para_props(p: &El, o: &mut ParaProps) {
    if let Some(a) = p.attr("fo:text-align") {
        o.align = Some(match a {
            "center" => Align::Center,
            "end" | "right" => Align::Right,
            "justify" => Align::Justify,
            _ => Align::Left,
        });
    }
    if let Some(v) = len(p, "fo:margin-left") {
        o.indent_left = Some(v);
    }
    if let Some(v) = len(p, "fo:margin-right") {
        o.indent_right = Some(v);
    }
    if let Some(v) = len(p, "fo:text-indent") {
        o.indent_first = Some(v);
    }
    if let Some(v) = len(p, "fo:margin-top") {
        o.space_before = Some(v);
    }
    if let Some(v) = len(p, "fo:margin-bottom") {
        o.space_after = Some(v);
    }
    if let Some(lh) = p.attr("fo:line-height") {
        o.line = match lh.trim() {
            "normal" => Some(LineSpacing::Multiple(1.0)),
            // Whole 240ths of a line, as DOCX stores it (and Word rounds when opening ODT), so a
            // DOCX save lays out the same.
            v if v.ends_with('%') => v.trim_end_matches('%').parse::<f32>().ok().map(|f| LineSpacing::Multiple((f * 2.4).round() / 240.0)),
            v => parse_length_twips(v).map(LineSpacing::Exact),
        };
    }
    if let Some(v) = len(p, "style:line-height-at-least") {
        o.line = Some(LineSpacing::AtLeast(v));
    }
    if p.attr("fo:keep-with-next") == Some("always") {
        o.keep_next = Some(true);
    }
    if p.attr("fo:keep-together") == Some("always") {
        o.keep_lines = Some(true);
    }
    // Word keeps two lines together when either asks for as many (measured in Word).
    let together = |k: &str| p.attr(k).and_then(|n| n.trim().parse::<u32>().ok()).map(|n| n >= 2);
    if let (Some(w), _) | (None, Some(w)) = (together("fo:widows"), together("fo:orphans")) {
        o.widow_control = Some(w || together("fo:orphans") == Some(true));
    }
    if let Some(bg) = p.attr("fo:background-color").and_then(parse_color) {
        o.shading = Some(Some(bg));
    }
    if p.attr("style:contextual-spacing") == Some("true") || p.attr("fo:contextual-spacing") == Some("true") {
        o.contextual_spacing = Some(true);
    }
    let all = p.attr("fo:border").and_then(border_of);
    let b = Borders {
        top: p.attr("fo:border-top").and_then(border_of).or(all),
        bottom: p.attr("fo:border-bottom").and_then(border_of).or(all),
        left: p.attr("fo:border-left").and_then(border_of).or(all),
        right: p.attr("fo:border-right").and_then(border_of).or(all),
        ..Default::default()
    };
    if !b.is_empty() {
        o.borders = Some(b);
    }
    if let Some(ts) = p.child("style:tab-stops") {
        let tabs: Vec<TabStop> = ts
            .children_named("style:tab-stop")
            .filter_map(|t| {
                Some(TabStop {
                    pos: len(t, "style:position")? + o.indent_left.unwrap_or(0),
                    align: match t.attr("style:type") {
                        Some("center") => TabAlign::Center,
                        Some("right") => TabAlign::Right,
                        Some("char") => TabAlign::Decimal,
                        _ => TabAlign::Left,
                    },
                    leader: match t.attr("style:leader-text") {
                        Some(".") => TabLeader::Dot,
                        Some("-") => TabLeader::Hyphen,
                        Some("_") => TabLeader::Underscore,
                        _ => TabLeader::None,
                    },
                })
            })
            .collect();
        if !tabs.is_empty() {
            o.tabs = Some(tabs.into());
        }
    }
}

pub(super) fn read_text_props(t: &El, c: &mut CharProps) {
    if let Some(f) = t.attr("style:font-name").or_else(|| t.attr("fo:font-family")) {
        let f = f.trim_matches(['\'', '"']);
        c.fonts = Fonts::all(f);
    }
    if let Some(sz) = t.attr("fo:font-size")
        && let Some(tw) = parse_length_twips(sz)
    {
        c.size = Some(((tw as f32) / 10.0).round().clamp(1.0, 3276.0) as u16);
    }
    if let Some(w) = t.attr("fo:font-weight") {
        c.bold = Some(w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600));
    }
    if let Some(s) = t.attr("fo:font-style") {
        c.italic = Some(s == "italic" || s == "oblique");
    }
    if let Some(u) = t.attr("style:text-underline-style") {
        c.underline = Some(match u {
            "none" => Underline::None,
            "dotted" => Underline::Dotted,
            "dash" | "long-dash" | "dot-dash" => Underline::Dashed,
            "wave" => Underline::Wave,
            _ if t.attr("style:text-underline-type") == Some("double") => Underline::Double,
            _ if t.attr("style:text-underline-width") == Some("bold") => Underline::Thick,
            _ if t.attr("style:text-underline-mode") == Some("skip-white-space") => Underline::Words,
            _ => Underline::Single,
        });
    }
    if let Some(uc) = t.attr("style:text-underline-color") {
        if uc == "font-color" {
            c.underline_color = Some(Color::Auto);
        } else if let Some(rgb) = parse_color(uc) {
            c.underline_color = Some(Color::Rgb(rgb));
        }
    }
    if let Some(s) = t.attr("style:text-line-through-style") {
        let on = s != "none";
        if t.attr("style:text-line-through-type") == Some("double") {
            c.dstrike = Some(on);
        } else {
            c.strike = Some(on);
        }
    }
    if let Some(col) = t.attr("fo:color") {
        c.color = parse_color(col).map(Color::Rgb);
    }
    if t.attr("style:use-window-font-color") == Some("true") {
        c.color = Some(Color::Auto);
    }
    if let Some(bg) = t.attr("fo:background-color") {
        c.highlight = Some(parse_color(bg).map_or(Highlight::None, Highlight::Rgb));
    }
    if let Some(pos) = t.attr("style:text-position") {
        let first = pos.split_whitespace().next().unwrap_or("0");
        c.vert_align = Some(match first {
            "super" => VertAlign::Super,
            "sub" => VertAlign::Sub,
            v if v.trim_end_matches('%').parse::<f32>().is_ok_and(|n| n > 0.0) => VertAlign::Super,
            v if v.trim_end_matches('%').parse::<f32>().is_ok_and(|n| n < 0.0) => VertAlign::Sub,
            _ => VertAlign::Baseline,
        });
    }
    if let Some(v) = t.attr("fo:font-variant") {
        c.small_caps = Some(v == "small-caps");
    }
    if let Some(v) = t.attr("fo:text-transform") {
        c.caps = Some(v == "uppercase");
    }
    if let Some(v) = t.attr("fo:letter-spacing")
        && let Some(tw) = parse_length_twips(v)
    {
        c.spacing = Some(tw);
    }
    // Word opens `letter-kerning="true"` as kerning from 1.5pt (`w:kern w:val="3"`).
    if let Some(v) = t.attr("style:letter-kerning") {
        c.kern = Some(if v == "true" { 3 } else { 0 });
    }
    if t.attr("text:display") == Some("none") {
        c.hidden = Some(true);
    }
    if let (Some(l), Some(cc)) = (t.attr("fo:language"), t.attr("fo:country")) {
        c.lang = Some(format!("{l}-{cc}").into());
    }
}

/// Turns and moves an anchored frame as its `draw:transform` says. ODF turns the frame about its
/// top-left corner, then moves it; the model keeps the unturned box, turned clockwise about its
/// centre.
fn turn_frame(f: &El, dr: &mut Drawing) {
    let (w, h) = (units::emu_to_pt(dr.cx) as f64, units::emu_to_pt(dr.cy) as f64);
    let (Some(a), Some((rad, tx, ty))) = (dr.anchor.as_mut(), f.attr("draw:transform").and_then(parse_rotate_translate)) else { return };
    let (sn, cs) = (rad.sin(), rad.cos());
    let (cx, cy) = (w / 2.0 * cs + h / 2.0 * sn + tx, -w / 2.0 * sn + h / 2.0 * cs + ty);
    let (ax, ay) = (((cx - w / 2.0) * 12_700.0) as i64, ((cy - h / 2.0) * 12_700.0) as i64);
    a.set_position(ax, ay);
    let deg = (-rad.to_degrees()).rem_euclid(360.0) as f32;
    dr.parts[0].rot = deg;
    dr.source_xml = dr.source_xml.replacen("<a:xfrm>", &format!("<a:xfrm rot=\"{}\">", (deg * 60_000.0).round() as i64), 1).into();
}

/// `draw:transform="rotate (a) translate (x y)"`: the angle (radians, counter-clockwise) and the
/// offset in points.
fn parse_rotate_translate(v: &str) -> Option<(f64, f64, f64)> {
    let arg = |name: &str| -> Option<Vec<String>> {
        let i = v.find(name)?;
        let rest = &v[i + name.len()..];
        let open = rest.find('(')?;
        let close = rest.find(')')?;
        Some(rest[open + 1..close].split_whitespace().map(str::to_owned).collect())
    };
    let rad: f64 = arg("rotate")?.first()?.parse().ok()?;
    let t = arg("translate").unwrap_or_default();
    let pt = |s: Option<&String>| s.and_then(|s| parse_length_twips(s)).map_or(0.0, |tw| tw as f64 / 20.0);
    Some((rad, pt(t.first()), pt(t.get(1))))
}
