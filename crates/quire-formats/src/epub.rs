//! EPUB 3 export: produces a standards-compliant `.epub` archive with navigation TOC from
//! document headings, clean XHTML5 body, tables, embedded images, and footnotes.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use quire_model::*;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::Error;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// Exports `doc` as an EPUB 3 `.epub` byte buffer.
pub fn write(doc: &Document) -> Result<Vec<u8>, Error> {
    let title = doc.title.as_deref().filter(|t| !t.trim().is_empty()).unwrap_or("Untitled document");
    let mut headings: Vec<(String, String)> = Vec::new();
    let mut xhtml_body = String::new();
    let mut used_media: Vec<String> = Vec::new();

    let emit_runs = |p: &Paragraph, out: &mut String, used_media: &mut Vec<String>| {
        let pstyle = doc.styles.para_style_id(&p.props);
        let mut obj_idx = 0usize;
        let mut start = 0;
        for run in p.looks().iter() {
            let range = start..run.end as usize;
            start = range.end;
            let rc = doc.styles.resolve_char(pstyle, &run.props);
            let mut seg = String::new();
            for ch in p.text[range].chars() {
                if ch == OBJ {
                    if let Some(o) = p.objects.get(obj_idx) {
                        match o {
                            Inline::Image(img) => {
                                if !used_media.iter().any(|m| m == &*img.media) {
                                    used_media.push(img.media.to_string());
                                }
                                let alt = img.alt.as_deref().unwrap_or("");
                                write!(seg, "<img src=\"images/{}\" alt=\"{}\"/>", esc(&img.media), esc(alt)).ok();
                            }
                            Inline::FootnoteRef(id) => {
                                write!(seg, "<sup><a href=\"#fn-{id}\">{id}</a></sup>").ok();
                            }
                            Inline::EndnoteRef(id) => {
                                write!(seg, "<sup><a href=\"#en-{id}\">{id}</a></sup>").ok();
                            }
                            _ => {}
                        }
                    }
                    obj_idx += 1;
                } else if ch == LINE_BREAK {
                    seg.push_str("<br/>");
                } else if ch == PAGE_BREAK || ch == COLUMN_BREAK {
                    // Ignored in reflowable EPUB text.
                } else {
                    seg.push_str(&esc(&ch.to_string()));
                }
            }
            if seg.is_empty() {
                continue;
            }
            let mut styles = Vec::new();
            if let Some(rgb) = rc.color.and_then(Color::rgb)
                && rgb != Rgb::BLACK
            {
                styles.push(format!("color:#{}", rgb.hex()));
            }
            if rc.underline.is_some_and(|u| u != Underline::None) {
                styles.push("text-decoration:underline".into());
            }
            if rc.strike == Some(true) || rc.dstrike == Some(true) {
                styles.push("text-decoration:line-through".into());
            }
            let mut wrapped = seg;
            if rc.bold == Some(true) {
                wrapped = format!("<strong>{wrapped}</strong>");
            }
            if rc.italic == Some(true) {
                wrapped = format!("<em>{wrapped}</em>");
            }
            match rc.vert_align {
                Some(VertAlign::Super) => wrapped = format!("<sup>{wrapped}</sup>"),
                Some(VertAlign::Sub) => wrapped = format!("<sub>{wrapped}</sub>"),
                _ => {}
            }
            if !styles.is_empty() {
                wrapped = format!("<span style=\"{}\">{wrapped}</span>", styles.join(";"));
            }
            if let Some(link) = &rc.link {
                wrapped = format!("<a href=\"{}\">{wrapped}</a>", esc(link));
            }
            out.push_str(&wrapped);
        }
    };

    for b in &doc.body {
        match b {
            Block::Para(p) => {
                let style = p.props.style.as_deref().unwrap_or("");
                let tag = if let Some(lvl) = style.strip_prefix("Heading").and_then(|n| n.parse::<usize>().ok()) {
                    let h = lvl.clamp(1, 6);
                    let id = format!("h-{}", headings.len() + 1);
                    let plain = p.plain_text();
                    if !plain.trim().is_empty() {
                        headings.push((id.clone(), plain.trim().to_owned()));
                    }
                    Some((format!("h{h}"), Some(id)))
                } else if style == "Title" {
                    Some(("h1".into(), None))
                } else {
                    Some(("p".into(), None))
                };
                if let Some((t, id)) = tag {
                    let rp = doc.styles.resolve_para(&p.props, &doc.numbering);
                    let align = match rp.align {
                        Some(Align::Center) => " style=\"text-align:center\"",
                        Some(Align::Right) => " style=\"text-align:right\"",
                        Some(a) if a == Align::Distribute || a.fill().is_some() => " style=\"text-align:justify\"",
                        _ => "",
                    };
                    if let Some(id) = id {
                        write!(xhtml_body, "<{t} id=\"{id}\"{align}>").ok();
                    } else {
                        write!(xhtml_body, "<{t}{align}>").ok();
                    }
                    emit_runs(p, &mut xhtml_body, &mut used_media);
                    writeln!(xhtml_body, "</{t}>").ok();
                }
            }
            Block::Table(t) => {
                xhtml_body.push_str("<table><tbody>\n");
                for row in &t.rows {
                    xhtml_body.push_str("<tr>");
                    for c in &row.cells {
                        xhtml_body.push_str("<td>");
                        for cb in &c.blocks {
                            if let Block::Para(p) = cb {
                                xhtml_body.push_str("<p>");
                                emit_runs(p, &mut xhtml_body, &mut used_media);
                                xhtml_body.push_str("</p>");
                            }
                        }
                        xhtml_body.push_str("</td>");
                    }
                    xhtml_body.push_str("</tr>\n");
                }
                xhtml_body.push_str("</tbody></table>\n");
            }
        }
    }

    if !doc.footnotes.is_empty() || !doc.endnotes.is_empty() {
        xhtml_body.push_str("<section class=\"notes\"><hr/>\n");
        for n in doc.footnotes.iter() {
            write!(xhtml_body, "<p id=\"fn-{}\"><strong>{}.</strong> ", n.id, n.id).ok();
            for cb in &n.blocks {
                if let Block::Para(p) = cb {
                    emit_runs(p, &mut xhtml_body, &mut used_media);
                }
            }
            xhtml_body.push_str("</p>\n");
        }
        for n in doc.endnotes.iter() {
            write!(xhtml_body, "<p id=\"en-{}\"><strong>{}.</strong> ", n.id, n.id).ok();
            for cb in &n.blocks {
                if let Block::Para(p) = cb {
                    emit_runs(p, &mut xhtml_body, &mut used_media);
                }
            }
            xhtml_body.push_str("</p>\n");
        }
        xhtml_body.push_str("</section>\n");
    }

    let content_xhtml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <!DOCTYPE html>\n\
        <html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"en\">\n\
        <head><meta charset=\"utf-8\"/><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/></head>\n\
        <body>\n{xhtml_body}</body>\n</html>\n",
        esc(title)
    );

    let mut nav_items = String::new();
    if headings.is_empty() {
        write!(nav_items, "<li><a href=\"content.xhtml\">{}</a></li>", esc(title)).ok();
    } else {
        for (id, label) in &headings {
            writeln!(nav_items, "<li><a href=\"content.xhtml#{id}\">{}</a></li>", esc(label)).ok();
        }
    }
    let nav_xhtml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <!DOCTYPE html>\n\
        <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n\
        <head><meta charset=\"utf-8\"/><title>Table of Contents</title></head>\n\
        <body><nav epub:type=\"toc\"><h1>Table of Contents</h1><ol>\n{nav_items}</ol></nav></body>\n</html>\n"
    );

    let mut manifest_media = String::new();
    for (idx, name) in used_media.iter().enumerate() {
        if let Some(m) = doc.media(name) {
            writeln!(
                manifest_media,
                "    <item id=\"img{idx}\" href=\"images/{}\" media-type=\"{}\"/>",
                esc(name),
                esc(&m.mime)
            )
            .ok();
        }
    }
    let content_opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"pub-id\">\n\
        <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
            <dc:identifier id=\"pub-id\">urn:quire:doc</dc:identifier>\n\
            <dc:title>{}</dc:title>\n\
            <dc:language>en</dc:language>\n\
            <meta property=\"dcterms:modified\">2026-01-01T00:00:00Z</meta>\n\
        </metadata>\n\
        <manifest>\n\
            <item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n\
            <item id=\"content\" href=\"content.xhtml\" media-type=\"application/xhtml+xml\"/>\n\
            <item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>\n\
        {manifest_media}</manifest>\n\
        <spine><itemref idref=\"content\"/></spine>\n\
        </package>\n",
        esc(title)
    );

    let container_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n\
        <rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles>\n\
        </container>\n";

    let css = "body { font-family: serif; line-height: 1.5; margin: 1.5em; }\n\
        table { border-collapse: collapse; width: 100%; margin: 1em 0; }\n\
        td, th { border: 1px solid #ccc; padding: 0.4em 0.6em; }\n\
        img { max-width: 100%; height: auto; }\n\
        .notes { font-size: 0.9em; margin-top: 2em; }\n";

    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = ZipWriter::new(&mut buf);
        // EPUB spec requires `mimetype` as the first entry, stored uncompressed.
        zw.start_file("mimetype", SimpleFileOptions::default().compression_method(CompressionMethod::Stored))
            .map_err(|e| Error::Format(e.to_string()))?;
        zw.write_all(b"application/epub+zip")?;

        let def = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (path, data) in [
            ("META-INF/container.xml", container_xml.as_bytes()),
            ("OEBPS/content.opf", content_opf.as_bytes()),
            ("OEBPS/nav.xhtml", nav_xhtml.as_bytes()),
            ("OEBPS/style.css", css.as_bytes()),
            ("OEBPS/content.xhtml", content_xhtml.as_bytes()),
        ] {
            zw.start_file(path, def).map_err(|e| Error::Format(e.to_string()))?;
            zw.write_all(data)?;
        }
        for name in &used_media {
            if let Some(m) = doc.media(name) {
                zw.start_file(format!("OEBPS/images/{name}"), def).map_err(|e| Error::Format(e.to_string()))?;
                zw.write_all(&m.data)?;
            }
        }
        zw.finish().map_err(|e| Error::Format(e.to_string()))?;
    }
    Ok(buf.into_inner())
}
