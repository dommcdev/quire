//! Rich Text Format (RTF) import and export.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use quire_model::units::Twips;
use quire_model::*;

use crate::Error;

#[derive(Clone, Default)]
struct State {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    size: Option<u16>,
    font: Option<usize>,
    color: Option<usize>,
    vert: VertAlign,
    uc: usize,
    skip_group: bool,
}

#[derive(Clone, Default)]
struct ParaState {
    align: Option<Align>,
    indent_left: Option<Twips>,
    indent_right: Option<Twips>,
    indent_first: Option<Twips>,
    space_before: Option<Twips>,
    space_after: Option<Twips>,
    in_table: bool,
}

impl State {
    fn to_char_props(&self, fonts: &HashMap<usize, String>, colors: &[Option<Rgb>]) -> Arc<CharProps> {
        let mut c = CharProps::default();
        if self.bold {
            c.bold = Some(true);
        }
        if self.italic {
            c.italic = Some(true);
        }
        if self.underline {
            c.underline = Some(Underline::Single);
        }
        if self.strike {
            c.strike = Some(true);
        }
        if let Some(sz) = self.size {
            c.size = Some(sz);
        }
        if let Some(fi) = self.font
            && let Some(name) = fonts.get(&fi)
        {
            c.fonts = Fonts::all(name);
        }
        if let Some(ci) = self.color
            && let Some(Some(rgb)) = colors.get(ci)
        {
            c.color = Some(Color::Rgb(*rgb));
        }
        if self.vert != VertAlign::Baseline {
            c.vert_align = Some(self.vert);
        }
        Arc::new(c)
    }
}

fn cp1252(b: u8) -> char {
    match b {
        0x80 => '€', 0x82 => '‚', 0x83 => 'ƒ', 0x84 => '„', 0x85 => '…', 0x86 => '†', 0x87 => '‡',
        0x88 => 'ˆ', 0x89 => '‰', 0x8A => 'Š', 0x8B => '‹', 0x8C => 'Œ', 0x8E => 'Ž', 0x91 => '‘',
        0x92 => '’', 0x93 => '“', 0x94 => '”', 0x95 => '•', 0x96 => '–', 0x97 => '—', 0x98 => '˜',
        0x99 => '™', 0x9A => 'š', 0x9B => '›', 0x9C => 'œ', 0x9E => 'ž', 0x9F => 'Ÿ',
        _ => b as char,
    }
}

fn parse_colortbl(s: &str) -> Vec<Option<Rgb>> {
    let mut out = Vec::new();
    let mut r = 0u32;
    let mut g = 0u32;
    let mut b = 0u32;
    let mut any = false;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b';' => {
                out.push(any.then_some(Rgb((r << 16) | (g << 8) | b)));
                r = 0;
                g = 0;
                b = 0;
                any = false;
                i += 1;
            }
            b'\\' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let word = &s[start..i];
                let num_start = i;
                if i < bytes.len() && bytes[i] == b'-' {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let val = s[num_start..i].parse::<u32>().unwrap_or(0).min(255);
                if i < bytes.len() && bytes[i] == b' ' {
                    i += 1;
                }
                match word {
                    "red" => { r = val; any = true; }
                    "green" => { g = val; any = true; }
                    "blue" => { b = val; any = true; }
                    _ => {}
                }
            }
            _ => i += 1,
        }
    }
    out
}

fn parse_fonttbl(s: &str) -> HashMap<usize, String> {
    let mut out = HashMap::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut cur_id: Option<usize> = None;
    let mut name = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'}' => {
                if let Some(id) = cur_id.take() {
                    let n = name.trim().trim_end_matches(';').trim().to_owned();
                    if !n.is_empty() {
                        out.insert(id, n);
                    }
                }
                name.clear();
                i += 1;
            }
            b';' => {
                if let Some(id) = cur_id.take() {
                    let n = name.trim().to_owned();
                    if !n.is_empty() {
                        out.insert(id, n);
                    }
                }
                name.clear();
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    break;
                }
                if !bytes[i].is_ascii_alphabetic() {
                    i += 1;
                    continue;
                }
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let word = &s[start..i];
                let ns = i;
                if i < bytes.len() && bytes[i] == b'-' {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let num = s[ns..i].parse::<usize>().ok();
                if i < bytes.len() && bytes[i] == b' ' {
                    i += 1;
                }
                if word == "f"
                    && let Some(id) = num
                {
                    cur_id = Some(id);
                    name.clear();
                }
            }
            b'\r' | b'\n' => i += 1,
            c => {
                if cur_id.is_some() {
                    name.push(c as char);
                }
                i += 1;
            }
        }
    }
    out
}

/// Reads an RTF document into a [`Document`].
pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    let src = String::from_utf8_lossy(bytes);
    if !src.trim_start().starts_with("{\\rtf") {
        return Err(Error::Format("not an RTF document".into()));
    }
    let raw = src.as_bytes();
    let mut fonts: HashMap<usize, String> = HashMap::new();
    let mut colors: Vec<Option<Rgb>> = Vec::new();
    let mut stack: Vec<State> = vec![State { uc: 1, ..Default::default() }];
    let mut para_st = ParaState::default();
    let mut blocks: Vec<Block> = Vec::new();
    let mut cur_para = Paragraph::default();
    let mut cur_row_cells: Vec<Vec<Block>> = Vec::new();
    let mut cur_cell_blocks: Vec<Block> = Vec::new();
    let mut pending_rows: Vec<Row> = Vec::new();

    let flush_table = |pending_rows: &mut Vec<Row>, blocks: &mut Vec<Block>| {
        if pending_rows.is_empty() {
            return;
        }
        let mut rows = std::mem::take(pending_rows);
        let ncols = rows.iter().map(|r| r.cells.len()).max().unwrap_or(1).max(1);
        let cw = 9360 / ncols as Twips;
        for c in rows.iter_mut().flat_map(|r| &mut r.cells).filter(|c| c.props.width.w == 0) {
            c.props.width = TblWidth { w: cw * c.span() as i32, kind: WidthType::Dxa };
        }
        let bdr = Border::single(4, Rgb::BLACK);
        let tbl = Table {
            props: TableProps {
                width: TblWidth { w: 0, kind: WidthType::Auto },
                borders: Some(Borders {
                    top: Some(bdr),
                    left: Some(bdr),
                    bottom: Some(bdr),
                    right: Some(bdr),
                    between: Some(bdr),
                    inside_v: Some(bdr),
                    ..Default::default()
                }),
                cell_margins: Margins { top: None, left: Some(100), bottom: None, right: Some(100) },
                ..Default::default()
            },
            grid: vec![cw; ncols],
            rows,
            rev: next_rev(),
        };
        blocks.push(Block::Table(Arc::new(tbl)));
    };

    let apply_para_props = |p: &mut Paragraph, ps: &ParaState| {
        p.props.align = ps.align;
        p.props.indent_left = ps.indent_left;
        p.props.indent_right = ps.indent_right;
        p.props.indent_first = ps.indent_first;
        p.props.space_before = ps.space_before;
        p.props.space_after = ps.space_after;
    };

    let mut i = 0usize;
    let mut skip_chars = 0usize;
    let mut sect = Section::default();

    while i < raw.len() {
        let ch = raw[i];
        let skipping = stack.last().is_some_and(|s| s.skip_group);
        match ch {
            b'{' => {
                let mut next = stack.last().cloned().unwrap_or_else(|| State { uc: 1, ..Default::default() });
                // Inspect group destination right after `{`.
                let mut j = i + 1;
                while j < raw.len() && raw[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j + 1 < raw.len() && raw[j] == b'\\' {
                    if raw[j + 1] == b'*' {
                        next.skip_group = true;
                    } else if raw[j + 1].is_ascii_alphabetic() {
                        let ws = j + 1;
                        let mut we = ws;
                        while we < raw.len() && raw[we].is_ascii_alphabetic() {
                            we += 1;
                        }
                        let dest = &src[ws..we];
                        if dest == "fonttbl" || dest == "colortbl" {
                            // Extract the whole balanced group and parse it directly.
                            let mut depth = 1usize;
                            let mut k = i + 1;
                            while k < raw.len() && depth > 0 {
                                match raw[k] {
                                    b'\\' => k += 2,
                                    b'{' => { depth += 1; k += 1; }
                                    b'}' => { depth -= 1; k += 1; }
                                    _ => k += 1,
                                }
                            }
                            let inner = &src[we..k.saturating_sub(1)];
                            if dest == "fonttbl" {
                                fonts = parse_fonttbl(inner);
                            } else {
                                colors = parse_colortbl(inner);
                            }
                            i = k;
                            continue;
                        }
                        if matches!(
                            dest,
                            "stylesheet" | "info" | "pict" | "object" | "header" | "headerl" | "headerr" | "headerf"
                                | "footer" | "footerl" | "footerr" | "footerf" | "listtable" | "listoverridetable"
                                | "revtbl" | "rsidtbl" | "generator" | "themedata" | "colorschememapping"
                                | "datastore" | "latentstyles" | "fldinst"
                        ) {
                            next.skip_group = true;
                        }
                    }
                }
                stack.push(next);
                i += 1;
            }
            b'}' => {
                if stack.len() > 1 {
                    stack.pop();
                }
                i += 1;
            }
            b'\r' | b'\n' => i += 1,
            b'\\' => {
                i += 1;
                if i >= raw.len() {
                    break;
                }
                let b = raw[i];
                if !b.is_ascii_alphabetic() {
                    i += 1;
                    if skipping {
                        if b == b'\'' {
                            i = (i + 2).min(raw.len());
                        }
                        continue;
                    }
                    let cp = stack.last().unwrap().to_char_props(&fonts, &colors);
                    match b {
                        b'\\' | b'{' | b'}' => {
                            let s = (b as char).to_string();
                            let at = cur_para.len();
                            cur_para.insert_str(at, &s, &cp);
                        }
                        b'~' => {
                            let at = cur_para.len();
                            cur_para.insert_str(at, "\u{00A0}", &cp);
                        }
                        b'-' | b'_' => {
                            let at = cur_para.len();
                            cur_para.insert_str(at, "-", &cp);
                        }
                        b'\'' => {
                            if i + 2 <= raw.len() {
                                if let Ok(v) = u8::from_str_radix(&src[i..i + 2], 16) {
                                    if skip_chars > 0 {
                                        skip_chars -= 1;
                                    } else {
                                        let mut buf = [0u8; 4];
                                        let s = cp1252(v).encode_utf8(&mut buf);
                                        let at = cur_para.len();
                                        cur_para.insert_str(at, s, &cp);
                                    }
                                }
                                i += 2;
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                let ws = i;
                while i < raw.len() && raw[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let word = &src[ws..i];
                let ns = i;
                if i < raw.len() && raw[i] == b'-' {
                    i += 1;
                }
                while i < raw.len() && raw[i].is_ascii_digit() {
                    i += 1;
                }
                let param = if i > ns { src[ns..i].parse::<i32>().ok() } else { None };
                if i < raw.len() && raw[i] == b' ' {
                    i += 1;
                }
                if skipping {
                    continue;
                }
                let st = stack.last_mut().unwrap();
                match word {
                    "b" => st.bold = param != Some(0),
                    "i" => st.italic = param != Some(0),
                    "ul" | "uld" | "uldb" | "ulth" | "ulw" => st.underline = param != Some(0),
                    "ulnone" => st.underline = false,
                    "strike" | "striked" => st.strike = param != Some(0),
                    "super" => st.vert = VertAlign::Super,
                    "sub" => st.vert = VertAlign::Sub,
                    "nosupersub" => st.vert = VertAlign::Baseline,
                    "fs" => {
                        if let Some(v) = param.filter(|&v| v > 0) {
                            st.size = Some(v.clamp(2, 3276) as u16);
                        }
                    }
                    "f" => st.font = param.and_then(|v| usize::try_from(v).ok()),
                    "cf" => st.color = param.and_then(|v| usize::try_from(v).ok()),
                    "uc" => st.uc = param.unwrap_or(1).max(0) as usize,
                    "plain" => {
                        let uc = st.uc;
                        *st = State { uc, ..Default::default() };
                    }
                    "pard" => para_st = ParaState::default(),
                    "intbl" => para_st.in_table = true,
                    "ql" => para_st.align = Some(Align::Left),
                    "qc" => para_st.align = Some(Align::Center),
                    "qr" => para_st.align = Some(Align::Right),
                    "qj" => para_st.align = Some(Align::Justify),
                    "qk" => {
                        para_st.align = Some(match param {
                            Some(20) => Align::HighKashida,
                            Some(10) => Align::MediumKashida,
                            _ => Align::LowKashida,
                        })
                    }
                    "li" => para_st.indent_left = param,
                    "ri" => para_st.indent_right = param,
                    "fi" => para_st.indent_first = param,
                    "sb" => para_st.space_before = param,
                    "sa" => para_st.space_after = param,
                    "paperw" => if let Some(v) = param.filter(|&v| v > 0) { sect.page_w = v; },
                    "paperh" => if let Some(v) = param.filter(|&v| v > 0) { sect.page_h = v; },
                    "margl" => if let Some(v) = param.filter(|&v| v >= 0) { sect.margin_left = v; },
                    "margr" => if let Some(v) = param.filter(|&v| v >= 0) { sect.margin_right = v; },
                    "margt" => if let Some(v) = param.filter(|&v| v >= 0) { sect.margin_top = v; },
                    "margb" => if let Some(v) = param.filter(|&v| v >= 0) { sect.margin_bottom = v; },
                    "u" => {
                        if let Some(code) = param {
                            let u16_val = if code < 0 { (code + 65536) as u32 } else { code as u32 };
                            if let Some(c) = char::from_u32(u16_val) {
                                let cp = st.to_char_props(&fonts, &colors);
                                let mut buf = [0u8; 4];
                                let at = cur_para.len();
                                cur_para.insert_str(at, c.encode_utf8(&mut buf), &cp);
                                skip_chars = st.uc;
                            }
                        }
                    }
                    "tab" => {
                        let cp = st.to_char_props(&fonts, &colors);
                        let at = cur_para.len();
                        cur_para.insert_str(at, "\t", &cp);
                    }
                    "line" => {
                        let cp = st.to_char_props(&fonts, &colors);
                        let at = cur_para.len();
                        let mut buf = [0u8; 4];
                        cur_para.insert_str(at, LINE_BREAK.encode_utf8(&mut buf), &cp);
                    }
                    "page" => {
                        let cp = st.to_char_props(&fonts, &colors);
                        let at = cur_para.len();
                        let mut buf = [0u8; 4];
                        cur_para.insert_str(at, PAGE_BREAK.encode_utf8(&mut buf), &cp);
                    }
                    "emdash" | "endash" | "lquote" | "rquote" | "ldblquote" | "rdblquote" | "bullet" => {
                        let sym = match word {
                            "emdash" => "—",
                            "endash" => "–",
                            "lquote" => "‘",
                            "rquote" => "’",
                            "ldblquote" => "“",
                            "rdblquote" => "”",
                            _ => "•",
                        };
                        let cp = st.to_char_props(&fonts, &colors);
                        let at = cur_para.len();
                        cur_para.insert_str(at, sym, &cp);
                    }
                    "cell" => {
                        let mut p = std::mem::take(&mut cur_para);
                        apply_para_props(&mut p, &para_st);
                        cur_cell_blocks.push(Block::para(p));
                        cur_row_cells.push(std::mem::take(&mut cur_cell_blocks));
                    }
                    "row" => {
                        if !cur_cell_blocks.is_empty() || !cur_para.is_empty() {
                            let mut p = std::mem::take(&mut cur_para);
                            apply_para_props(&mut p, &para_st);
                            cur_cell_blocks.push(Block::para(p));
                            cur_row_cells.push(std::mem::take(&mut cur_cell_blocks));
                        }
                        if !cur_row_cells.is_empty() {
                            let cells = std::mem::take(&mut cur_row_cells)
                                .into_iter()
                                .map(|cb| Cell { props: CellProps::default(), blocks: cb })
                                .collect();
                            pending_rows.push(Row { props: RowProps::default(), cells });
                        }
                    }
                    "par" => {
                        let mut p = std::mem::take(&mut cur_para);
                        apply_para_props(&mut p, &para_st);
                        if para_st.in_table {
                            cur_cell_blocks.push(Block::para(p));
                        } else {
                            flush_table(&mut pending_rows, &mut blocks);
                            blocks.push(Block::para(p));
                        }
                    }
                    _ => {}
                }
            }
            _ => {
                if skipping {
                    i += 1;
                    continue;
                }
                if skip_chars > 0 {
                    skip_chars -= 1;
                    i += 1;
                    continue;
                }
                let cp = stack.last().unwrap().to_char_props(&fonts, &colors);
                let mut text = String::new();
                while i < raw.len() && !matches!(raw[i], b'{' | b'}' | b'\\' | b'\r' | b'\n') {
                    if skip_chars > 0 {
                        skip_chars -= 1;
                        i += 1;
                        continue;
                    }
                    let c = src[i..].chars().next().unwrap();
                    text.push(c);
                    i += c.len_utf8();
                }
                if !text.is_empty() {
                    let at = cur_para.len();
                    cur_para.insert_str(at, &text, &cp);
                }
            }
        }
    }
    flush_table(&mut pending_rows, &mut blocks);
    if !cur_para.is_empty() || blocks.is_empty() {
        apply_para_props(&mut cur_para, &para_st);
        blocks.push(Block::para(cur_para));
    }
    let mut doc = Document::default();
    doc.body = blocks;
    sect.sanitize_geometry();
    doc.final_section = Arc::new(sect);
    doc.preserved = Arc::new(Preserved { format: SourceFormat::Rtf, ..Default::default() });
    doc.styles_changed();
    Ok(doc)
}

/// Writes a [`Document`] as clean RTF 1.x with font/color tables, paragraph formatting, and tables.
pub fn write(doc: &Document) -> Vec<u8> {
    let mut fonts: Vec<String> = vec!["Calibri".into()];
    let mut colors: Vec<Rgb> = Vec::new();
    let mut intern_font = |name: &str| -> usize {
        if let Some(i) = fonts.iter().position(|f| f == name) {
            i
        } else {
            fonts.push(name.to_owned());
            fonts.len() - 1
        }
    };
    let mut intern_color = |rgb: Rgb| -> usize {
        if let Some(i) = colors.iter().position(|c| *c == rgb) {
            i + 1
        } else {
            colors.push(rgb);
            colors.len()
        }
    };

    // Pass 1: collect fonts & colors.
    let mut body = String::new();
    let emit_para = |p: &Paragraph,
                     in_table: bool,
                     out: &mut String,
                     intern_font: &mut dyn FnMut(&str) -> usize,
                     intern_color: &mut dyn FnMut(Rgb) -> usize| {
        let rp = doc.styles.resolve_para(&p.props, &doc.numbering);
        out.push_str("\\pard");
        if in_table {
            out.push_str("\\intbl");
        }
        match rp.align {
            Some(Align::Center) => out.push_str("\\qc"),
            Some(Align::Right) => out.push_str("\\qr"),
            Some(Align::Justify) => out.push_str("\\qj"),
            Some(Align::LowKashida) => out.push_str("\\qk0"),
            Some(Align::MediumKashida) => out.push_str("\\qk10"),
            Some(Align::HighKashida) => out.push_str("\\qk20"),
            Some(Align::Distribute) => out.push_str("\\qd"),
            _ => out.push_str("\\ql"),
        }
        if let Some(v) = rp.indent_left {
            write!(out, "\\li{v}").ok();
        }
        if let Some(v) = rp.indent_right {
            write!(out, "\\ri{v}").ok();
        }
        if let Some(v) = rp.indent_first {
            write!(out, "\\fi{v}").ok();
        }
        if let Some(v) = rp.space_before {
            write!(out, "\\sb{v}").ok();
        }
        if let Some(v) = rp.space_after {
            write!(out, "\\sa{v}").ok();
        }
        out.push(' ');
        let pstyle = doc.styles.para_style_id(&p.props);
        let mut start = 0;
        for run in p.looks().iter() {
            let txt = &p.text[start..run.end as usize];
            start = run.end as usize;
            let rc = doc.styles.resolve_char(pstyle, &run.props);
            let font_name = rc
                .fonts
                .ascii
                .as_ref()
                .or(rc.fonts.h_ansi.as_ref())
                .map(|fr| match fr {
                    FontRef::Name(n) => n.as_ref(),
                    FontRef::Theme(tf) => {
                        if tf.is_major() { &*doc.theme.major_latin } else { &*doc.theme.minor_latin }
                    }
                })
                .unwrap_or("Calibri");
            let fi = intern_font(font_name);
            let sz = rc.size.unwrap_or(22);
            write!(out, "{{\\f{fi}\\fs{sz}").ok();
            if rc.bold == Some(true) {
                out.push_str("\\b");
            }
            if rc.italic == Some(true) {
                out.push_str("\\i");
            }
            if rc.underline.is_some_and(|u| u != Underline::None) {
                out.push_str("\\ul");
            }
            if rc.strike == Some(true) || rc.dstrike == Some(true) {
                out.push_str("\\strike");
            }
            match rc.vert_align {
                Some(VertAlign::Super) => out.push_str("\\super"),
                Some(VertAlign::Sub) => out.push_str("\\sub"),
                _ => {}
            }
            if let Some(rgb) = rc.color.and_then(Color::rgb) {
                let ci = intern_color(rgb);
                write!(out, "\\cf{ci}").ok();
            }
            out.push(' ');
            for c in txt.chars() {
                match c {
                    OBJ => {}
                    '\\' => out.push_str("\\\\"),
                    '{' => out.push_str("\\{"),
                    '}' => out.push_str("\\}"),
                    '\t' => out.push_str("\\tab "),
                    c if c == LINE_BREAK => out.push_str("\\line "),
                    c if c == PAGE_BREAK => out.push_str("\\page "),
                    c if (c as u32) < 128 => out.push(c),
                    c => {
                        let mut u16s = [0u16; 2];
                        for u in c.encode_utf16(&mut u16s) {
                            write!(out, "\\u{}?", *u as i16).ok();
                        }
                    }
                }
            }
            out.push('}');
        }
    };

    for (bi, b) in doc.body.iter().enumerate() {
        match b {
            Block::Para(p) => {
                emit_para(p, false, &mut body, &mut intern_font, &mut intern_color);
                if bi + 1 < doc.body.len() {
                    body.push_str("\\par\n");
                }
            }
            Block::Table(t) => {
                for row in &t.rows {
                    body.push_str("\\trowd\\trgaph100");
                    let mut x = 0i32;
                    for (ci, _) in row.cells.iter().enumerate() {
                        x += t.grid.get(ci).copied().unwrap_or(2000);
                        write!(body, "\\cellx{x}").ok();
                    }
                    body.push('\n');
                    for cell in &row.cells {
                        for (pi, cb) in cell.blocks.iter().enumerate() {
                            if let Block::Para(p) = cb {
                                emit_para(p, true, &mut body, &mut intern_font, &mut intern_color);
                                if pi + 1 < cell.blocks.len() {
                                    body.push_str("\\par\n");
                                }
                            }
                        }
                        body.push_str("\\cell\n");
                    }
                    body.push_str("\\row\n");
                }
            }
        }
    }

    let s = &doc.final_section;
    let mut out = String::with_capacity(body.len() + 256);
    out.push_str("{\\rtf1\\ansi\\ansicpg1252\\deff0\\uc1\n{\\fonttbl");
    for (i, f) in fonts.iter().enumerate() {
        write!(out, "{{\\f{i}\\fnil {f};}}").ok();
    }
    out.push_str("}\n");
    if !colors.is_empty() {
        out.push_str("{\\colortbl;");
        for c in &colors {
            write!(out, "\\red{}\\green{}\\blue{};", c.r(), c.g(), c.b()).ok();
        }
        out.push_str("}\n");
    }
    write!(
        out,
        "\\paperw{}\\paperh{}\\margl{}\\margr{}\\margt{}\\margb{}\n",
        s.page_w, s.page_h, s.margin_left, s.margin_right, s.margin_top, s.margin_bottom
    )
    .ok();
    out.push_str(&body);
    out.push('}');
    out.into_bytes()
}
