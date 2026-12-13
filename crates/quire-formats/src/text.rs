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
    let mut doc = Document::default();
    let numbering = Arc::make_mut(&mut doc.numbering);
    let bullets = numbering.add_list(ListKind::Bullet);
    let numbers = numbering.add_list(ListKind::Numbered);
    let mut blocks = Vec::new();
    let mut in_code = false;
    for line in s.replace("\r\n", "\n").split('\n') {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        let mut p = Paragraph::default();
        if in_code {
            let c = Arc::new(CharProps { fonts: Fonts::all("Courier New"), ..Default::default() });
            p.insert_str(0, line, &c);
            p.mark = c;
            blocks.push(Block::para(p));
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
        inline_markdown(content, &CharProps::default(), &mut p);
        blocks.push(Block::para(p));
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
                for (i, r) in p.runs.iter().enumerate() {
                    let t: String = p.text[p.run_range(i)].chars().filter(|&c| c != OBJ).collect();
                    let t = t.replace('\n', "  \n");
                    let mut s = t.clone();
                    if r.props.italic == Some(true) && !s.trim().is_empty() {
                        s = format!("*{s}*");
                    }
                    if r.props.bold == Some(true) && !s.trim().is_empty() {
                        s = format!("**{s}**");
                    }
                    if r.props.strike == Some(true) && !s.trim().is_empty() {
                        s = format!("~~{s}~~");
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
    out
}
