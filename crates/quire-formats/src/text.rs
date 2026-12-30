//! Plain text and Markdown.

use std::sync::Arc;

use quire_model::*;

/// One paragraph per line.
pub fn read_plain(s: &str) -> Document {
    let mut doc = Document::default();
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    doc.body = s.split('\n').map(|l| Block::para(Paragraph::new(l, Arc::default()))).collect();
    if doc.body.is_empty() {
        doc.body.push(Block::para(Paragraph::default()));
    }
    doc.preserved = Arc::new(Preserved { format: SourceFormat::Txt, ..Default::default() });
    doc
}

/// Inline Markdown (`**bold**`, `*italic*`, `~~strike~~`, `` `code` ``, `[text](url)`) into runs.
pub fn inline_markdown(src: &str, base: &CharProps, p: &mut Paragraph) {
    let mut bold = false;
    let mut italic = false;
    let mut strike = false;
    let mut buf = String::new();
    let flush = |buf: &mut String, p: &mut Paragraph, bold: bool, italic: bool, strike: bool, link: Option<&str>, code: bool| {
        if buf.is_empty() {
            return;
        }
        let mut c = base.clone();
        if bold {
            c.bold = Some(true);
        }
        if italic {
            c.italic = Some(true);
        }
        if strike {
            c.strike = Some(true);
        }
        if code {
            c.fonts = Fonts::all("Courier New");
        }
        if let Some(l) = link {
            c.link = Some(l.into());
            c.style = Some("Hyperlink".into());
        }
        let at = p.len();
        p.insert_str(at, buf, &Arc::new(c));
        buf.clear();
    };
    let b = src.as_bytes();
    let mut i = 0;
    while i < src.len() {
        let rest = &src[i..];
        if rest.starts_with("**") || rest.starts_with("__") {
            flush(&mut buf, p, bold, italic, strike, None, false);
            bold = !bold;
            i += 2;
            continue;
        }
        if rest.starts_with("~~") {
            flush(&mut buf, p, bold, italic, strike, None, false);
            strike = !strike;
            i += 2;
            continue;
        }
        if (b[i] == b'*' || b[i] == b'_') && (italic || rest[1..].contains(b[i] as char)) {
            flush(&mut buf, p, bold, italic, strike, None, false);
            italic = !italic;
            i += 1;
            continue;
        }
        if b[i] == b'`'
            && let Some(end) = rest[1..].find('`')
        {
            flush(&mut buf, p, bold, italic, strike, None, false);
            buf.push_str(&rest[1..1 + end]);
            flush(&mut buf, p, bold, italic, strike, None, true);
            i += end + 2;
            continue;
        }
        if b[i] == b'['
            && let Some(close) = rest.find("](")
            && let Some(end) = rest[close..].find(')')
        {
            flush(&mut buf, p, bold, italic, strike, None, false);
            let text = &rest[1..close];
            let url = &rest[close + 2..close + end];
            buf.push_str(text);
            flush(&mut buf, p, bold, italic, strike, Some(url), false);
            i += close + end + 1;
            continue;
        }
        let ch = rest.chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }
    flush(&mut buf, p, bold, italic, strike, None, false);
}

pub fn read_markdown(s: &str) -> Document {
    use std::collections::HashMap;
    let mut doc = Document::default();
    let numbering = Arc::make_mut(&mut doc.numbering);
    let bullets = numbering.add_list(ListKind::Bullet);
    let numbers = numbering.add_list(ListKind::Numbered);
    let norm = s.replace("\r\n", "\n");
    let lines: Vec<&str> = norm.split('\n').collect();

    // First pass: collect footnote definitions (`[^label]: text`).
    let mut fn_defs: HashMap<String, String> = HashMap::new();
    let mut fn_ids: HashMap<String, u32> = HashMap::new();
    let mut fn_list: Vec<Note> = Vec::new();
    let mut is_fn_def = vec![false; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        if let Some(rest) = line.strip_prefix("[^")
            && let Some((label, body)) = rest.split_once("]:")
            && !label.is_empty()
        {
            fn_defs.insert(label.to_owned(), body.trim().to_owned());
            is_fn_def[i] = true;
        }
    }

    let mut parse_inline_with_fn = |src: &str, p: &mut Paragraph| {
        let mut i = 0usize;
        let mut seg_start = 0usize;
        while i < src.len() {
            let rest = &src[i..];
            if rest.starts_with("[^")
                && let Some(end) = rest[2..].find(']')
            {
                let label = &rest[2..2 + end];
                if let Some(def) = fn_defs.get(label) {
                    if i > seg_start {
                        inline_markdown(&src[seg_start..i], &CharProps::default(), p);
                    }
                    let id = *fn_ids.entry(label.to_owned()).or_insert_with(|| {
                        let id = (fn_list.len() + 1) as u32;
                        let mut np = Paragraph::default();
                        inline_markdown(def, &CharProps::default(), &mut np);
                        fn_list.push(Note { mark: None, id, blocks: vec![Block::para(np)] });
                        id
                    });
                    let at = p.len();
                    p.insert_object(at, Inline::FootnoteRef(id), &Arc::default());
                    i += end + 3;
                    seg_start = i;
                    continue;
                }
            }
            let ch = rest.chars().next().unwrap();
            i += ch.len_utf8();
        }
        if seg_start < src.len() {
            inline_markdown(&src[seg_start..], &CharProps::default(), p);
        }
    };

    let split_pipe_row = |line: &str| -> Vec<String> {
        let trimmed = line.trim().trim_start_matches('|').trim_end_matches('|');
        let mut cells = Vec::new();
        let mut cur = String::new();
        let mut esc = false;
        for ch in trimmed.chars() {
            if esc {
                cur.push(ch);
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '|' {
                cells.push(cur.trim().to_owned());
                cur.clear();
            } else {
                cur.push(ch);
            }
        }
        cells.push(cur.trim().to_owned());
        cells
    };
    let is_sep_row = |line: &str| -> bool {
        let t = line.trim();
        t.contains('|') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t')) && t.contains('-')
    };

    let mut blocks = Vec::new();
    let mut in_code = false;
    let mut li = 0usize;
    while li < lines.len() {
        if is_fn_def[li] {
            li += 1;
            continue;
        }
        let line = lines[li];
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            li += 1;
            continue;
        }
        if !in_code
            && line.trim().contains('|')
            && li + 1 < lines.len()
            && is_sep_row(lines[li + 1])
        {
            let hdr = split_pipe_row(line);
            let ncols = hdr.len().max(1);
            let mut rows = Vec::new();
            let make_row = |cells_txt: Vec<String>, bold_hdr: bool, parse_fn: &mut dyn FnMut(&str, &mut Paragraph)| -> Row {
                let mut cells = Vec::with_capacity(ncols);
                for ci in 0..ncols {
                    let mut p = Paragraph::default();
                    let txt = cells_txt.get(ci).map(String::as_str).unwrap_or("");
                    parse_fn(txt, &mut p);
                    if bold_hdr {
                        for r in &mut p.runs {
                            let mut cp = (*r.props).clone();
                            cp.bold = Some(true);
                            r.props = Arc::new(cp);
                        }
                    }
                    cells.push(Cell { props: CellProps::default(), blocks: vec![Block::para(p)] });
                }
                Row { props: RowProps { header: bold_hdr, ..Default::default() }, cells }
            };
            rows.push(make_row(hdr, true, &mut parse_inline_with_fn));
            li += 2;
            while li < lines.len() && !is_fn_def[li] && lines[li].trim().contains('|') && !lines[li].trim().is_empty() {
                rows.push(make_row(split_pipe_row(lines[li]), false, &mut parse_inline_with_fn));
                li += 1;
            }
            let cw = 9360 / ncols as i32;
            for c in rows.iter_mut().flat_map(|r| &mut r.cells).filter(|c| c.props.width.w == 0) {
                c.props.width = TblWidth { w: cw * c.span() as i32, kind: WidthType::Dxa };
            }
            let bdr = Border::single(4, Rgb(0xCCCCCC));
            blocks.push(Block::Table(Arc::new(Table {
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
            })));
            continue;
        }
        let mut p = Paragraph::default();
        if in_code {
            let c = Arc::new(CharProps { fonts: Fonts::all("Courier New"), ..Default::default() });
            p.insert_str(0, line, &c);
            p.mark = c;
            blocks.push(Block::para(p));
            li += 1;
            continue;
        }
        let trimmed = line.trim_start();
        let indent = (line.len() - trimmed.len()) / 2;
        let (content, style, list): (&str, Option<&str>, Option<(i32, u8)>) = if let Some(h) = heading(trimmed) {
            (h.1, Some(h.0), None)
        } else if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")).or_else(|| trimmed.strip_prefix("+ ")) {
            (rest, None, Some((bullets, indent.min(8) as u8)))
        } else if let Some((_, rest)) = numbered(trimmed) {
            (rest, None, Some((numbers, indent.min(8) as u8)))
        } else if let Some(rest) = trimmed.strip_prefix("> ") {
            p.props.indent_left = Some(720);
            (rest, None, None)
        } else if matches!(trimmed, "---" | "***" | "___") {
            p.props.borders = Some(Borders { bottom: Some(Border::single(6, Rgb(0x888888))), ..Default::default() });
            ("", None, None)
        } else {
            (line, None, None)
        };
        p.props.style = style.map(Into::into);
        if let Some((id, level)) = list {
            p.props.numbering = Some(Some(NumRef { num_id: id, level }));
        }
        parse_inline_with_fn(content, &mut p);
        blocks.push(Block::para(p));
        li += 1;
    }
    // Collapse blank-line paragraph separators the way Markdown reads them.
    let mut out: Vec<Block> = Vec::new();
    for b in blocks {
        let empty = b.as_para().is_some_and(|p| p.is_empty() && p.props.borders.is_none());
        if empty && out.last().and_then(|l| l.as_para()).is_some_and(|p| p.is_empty()) {
            continue;
        }
        out.push(b);
    }
    while out.last().and_then(|l| l.as_para()).is_some_and(|p| p.is_empty()) && out.len() > 1 {
        out.pop();
    }
    if out.is_empty() {
        out.push(Block::para(Paragraph::default()));
    }
    doc.body = out;
    if !fn_list.is_empty() {
        doc.footnotes = Arc::new(fn_list);
    }
    doc.styles_changed();
    doc.preserved = Arc::new(Preserved { format: SourceFormat::Md, ..Default::default() });
    doc
}

fn heading(s: &str) -> Option<(&'static str, &str)> {
    let n = s.bytes().take_while(|&c| c == b'#').count();
    if n == 0 || n > 6 || !s[n..].starts_with(' ') {
        return None;
    }
    let id = ["Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "Heading6"][n - 1];
    Some((id, s[n + 1..].trim()))
}

fn numbered(s: &str) -> Option<(u32, &str)> {
    let digits = s.bytes().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = &s[digits..];
    let rest = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))?;
    Some((s[..digits].parse().ok()?, rest))
}

/// Markdown for a document (headings, lists, emphasis, links).
pub fn write_markdown(doc: &Document) -> String {
    let mut out = String::new();
    let mut prev_list = false;
    for b in &doc.body {
        match b {
            Block::Para(p) => {
                let style = p.props.style.as_deref().unwrap_or("");
                let resolved = doc.styles.resolve_para(&p.props, &doc.numbering);
                let list = resolved.numbering.flatten();
                if !out.is_empty() && !(list.is_some() && prev_list) {
                    out.push('\n');
                }
                prev_list = list.is_some();
                if let Some(level) = style.strip_prefix("Heading").and_then(|n| n.parse::<usize>().ok()) {
                    out.push_str(&"#".repeat(level.min(6)));
                    out.push(' ');
                } else if style == "Title" {
                    out.push_str("# ");
                } else if let Some(nr) = list {
                    out.push_str(&"  ".repeat(nr.level as usize));
                    match doc.numbering.kind_of(nr.num_id) {
                        Some(ListKind::Numbered) => out.push_str("1. "),
                        Some(ListKind::Check) => out.push_str("- [ ] "),
                        _ => out.push_str("- "),
                    }
                }
                if p.is_empty() && p.props.borders.as_ref().and_then(|b| b.bottom).is_some() {
                    out.push_str("---\n");
                    continue;
                }
                let mut obj_idx = 0usize;
                let mut start = 0;
                for r in p.looks().iter() {
                    let mut seg = String::new();
                    let range = start..r.end as usize;
                    start = range.end;
                    for ch in p.text[range].chars() {
                        if ch == OBJ {
                            if let Some(o) = p.objects.get(obj_idx) {
                                match o {
                                    Inline::Image(img) => {
                                        let alt = img.alt.as_deref().unwrap_or("");
                                        seg.push_str(&format!("![{alt}]({})", img.media));
                                    }
                                    Inline::FootnoteRef(id) | Inline::EndnoteRef(id) => {
                                        seg.push_str(&format!("[^{id}]"));
                                    }
                                    Inline::Eq(eq) => seg.push_str(&eq.plain_text()),
                                    Inline::Ruby(r) => seg.push_str(&r.base.plain_text()),
                                    Inline::Opaque(x) if x.starts_with("<w:ptab") => seg.push('\t'),
                                    _ => {}
                                }
                            }
                            obj_idx += 1;
                        } else if ch == '\n' {
                            seg.push_str("  \n");
                        } else {
                            seg.push(ch);
                        }
                    }
                    let mut s = seg;
                    let is_code = r
                        .props
                        .fonts
                        .ascii
                        .as_ref()
                        .is_some_and(|f| matches!(f, FontRef::Name(n) if n.contains("Courier") || n.contains("Mono")));
                    if is_code && !s.trim().is_empty() {
                        s = format!("`{s}`");
                    } else {
                        if r.props.italic == Some(true) && !s.trim().is_empty() {
                            s = format!("*{s}*");
                        }
                        if r.props.bold == Some(true) && !s.trim().is_empty() {
                            s = format!("**{s}**");
                        }
                        if r.props.strike == Some(true) && !s.trim().is_empty() {
                            s = format!("~~{s}~~");
                        }
                    }
                    if let Some(l) = &r.props.link {
                        s = format!("[{s}]({l})");
                    }
                    out.push_str(&s);
                }
                out.push('\n');
            }
            Block::Table(t) => {
                out.push('\n');
                for (ri, row) in t.rows.iter().enumerate() {
                    out.push('|');
                    for c in &row.cells {
                        let txt: Vec<String> = c.blocks.iter().filter_map(|b| b.as_para()).map(|p| p.plain_text()).collect();
                        out.push(' ');
                        out.push_str(&txt.join(" ").replace('|', "\\|"));
                        out.push_str(" |");
                    }
                    out.push('\n');
                    if ri == 0 {
                        out.push('|');
                        for _ in &row.cells {
                            out.push_str(" --- |");
                        }
                        out.push('\n');
                    }
                }
                prev_list = false;
            }
        }
    }
    if !doc.footnotes.is_empty() || !doc.endnotes.is_empty() {
        out.push('\n');
        for n in doc.footnotes.iter().chain(doc.endnotes.iter()) {
            let txt: Vec<String> = n.blocks.iter().filter_map(|b| b.as_para()).map(|p| p.plain_text()).collect();
            out.push_str(&format!("[^{}]: {}\n", n.id, txt.join(" ")));
        }
    }
    out
}
