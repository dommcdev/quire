//! HTML: export, rich clipboard copy, and tolerant import for pasting from browsers, Google Docs
//! and other word processors.

use std::fmt::Write as _;
use std::sync::Arc;

use quire_model::*;

use crate::xml::escape;

fn css_color(c: Rgb) -> String {
    format!("#{:06x}", c.0)
}

fn run_css(doc: &Document, para_style: Option<&str>, props: &CharProps) -> String {
    let c = doc.styles.resolve_char(para_style, props);
    let mut s = String::new();
    if let Some(FontRef::Name(n)) = c.fonts.ascii.as_ref() {
        write!(s, "font-family:'{}';", n.replace('\'', "")).ok();
    } else if let Some(FontRef::Theme(t)) = c.fonts.ascii.as_ref() {
        write!(s, "font-family:'{}';", doc.theme.font(*t).replace('\'', "")).ok();
    }
    if let Some(sz) = c.size {
        write!(s, "font-size:{}pt;", sz as f32 / 2.0).ok();
    }
    if c.bold == Some(true) {
        s.push_str("font-weight:700;");
    }
    if c.italic == Some(true) {
        s.push_str("font-style:italic;");
    }
    let mut deco = Vec::new();
    if c.underline.is_some_and(|u| u != Underline::None) {
        deco.push("underline");
    }
    if c.strike == Some(true) || c.dstrike == Some(true) {
        deco.push("line-through");
    }
    if !deco.is_empty() {
        write!(s, "text-decoration:{};", deco.join(" ")).ok();
    }
    if let Some(col) = c.color.and_then(Color::rgb) {
        write!(s, "color:{};", css_color(col)).ok();
    }
    match (c.highlight, c.shading) {
        (Some(Highlight::Rgb(h)), _) | (_, Some(h)) => {
            write!(s, "background-color:{};", css_color(h)).ok();
        }
        _ => {}
    }
    match c.vert_align {
        Some(VertAlign::Super) => s.push_str("vertical-align:super;"),
        Some(VertAlign::Sub) => s.push_str("vertical-align:sub;"),
        _ => {}
    }
    if c.small_caps == Some(true) {
        s.push_str("font-variant:small-caps;");
    }
    if c.caps == Some(true) {
        s.push_str("text-transform:uppercase;");
    }
    s
}

fn para_html(doc: &Document, p: &Paragraph, out: &mut String) {
    let ps = doc.styles.para_style_id(&p.props).map(str::to_owned);
    let r = doc.styles.resolve_para(&p.props, &doc.numbering);
    let tag = match ps.as_deref() {
        Some("Title") | Some("Heading1") => "h1",
        Some("Heading2") => "h2",
        Some("Heading3") => "h3",
        Some("Heading4") => "h4",
        Some("Heading5") => "h5",
        Some("Heading6") => "h6",
        _ => "p",
    };
    let mut css = String::new();
    match r.align {
        Some(Align::Center) => css.push_str("text-align:center;"),
        Some(Align::Right) => css.push_str("text-align:right;"),
        Some(a) if a == Align::Distribute || a.fill().is_some() => css.push_str("text-align:justify;"),
        _ => {}
    }
    if let Some(l) = r.indent_left.filter(|&l| l != 0) {
        write!(css, "margin-left:{}pt;", l as f32 / 20.0).ok();
    }
    if let Some(f) = r.indent_first.filter(|&f| f != 0) {
        write!(css, "text-indent:{}pt;", f as f32 / 20.0).ok();
    }
    write!(css, "margin-top:{}pt;margin-bottom:{}pt;", r.space_before.unwrap_or(0) as f32 / 20.0, r.space_after.unwrap_or(0) as f32 / 20.0).ok();
    if let Some(LineSpacing::Multiple(m)) = r.line {
        write!(css, "line-height:{:.2};", m * 1.15).ok();
    }
    write!(out, "<{tag} style=\"{css}\">").ok();
    if p.is_empty() {
        out.push_str("<br>");
    }
    let mut obj = 0;
    let mut start = 0;
    for run in p.looks().iter() {
        let text = &p.text[start..run.end as usize];
        start = run.end as usize;
        let style = run_css(doc, ps.as_deref(), &run.props);
        if let Some(l) = &run.props.link {
            write!(out, "<a href=\"{}\">", escape(l)).ok();
        }
        write!(out, "<span style=\"{style}\">").ok();
        for ch in text.chars() {
            match ch {
                OBJ => {
                    if let Some(Inline::Image(img)) = p.objects.get(obj)
                        && let Some(m) = doc.media(&img.media)
                    {
                        write!(
                            out,
                            "<img src=\"data:{};base64,{}\" width=\"{}\" height=\"{}\">",
                            m.mime,
                            base64(&m.data),
                            (units::emu_to_pt(img.cx) * 4.0 / 3.0).round(),
                            (units::emu_to_pt(img.cy) * 4.0 / 3.0).round()
                        )
                        .ok();
                    } else if let Some(Inline::Field(f)) = p.objects.get(obj) {
                        out.push_str(&escape(&f.result));
                    } else if let Some(Inline::Eq(eq)) = p.objects.get(obj) {
                        out.push_str(&escape(&eq.plain_text()));
                    } else if let Some(Inline::Ruby(r)) = p.objects.get(obj) {
                        write!(out, "<ruby>{}<rt>{}</rt></ruby>", escape(&r.base.plain_text()), escape(&r.text.plain_text())).ok();
                    } else if matches!(p.objects.get(obj), Some(Inline::Opaque(x)) if x.starts_with("<w:ptab")) {
                        out.push_str("&emsp;");
                    }
                    obj += 1;
                }
                '\n' => out.push_str("<br>"),
                '\t' => out.push_str("&emsp;"),
                PAGE_BREAK | COLUMN_BREAK => {}
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '&' => out.push_str("&amp;"),
                c => out.push(c),
            }
        }
        out.push_str("</span>");
        if run.props.link.is_some() {
            out.push_str("</a>");
        }
    }
    write!(out, "</{tag}>").ok();
}

/// HTML for `blocks` (a whole document or a clipboard selection).
pub fn write(doc: &Document, blocks: &[Block]) -> String {
    let mut out = String::from("<html><head><meta charset=\"utf-8\"></head><body>");
    write_blocks(doc, blocks, &mut out);
    out.push_str("</body></html>");
    out
}

fn write_blocks(doc: &Document, blocks: &[Block], out: &mut String) {
    let mut open_list: Option<(i32, bool)> = None;
    for b in blocks {
        match b {
            Block::Para(p) => {
                let r = doc.styles.resolve_para(&p.props, &doc.numbering);
                match r.numbering.flatten() {
                    Some(nr) => {
                        let ordered = doc.numbering.kind_of(nr.num_id) == Some(ListKind::Numbered);
                        if open_list.map(|(id, _)| id) != Some(nr.num_id) {
                            if let Some((_, o)) = open_list.take() {
                                out.push_str(if o { "</ol>" } else { "</ul>" });
                            }
                            out.push_str(if ordered { "<ol>" } else { "<ul>" });
                            open_list = Some((nr.num_id, ordered));
                        }
                        write!(out, "<li style=\"margin-left:{}pt\">", nr.level as u32 * 36).ok();
                        para_html(doc, p, out);
                        out.push_str("</li>");
                    }
                    None => {
                        if let Some((_, o)) = open_list.take() {
                            out.push_str(if o { "</ol>" } else { "</ul>" });
                        }
                        para_html(doc, p, out);
                    }
                }
            }
            Block::Table(t) => {
                if let Some((_, o)) = open_list.take() {
                    out.push_str(if o { "</ol>" } else { "</ul>" });
                }
                out.push_str("<table style=\"border-collapse:collapse\">");
                for row in &t.rows {
                    out.push_str("<tr>");
                    for c in &row.cells {
                        if c.props.v_merge == VMerge::Continue {
                            continue;
                        }
                        let span = if c.span() > 1 { format!(" colspan=\"{}\"", c.span()) } else { String::new() };
                        let bg = c.props.shading.flatten().map(|s| format!("background-color:{};", css_color(s))).unwrap_or_default();
                        write!(out, "<td{span} style=\"border:1px solid #000;padding:4pt;{bg}\">").ok();
                        write_blocks(doc, &c.blocks, out);
                        out.push_str("</td>");
                    }
                    out.push_str("</tr>");
                }
                out.push_str("</table>");
            }
        }
    }
    if let Some((_, o)) = open_list.take() {
        out.push_str(if o { "</ol>" } else { "</ul>" });
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

fn unbase64(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

// ---- import -------------------------------------------------------------------------------------

#[derive(Debug)]
enum Tok {
    Open(String, Vec<(String, String)>, bool),
    Close(String),
    Text(String),
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            "emsp" | "ensp" => Some(' '),
            "mdash" => Some('—'),
            "ndash" => Some('–'),
            "hellip" => Some('…'),
            "rsquo" => Some('’'),
            "lsquo" => Some('‘'),
            "rdquo" => Some('”'),
            "ldquo" => Some('“'),
            "bull" => Some('•'),
            "copy" => Some('©'),
            n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
            n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn tokenize(html: &str) -> Vec<Tok> {
    let mut toks = Vec::new();
    let b = html.as_bytes();
    let mut i = 0;
    let mut text_start = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        if i > text_start {
            toks.push(Tok::Text(decode_entities(&html[text_start..i])));
        }
        // Comments, doctype, CDATA.
        if html[i..].starts_with("<!--") {
            i = html[i..].find("-->").map_or(b.len(), |e| i + e + 3);
            text_start = i;
            continue;
        }
        if html[i..].starts_with("<!") || html[i..].starts_with("<?") {
            i = html[i..].find('>').map_or(b.len(), |e| i + e + 1);
            text_start = i;
            continue;
        }
        let end = {
            let mut j = i + 1;
            let mut quote: Option<u8> = None;
            while j < b.len() {
                match (quote, b[j]) {
                    (None, b'"' | b'\'') => quote = Some(b[j]),
                    (Some(q), c) if c == q => quote = None,
                    (None, b'>') => break,
                    _ => {}
                }
                j += 1;
            }
            j
        };
        let inner = &html[i + 1..end.min(b.len())];
        i = (end + 1).min(b.len());
        text_start = i;
        if let Some(name) = inner.strip_prefix('/') {
            toks.push(Tok::Close(name.trim().to_ascii_lowercase()));
            continue;
        }
        let self_closing = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let name_end = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
        let name = inner[..name_end].to_ascii_lowercase();
        let mut attrs = Vec::new();
        let mut rest = &inner[name_end..];
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            let k_end = rest.find(|c: char| c == '=' || c.is_whitespace()).unwrap_or(rest.len());
            let key = rest[..k_end].to_ascii_lowercase();
            rest = rest[k_end..].trim_start();
            let mut val = String::new();
            if let Some(r) = rest.strip_prefix('=') {
                let r = r.trim_start();
                if let Some(q) = r.chars().next().filter(|c| *c == '"' || *c == '\'') {
                    let close = r[1..].find(q).map_or(r.len(), |e| e + 1);
                    val = decode_entities(&r[1..close.min(r.len())]);
                    rest = &r[(close + 1).min(r.len())..];
                } else {
                    let e = r.find(char::is_whitespace).unwrap_or(r.len());
                    val = decode_entities(&r[..e]);
                    rest = &r[e..];
                }
            }
            if key.is_empty() {
                break;
            }
            attrs.push((key, val));
        }
        let void = matches!(name.as_str(), "br" | "img" | "hr" | "meta" | "link" | "input" | "col") || self_closing;
        if name == "style" || name == "script" || name == "head" || name == "title" {
            // Skip to the matching close tag.
            let close = format!("</{name}");
            let lower = html[i..].to_ascii_lowercase();
            i = lower.find(&close).map_or(b.len(), |e| {
                let k = i + e;
                html[k..].find('>').map_or(b.len(), |g| k + g + 1)
            });
            text_start = i;
            continue;
        }
        toks.push(Tok::Open(name, attrs, void));
    }
    if text_start < b.len() {
        toks.push(Tok::Text(decode_entities(&html[text_start..])));
    }
    toks
}

fn parse_css_color(v: &str) -> Option<Rgb> {
    let v = v.trim().to_ascii_lowercase();
    if let Some(h) = v.strip_prefix('#') {
        return match h.len() {
            6 => u32::from_str_radix(h, 16).ok().map(Rgb),
            3 => {
                let n = u32::from_str_radix(h, 16).ok()?;
                let (r, g, b) = ((n >> 8) & 15, (n >> 4) & 15, n & 15);
                Some(Rgb((r * 17) << 16 | (g * 17) << 8 | b * 17))
            }
            _ => None,
        };
    }
    if let Some(args) = v.strip_prefix("rgba(").or_else(|| v.strip_prefix("rgb(")) {
        let parts: Vec<f32> = args.trim_end_matches(')').split(',').filter_map(|p| p.trim().parse().ok()).collect();
        if parts.len() >= 4 && parts[3] == 0.0 {
            return None;
        }
        if parts.len() >= 3 {
            return Some(Rgb((parts[0] as u32) << 16 | (parts[1] as u32) << 8 | parts[2] as u32));
        }
    }
    // (Either spelling of grey will do here.)
    Rgb::from_name(&v).or_else(|| Rgb::from_name(&v.replace("grey", "gray"))).or_else(|| Rgb::from_name(&v.replace("gray", "grey")))
}

fn parse_pt(v: &str) -> Option<f32> {
    let v = v.trim();
    if let Some(n) = v.strip_suffix("pt") {
        return n.trim().parse().ok();
    }
    if let Some(n) = v.strip_suffix("px") {
        return n.trim().parse::<f32>().ok().map(|p| p * 0.75);
    }
    if let Some(n) = v.strip_suffix("em") {
        return n.trim().parse::<f32>().ok().map(|p| p * 11.0);
    }
    None
}

#[derive(Clone, Default)]
struct Ctx {
    chars: CharProps,
    para: ParaProps,
    list: Option<(bool, u8)>,
    pre: bool,
}

fn apply_css(style: &str, c: &mut Ctx) {
    for decl in style.split(';') {
        let Some((k, v)) = decl.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        let lv = v.to_ascii_lowercase();
        match k.as_str() {
            "font-weight" => c.chars.bold = Some(lv == "bold" || lv == "bolder" || lv.parse::<u32>().is_ok_and(|w| w >= 600)),
            "font-style" => c.chars.italic = Some(lv.contains("italic") || lv.contains("oblique")),
            "text-decoration" | "text-decoration-line" => {
                if lv.contains("underline") {
                    c.chars.underline = Some(Underline::Single);
                }
                if lv.contains("line-through") {
                    c.chars.strike = Some(true);
                }
                if lv == "none" {
                    c.chars.underline = None;
                    c.chars.strike = None;
                }
            }
            "color" => c.chars.color = parse_css_color(v).map(Color::Rgb),
            "background-color" | "background" => {
                if let Some(col) = parse_css_color(v).filter(|c| *c != Rgb::WHITE) {
                    c.chars.highlight = Some(Highlight::Rgb(col));
                }
            }
            "font-size" => {
                if let Some(pt) = parse_pt(v) {
                    c.chars.size = Some(units::pt_to_half_pt(pt));
                }
            }
            "font-family" => {
                let first = v.split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']);
                if !first.is_empty() && !matches!(first, "sans-serif" | "serif" | "monospace" | "inherit" | "system-ui") {
                    c.chars.fonts = Fonts::all(first);
                }
            }
            "vertical-align" => {
                c.chars.vert_align = match lv.as_str() {
                    "super" => Some(VertAlign::Super),
                    "sub" => Some(VertAlign::Sub),
                    _ => c.chars.vert_align,
                }
            }
            "text-align" => {
                c.para.align = Some(match lv.as_str() {
                    "center" => Align::Center,
                    "right" | "end" => Align::Right,
                    "justify" => Align::Justify,
                    _ => Align::Left,
                })
            }
            "margin-left" | "padding-left" => {
                if let Some(pt) = parse_pt(v).filter(|p| *p > 0.0) {
                    c.para.indent_left = Some(units::pt_to_twips(pt));
                }
            }
            "text-indent" => {
                if let Some(pt) = parse_pt(v) {
                    c.para.indent_first = Some(units::pt_to_twips(pt));
                }
            }
            _ => {}
        }
    }
}

type OpenTable = (Vec<Vec<Vec<Block>>>, Vec<(usize, usize, Rgb)>);

/// Builds blocks from HTML (pasted or opened).
pub fn read_blocks(html: &str, doc: &mut Document) -> Vec<Block> {
    let toks = tokenize(html);
    let mut blocks: Vec<Block> = Vec::new();
    let mut stack: Vec<(String, Ctx)> = Vec::new();
    let mut ctx = Ctx::default();
    let mut cur: Option<Paragraph> = None;
    let mut lists: Vec<(i32, bool)> = Vec::new();
    // Tables: rows of cells of blocks, and the cells with a background.
    let mut tables: Vec<OpenTable> = Vec::new();
    let bullet = std::cell::OnceCell::new();
    let ordered_id = std::cell::OnceCell::new();
    let list_ids = |doc: &mut Document, ordered: bool| -> i32 {
        let cell = if ordered { &ordered_id } else { &bullet };
        *cell.get_or_init(|| {
            let id = Arc::make_mut(&mut doc.numbering).add_list(if ordered { ListKind::Numbered } else { ListKind::Bullet });
            doc.styles_changed();
            id
        })
    };
    fn target<'a>(tables: &'a mut [OpenTable], blocks: &'a mut Vec<Block>) -> &'a mut Vec<Block> {
        match tables.last_mut() {
            Some((rows, _)) => match rows.last_mut().and_then(|r| r.last_mut()) {
                Some(cell) => cell,
                None => blocks,
            },
            None => blocks,
        }
    }
    let flush = |cur: &mut Option<Paragraph>, tables: &mut Vec<OpenTable>, blocks: &mut Vec<Block>| {
        if let Some(mut p) = cur.take() {
            p.normalize_runs();
            target(tables, blocks).push(Block::para(p));
        }
    };
    for t in toks {
        match t {
            Tok::Text(s) => {
                let text: String = if ctx.pre {
                    s
                } else {
                    let collapsed: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
                    let lead = s.starts_with(char::is_whitespace) && !collapsed.is_empty();
                    let trail = s.ends_with(char::is_whitespace) && !collapsed.is_empty();
                    let mut out = String::new();
                    if lead {
                        out.push(' ');
                    }
                    out.push_str(&collapsed);
                    if trail {
                        out.push(' ');
                    }
                    if collapsed.is_empty() && !s.is_empty() && cur.as_ref().is_some_and(|p| !p.text.ends_with(' ')) {
                        out.push(' ');
                    }
                    out
                };
                if text.is_empty() || (text == " " && cur.is_none()) {
                    continue;
                }
                let p = cur.get_or_insert_with(|| {
                    let mut p = Paragraph { props: ctx.para.clone(), ..Default::default() };
                    if let Some((ordered, level)) = ctx.list {
                        let id = lists.last().map(|l| l.0).unwrap_or(0);
                        let _ = ordered;
                        p.props.numbering = Some(Some(NumRef { num_id: id, level }));
                    }
                    p
                });
                let text = if p.is_empty() { text.trim_start().to_owned() } else { text };
                let at = p.len();
                p.insert_str(at, &text, &Arc::new(ctx.chars.clone()));
            }
            Tok::Open(name, attrs, void) => {
                let attr = |k: &str| attrs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str());
                let block = matches!(name.as_str(), "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "blockquote" | "pre" | "tr" | "td" | "th" | "table" | "ul" | "ol");
                if block {
                    flush(&mut cur, &mut tables, &mut blocks);
                }
                if name == "br" {
                    let p = cur.get_or_insert_with(|| Paragraph { props: ctx.para.clone(), ..Default::default() });
                    let at = p.len();
                    p.insert_str(at, "\n", &Arc::new(ctx.chars.clone()));
                    continue;
                }
                if name == "hr" {
                    let mut p = Paragraph::default();
                    p.props.borders = Some(Borders { bottom: Some(Border::single(6, Rgb(0x888888))), ..Default::default() });
                    target(&mut tables, &mut blocks).push(Block::para(p));
                    continue;
                }
                if name == "img" {
                    if let Some(src) = attr("src")
                        && let Some(data) = src.strip_prefix("data:")
                        && let Some((mime, b64)) = data.split_once(";base64,")
                    {
                        let bytes = unbase64(b64);
                        let w = attr("width").and_then(|v| v.trim_end_matches("px").parse::<f32>().ok()).unwrap_or(200.0) * 0.75;
                        let h = attr("height").and_then(|v| v.trim_end_matches("px").parse::<f32>().ok()).unwrap_or(150.0) * 0.75;
                        let ext = mime.rsplit('/').next().unwrap_or("png").replace("jpeg", "jpg");
                        let name = doc.add_media(&ext, mime, bytes.into());
                        let p = cur.get_or_insert_with(|| Paragraph { props: ctx.para.clone(), ..Default::default() });
                        let at = p.len();
                        p.insert_object(
                            at,
                            Inline::Image(Image { media: name, cx: units::pt_to_emu(w), cy: units::pt_to_emu(h), xfrm: [0, 0], effect: [0, 0, 0, 0], alt: attr("alt").map(Into::into), crop: [0.0; 4], adjust: Default::default(), anchor: None, source_xml: None }),
                            &Arc::new(ctx.chars.clone()),
                        );
                    }
                    continue;
                }
                if void {
                    continue;
                }
                stack.push((name.clone(), ctx.clone()));
                match name.as_str() {
                    "b" | "strong" => ctx.chars.bold = Some(true),
                    "i" | "em" => ctx.chars.italic = Some(true),
                    "u" | "ins" => ctx.chars.underline = Some(Underline::Single),
                    "s" | "strike" | "del" => ctx.chars.strike = Some(true),
                    "sup" => ctx.chars.vert_align = Some(VertAlign::Super),
                    "sub" => ctx.chars.vert_align = Some(VertAlign::Sub),
                    "code" | "pre" | "tt" => ctx.chars.fonts = Fonts::all("Courier New"),
                    "a" => {
                        if let Some(h) = attr("href").filter(|h| !h.starts_with("javascript:")) {
                            ctx.chars.link = Some(h.into());
                            ctx.chars.style = Some("Hyperlink".into());
                        }
                    }
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        ctx.para.style = Some(format!("Heading{}", &name[1..]).into());
                    }
                    "blockquote" => ctx.para.indent_left = Some(ctx.para.indent_left.unwrap_or(0) + 720),
                    "ul" | "ol" => {
                        let ordered = name == "ol";
                        let id = list_ids(doc, ordered);
                        lists.push((id, ordered));
                        let level = ctx.list.map_or(0, |(_, l)| l + 1);
                        ctx.list = Some((ordered, level.min(8)));
                    }
                    "table" => tables.push((Vec::new(), Vec::new())),
                    "tr" => {
                        if let Some((rows, _)) = tables.last_mut() {
                            rows.push(Vec::new());
                        }
                    }
                    "td" | "th" => {
                        if let Some((rows, _)) = tables.last_mut() {
                            if rows.is_empty() {
                                rows.push(Vec::new());
                            }
                            rows.last_mut().unwrap().push(Vec::new());
                        }
                        if name == "th" {
                            ctx.chars.bold = Some(true);
                        }
                    }
                    _ => {}
                }
                if name == "pre" {
                    ctx.pre = true;
                }
                // Google Docs wraps pasted content in <b style="font-weight:normal">.
                if let Some(st) = attr("style") {
                    let around = ctx.chars.highlight;
                    apply_css(st, &mut ctx);
                    if matches!(name.as_str(), "td" | "th")
                        && let Some(Highlight::Rgb(c)) = std::mem::replace(&mut ctx.chars.highlight, around).filter(|h| Some(*h) != around)
                        && let Some((rows, shaded)) = tables.last_mut()
                    {
                        shaded.push((rows.len() - 1, rows.last().unwrap().len() - 1, c));
                    }
                }
            }
            Tok::Close(name) => {
                let block = matches!(name.as_str(), "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "blockquote" | "pre" | "td" | "th" | "tr" | "table" | "ul" | "ol");
                if block {
                    flush(&mut cur, &mut tables, &mut blocks);
                }
                if let Some(i) = stack.iter().rposition(|(n, _)| *n == name) {
                    ctx = stack[i].1.clone();
                    stack.truncate(i);
                }
                match name.as_str() {
                    "ul" | "ol" => {
                        lists.pop();
                    }
                    "table" => {
                        if let Some((rows, shaded)) = tables.pop() {
                            // (Rows without cells go.)
                            let shaded = shaded.into_iter().map(|(r, c, color)| (rows[..r].iter().filter(|r| !r.is_empty()).count(), c, color)).collect::<Vec<_>>();
                            let rows: Vec<Vec<Vec<Block>>> = rows.into_iter().filter(|r| !r.is_empty()).collect();
                            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
                            if cols > 0 {
                                let width = doc.final_section.text_width();
                                let mut t = Table::new(rows.len(), cols, width, Arc::default());
                                for (ri, r) in rows.into_iter().enumerate() {
                                    for (ci, mut cell) in r.into_iter().enumerate() {
                                        if cell.is_empty() {
                                            cell.push(Block::para(Paragraph::default()));
                                        }
                                        t.rows[ri].cells[ci].blocks = cell;
                                    }
                                }
                                for (r, c, color) in shaded {
                                    t.rows[r].cells[c].props.shading = Some(Some(color));
                                }
                                target(&mut tables, &mut blocks).push(Block::Table(Arc::new(t)));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    flush(&mut cur, &mut tables, &mut blocks);
    blocks
}

/// Opens an HTML file as a document.
pub fn read(html: &str) -> Document {
    let mut doc = Document::default();
    let blocks = read_blocks(html, &mut doc);
    if !blocks.is_empty() {
        doc.body = blocks;
    }
    doc.preserved = Arc::new(Preserved { format: SourceFormat::Html, ..Default::default() });
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_docs_paste() {
        let html = r#"<meta charset="utf-8"><b style="font-weight:normal;" id="docs-internal-guid-1"><p dir="ltr" style="line-height:1.38;"><span style="font-size:11pt;font-family:Arial,sans-serif;color:#000000;font-weight:700;">Bold</span><span style="font-size:11pt;font-family:Arial;"> plain &amp; simple</span></p><ul><li><p><span>one</span></p></li><li><p><span>two</span></p></li></ul></b>"#;
        let mut doc = Document::default();
        let blocks = read_blocks(html, &mut doc);
        let paras: Vec<&Paragraph> = blocks.iter().filter_map(|b| b.as_para()).collect();
        assert_eq!(paras[0].text, "Bold plain & simple");
        assert_eq!(paras[0].runs[0].props.bold, Some(true));
        assert_eq!(paras[0].runs[1].props.bold, Some(false));
        assert_eq!(paras.len(), 3);
        assert!(matches!(paras[1].props.numbering, Some(Some(_))));
    }

    #[test]
    fn base64_roundtrip() {
        let d = b"hello world!";
        assert_eq!(unbase64(&base64(d)), d);
    }
}
