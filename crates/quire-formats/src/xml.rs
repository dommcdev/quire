//! A small XML tree with namespace prefixes normalized to the canonical ones (`w:`, `r:`, `a:`,
//! …), so readers match names regardless of how a producer chose its prefixes, and unknown
//! subtrees can be written back verbatim.

use std::fmt::Write as _;
use std::sync::Arc;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

/// Canonical prefix for each namespace we care about (transitional and strict OOXML, ODF).
pub const NAMESPACES: &[(&str, &str)] = &[
    (
        "w",
        "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    ),
    ("w", "http://purl.oclc.org/ooxml/wordprocessingml/main"),
    (
        "r",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    ),
    (
        "r",
        "http://purl.oclc.org/ooxml/officeDocument/relationships",
    ),
    (
        "wp",
        "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
    ),
    (
        "wp",
        "http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing",
    ),
    ("a", "http://schemas.openxmlformats.org/drawingml/2006/main"),
    ("a", "http://purl.oclc.org/ooxml/drawingml/main"),
    (
        "pic",
        "http://schemas.openxmlformats.org/drawingml/2006/picture",
    ),
    ("pic", "http://purl.oclc.org/ooxml/drawingml/picture"),
    (
        "mc",
        "http://schemas.openxmlformats.org/markup-compatibility/2006",
    ),
    (
        "m",
        "http://schemas.openxmlformats.org/officeDocument/2006/math",
    ),
    ("v", "urn:schemas-microsoft-com:vml"),
    ("o", "urn:schemas-microsoft-com:office:office"),
    ("w10", "urn:schemas-microsoft-com:office:word"),
    (
        "w14",
        "http://schemas.microsoft.com/office/word/2010/wordml",
    ),
    (
        "w15",
        "http://schemas.microsoft.com/office/word/2012/wordml",
    ),
    (
        "w16se",
        "http://schemas.microsoft.com/office/word/2015/wordml/symex",
    ),
    (
        "w16",
        "http://schemas.microsoft.com/office/word/2018/wordml",
    ),
    (
        "w16cid",
        "http://schemas.microsoft.com/office/word/2016/wordml/cid",
    ),
    (
        "w16cex",
        "http://schemas.microsoft.com/office/word/2018/wordml/cex",
    ),
    (
        "w16sdtdh",
        "http://schemas.microsoft.com/office/word/2020/wordml/sdtdatahash",
    ),
    (
        "w16du",
        "http://schemas.microsoft.com/office/word/2023/wordml/word16du",
    ),
    (
        "wp14",
        "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing",
    ),
    (
        "wps",
        "http://schemas.microsoft.com/office/word/2010/wordprocessingShape",
    ),
    (
        "wpg",
        "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup",
    ),
    (
        "wpc",
        "http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas",
    ),
    (
        "a14",
        "http://schemas.microsoft.com/office/drawing/2010/main",
    ),
    (
        "rel",
        "http://schemas.openxmlformats.org/package/2006/relationships",
    ),
    (
        "ct",
        "http://schemas.openxmlformats.org/package/2006/content-types",
    ),
    ("office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0"),
    ("style", "urn:oasis:names:tc:opendocument:xmlns:style:1.0"),
    ("text", "urn:oasis:names:tc:opendocument:xmlns:text:1.0"),
    ("table", "urn:oasis:names:tc:opendocument:xmlns:table:1.0"),
    ("draw", "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"),
    (
        "fo",
        "urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0",
    ),
    ("xlink", "http://www.w3.org/1999/xlink"),
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("meta", "urn:oasis:names:tc:opendocument:xmlns:meta:1.0"),
    (
        "number",
        "urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0",
    ),
    (
        "svg",
        "urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0",
    ),
    (
        "manifest",
        "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0",
    ),
    (
        "loext",
        "urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0",
    ),
    ("quire", "https://quire.app/ns/odf"),
];

/// The first (transitional) URI for a canonical prefix.
pub fn ns_uri(prefix: &str) -> Option<&'static str> {
    NAMESPACES
        .iter()
        .find(|(p, _)| *p == prefix)
        .map(|(_, u)| *u)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    El(El),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct El {
    /// Qualified name with the canonical prefix ("w:p").
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Drop for El {
    fn drop(&mut self) {
        if self.children.is_empty() {
            return;
        }
        let mut stack = std::mem::take(&mut self.children);
        while let Some(node) = stack.pop() {
            if let Node::El(mut el) = node {
                stack.append(&mut el.children);
            }
        }
    }
}

/// A length in twips from a plain number of twips or a measure with a unit (`"81.85pt"`,
/// `"1in"`, `"2.5cm"`, `"10mm"`, `"1pc"`, `"1pi"`), as strict OOXML may write.
pub fn measure_twips(v: &str) -> Option<i32> {
    let v = v.trim();
    let units = [("pt", 20.0), ("in", 1440.0), ("cm", 1440.0 / 2.54), ("mm", 144.0 / 2.54), ("pc", 240.0), ("pi", 240.0)];
    for (u, k) in units {
        if let Some(n) = v.strip_suffix(u) {
            return n.trim().parse::<f32>().ok().map(|n| (n * k).round() as i32);
        }
    }
    v.parse::<f32>().ok().map(|n| n as i32)
}

/// A measure with a unit in EMUs, not rounded to twips first: Word cuts 5cm, 2834.6 twips, to 2834
/// (`tdf166201_simplePosCM`).
pub fn measure_emu(v: &str) -> Option<i64> {
    let (v, k) = [("pt", 12_700.0), ("in", 914_400.0), ("cm", 360_000.0), ("mm", 36_000.0), ("pc", 152_400.0), ("pi", 152_400.0)].into_iter().find_map(|(u, k)| Some((v.trim().strip_suffix(u)?, k)))?;
    v.trim().parse::<f64>().ok().map(|n| (n * k).round() as i64)
}

impl El {
    pub fn new(name: &str) -> El {
        El {
            name: name.to_owned(),
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// `w:val` (or another attribute) parsed as an integer. A measure with a unit (`"11pt"`) comes
    /// in what the plain number would count: half-points for font sizes, else twips.
    pub fn int(&self, name: &str) -> Option<i64> {
        let v = self.attr(name)?;
        v.trim()
            .parse::<i64>()
            .ok()
            .or_else(|| v.trim().parse::<f64>().ok().map(|f| f.round() as i64))
            .or_else(|| {
                let twips = measure_twips(v).filter(|_| name.starts_with("w:"))? as i64;
                let half_points = matches!(self.name.as_str(), "w:sz" | "w:szCs" | "w:kern" | "w:position");
                Some(if half_points { twips / 10 } else { twips })
            })
    }

    pub fn val(&self) -> Option<&str> {
        self.attr("w:val")
    }

    /// An OOXML on/off element: present without `w:val`, or `w:val` true/1/on.
    pub fn on(&self) -> bool {
        !matches!(self.val(), Some("0" | "false" | "off" | "none"))
    }

    pub fn child(&self, name: &str) -> Option<&El> {
        self.children.iter().find_map(|n| match n {
            Node::El(e) if e.name == name => Some(e),
            _ => None,
        })
    }

    pub fn elements(&self) -> impl Iterator<Item = &El> {
        self.children.iter().filter_map(|n| match n {
            Node::El(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.elements().filter(move |e| e.name == name)
    }

    /// Depth-first search for a descendant.
    pub fn find(&self, name: &str) -> Option<&El> {
        for e in self.elements() {
            if e.name == name {
                return Some(e);
            }
            if let Some(f) = e.find(name) {
                return Some(f);
            }
        }
        None
    }

    /// [`find`](Self::find) that doesn't look inside `skip` elements.
    pub fn find_outside(&self, name: &str, skip: &str) -> Option<&El> {
        for e in self.elements() {
            if e.name == name {
                return Some(e);
            }
            if e.name != skip
                && let Some(f) = e.find_outside(name, skip)
            {
                return Some(f);
            }
        }
        None
    }

    pub fn find_all<'a>(&'a self, name: &str, out: &mut Vec<&'a El>) {
        for e in self.elements() {
            if e.name == name {
                out.push(e);
            }
            e.find_all(name, out);
        }
    }

    /// Concatenated text content.
    pub fn text(&self) -> String {
        let mut s = String::new();
        self.collect_text(&mut s);
        s
    }

    fn collect_text(&self, s: &mut String) {
        for n in &self.children {
            match n {
                Node::Text(t) => s.push_str(t),
                Node::El(e) => e.collect_text(s),
            }
        }
    }

    pub fn local(&self) -> &str {
        self.name.split_once(':').map_or(&self.name, |(_, l)| l)
    }

    /// Serializes this element (and children) to XML.
    pub fn to_xml(&self) -> String {
        let mut s = String::new();
        self.write_to(&mut s);
        s
    }

    pub fn write_to(&self, s: &mut String) {
        s.push('<');
        s.push_str(&self.name);
        for (k, v) in &self.attrs {
            write!(s, " {k}=\"").ok();
            escape_into(s, v, true);
            s.push('"');
        }
        if self.children.is_empty() {
            s.push_str("/>");
            return;
        }
        s.push('>');
        for n in &self.children {
            match n {
                Node::Text(t) => escape_into(s, t, false),
                Node::El(e) => e.write_to(s),
            }
        }
        write!(s, "</{}>", self.name).ok();
    }

    /// Serializes the children not in `known` (round-trip "extra" content).
    pub fn extra_children(&self, known: &[&str]) -> Option<Arc<str>> {
        let mut s = String::new();
        for e in self.elements() {
            if !known.contains(&e.name.as_str()) {
                e.write_to(&mut s);
            }
        }
        (!s.is_empty()).then(|| s.into())
    }
}

pub fn escape_into(s: &mut String, t: &str, attr: bool) {
    for c in t.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' if attr => s.push_str("&quot;"),
            '\n' if attr => s.push_str("&#10;"),
            '\t' if attr => s.push_str("&#9;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' && c != '\r' => {}
            c => s.push(c),
        }
    }
}

pub fn escape(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    escape_into(&mut s, t, true);
    s
}

#[derive(Debug)]
pub struct XmlError(pub String);

impl std::fmt::Display for XmlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Inherited XML settings, pushed where a namespace or xml:space is declared.
struct Scope {
    depth: usize,
    preserve_space: bool,
    /// `(declared_prefix_or_empty, resolved_canonical_prefix_if_known)`
    decls: Vec<(String, Option<&'static str>)>,
}

fn canonical(prefix: Option<&str>, local: &str, scopes: &[Scope], default_ns: bool) -> String {
    let known = match prefix {
        Some("xml") => return format!("xml:{local}"),
        Some(p) => scopes
            .iter()
            .rev()
            .find_map(|s| s.decls.iter().find(|(k, _)| k == p).map(|(_, cp)| *cp))
            .flatten(),
        None if default_ns => scopes
            .iter()
            .rev()
            .find_map(|s| s.decls.iter().find(|(k, _)| k.is_empty()).map(|(_, cp)| *cp))
            .flatten(),
        None => None,
    };
    match known {
        Some(cp) => {
            let mut out = String::with_capacity(cp.len() + 1 + local.len());
            out.push_str(cp);
            out.push(':');
            out.push_str(local);
            out
        }
        None => match prefix {
            Some(p) => {
                let mut out = String::with_capacity(p.len() + 1 + local.len());
                out.push_str(p);
                out.push(':');
                out.push_str(local);
                out
            }
            None => local.to_owned(),
        },
    }
}

fn start_el(e: &BytesStart, scopes: &mut Vec<Scope>, depth: usize) -> Result<El, XmlError> {
    let mut decls = Vec::new();
    let mut raw_attrs = Vec::new();
    let mut space = None;
    for a in e.attributes().with_checks(false) {
        let a = a.map_err(|e| XmlError(e.to_string()))?;
        let key_cow = String::from_utf8_lossy(a.key.as_ref());
        let raw = String::from_utf8_lossy(&a.value);
        let val = if raw.as_bytes().contains(&b'&') {
            quick_xml::escape::unescape(&raw)
                .map(|v| v.into_owned())
                .unwrap_or_else(|_| raw.into_owned())
        } else {
            raw.into_owned()
        };
        if key_cow == "xmlns" {
            let cp = NAMESPACES.iter().find(|(_, u)| *u == val).map(|(p, _)| *p);
            decls.push((String::new(), cp));
        } else if let Some(p) = key_cow.strip_prefix("xmlns:") {
            let cp = NAMESPACES.iter().find(|(_, u)| *u == val).map(|(p, _)| *p);
            let p_owned = p.to_owned();
            // Declarations of namespaces we don't normalize stay on the element, so verbatim
            // subtrees (charts, ink, extensions) remain self-contained.
            if cp.is_none() {
                raw_attrs.push((key_cow.into_owned(), val));
            }
            decls.push((p_owned, cp));
        } else {
            if key_cow == "xml:space" {
                space = Some(val == "preserve");
            }
            raw_attrs.push((key_cow.into_owned(), val));
        }
    }
    let inherited = scopes.last().is_some_and(|s| s.preserve_space);
    if !decls.is_empty() || space.is_some() {
        scopes.push(Scope { depth, decls, preserve_space: space.unwrap_or(inherited) });
    }
    let e_name = e.name();
    let qname = String::from_utf8_lossy(e_name.as_ref());
    let (p, l) = match qname.split_once(':') {
        Some((p, l)) => (Some(p), l),
        None => (None, qname.as_ref()),
    };
    let name = canonical(p, l, scopes, true);
    // Word text runs are read separately from their ancestors, including streamed body blocks.
    if inherited && space.is_none() && matches!(name.as_str(), "w:t" | "w:delText") {
        raw_attrs.push(("xml:space".into(), "preserve".into()));
    }
    let attrs = raw_attrs
        .into_iter()
        .map(|(k, v)| {
            let k = match k.split_once(':') {
                Some(("xmlns", _)) => k,
                Some((p, l)) => canonical(Some(p), l, scopes, false),
                None => k,
            };
            (k, v)
        })
        .collect();
    Ok(El {
        name,
        attrs,
        children: Vec::new(),
    })
}

/// Maximum XML element nesting depth accepted by `parse` / `stream_document_body`
/// (guards against stack overflow on pathological/fuzzed deeply nested XML).
pub const MAX_XML_DEPTH: usize = 512;

/// Parses an XML document into its root element.
pub fn parse(bytes: &[u8]) -> Result<El, XmlError> {
    let mut r = Reader::from_reader(bytes);
    r.config_mut().trim_text(false);
    let mut stack: Vec<El> = Vec::new();
    let mut scopes: Vec<Scope> = Vec::new();
    let mut root: Option<El> = None;
    let mut buf = Vec::new();
    let mut depth: usize = 0;
    loop {
        let ev = r
            .read_event_into(&mut buf)
            .map_err(|e| XmlError(format!("xml: {e}")))?;
        match ev {
            Event::Start(e) => {
                depth += 1;
                if depth > MAX_XML_DEPTH {
                    return Err(XmlError("XML nesting depth limit exceeded".into()));
                }
                let el = start_el(&e, &mut scopes, depth)?;
                stack.push(el);
            }
            Event::Empty(e) => {
                let d = depth + 1;
                let el = start_el(&e, &mut scopes, d)?;
                if scopes.last().is_some_and(|s| s.depth == d) {
                    scopes.pop();
                }
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Node::El(el)),
                    None => root = Some(el),
                }
            }
            Event::End(_) => {
                if scopes.last().is_some_and(|s| s.depth == depth) {
                    scopes.pop();
                }
                depth = depth.saturating_sub(1);
                let el = stack.pop().ok_or_else(|| XmlError("unbalanced".into()))?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Node::El(el)),
                    None => {
                        root = Some(el);
                    }
                }
            }
            Event::Text(t) => {
                if let Some(parent) = stack.last_mut() {
                    let s = t.decode().map(|c| c.into_owned()).unwrap_or_default();
                    let s = if s.as_bytes().contains(&b'&') {
                        quick_xml::escape::unescape(&s)
                            .map(|c| c.into_owned())
                            .unwrap_or(s)
                    } else {
                        s
                    };
                    if !s.is_empty() {
                        push_text(parent, s);
                    }
                }
            }
            Event::GeneralRef(e) => {
                if let Some(parent) = stack.last_mut() {
                    let name = String::from_utf8_lossy(&e).into_owned();
                    let s = resolve_entity(&name);
                    push_text(parent, s);
                }
            }
            Event::CData(t) => {
                if let Some(parent) = stack.last_mut() {
                    push_text(parent, String::from_utf8_lossy(&t).into_owned());
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    root.ok_or_else(|| XmlError("empty document".into()))
}

/// Streams direct children of `w:body` (and any `w:background` under the root)
/// without building a full DOM for the entire `word/document.xml`.
/// Returns `Ok(true)` if a `w:body` element was encountered.
pub fn stream_document_body(
    bytes: &[u8],
    mut on_bg: impl FnMut(&El),
    mut on_body_child: impl FnMut(El),
) -> Result<bool, XmlError> {
    let mut r = Reader::from_reader(bytes);
    r.config_mut().trim_text(false);
    let mut scopes: Vec<Scope> = Vec::new();
    let mut depth: usize = 0;
    let mut in_body = false;
    let mut saw_body = false;
    let mut stack: Vec<El> = Vec::new();
    let mut capturing_bg = false;
    let mut buf = Vec::new();
    loop {
        let ev = r
            .read_event_into(&mut buf)
            .map_err(|e| XmlError(format!("xml: {e}")))?;
        match ev {
            Event::Start(e) => {
                depth += 1;
                if depth > MAX_XML_DEPTH {
                    return Err(XmlError("XML nesting depth limit exceeded".into()));
                }
                let el = start_el(&e, &mut scopes, depth)?;
                if !stack.is_empty() {
                    stack.push(el);
                } else if depth == 2 && el.name == "w:body" {
                    in_body = true;
                    saw_body = true;
                } else if depth == 2 && el.name == "w:background" {
                    capturing_bg = true;
                    stack.push(el);
                } else if in_body && depth == 3 {
                    stack.push(el);
                }
            }
            Event::Empty(e) => {
                let d = depth + 1;
                let el = start_el(&e, &mut scopes, d)?;
                if scopes.last().is_some_and(|s| s.depth == d) {
                    scopes.pop();
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(Node::El(el));
                } else if depth == 1 && el.name == "w:body" {
                    saw_body = true;
                } else if depth == 1 && el.name == "w:background" {
                    on_bg(&el);
                } else if in_body && depth == 2 {
                    on_body_child(el);
                }
            }
            Event::End(_) => {
                if scopes.last().is_some_and(|s| s.depth == depth) {
                    scopes.pop();
                }
                if depth == 0 {
                    return Err(XmlError("unbalanced".into()));
                }
                if !stack.is_empty() {
                    let el = stack.pop().ok_or_else(|| XmlError("unbalanced".into()))?;
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(Node::El(el));
                    } else if capturing_bg {
                        capturing_bg = false;
                        on_bg(&el);
                    } else {
                        on_body_child(el);
                    }
                } else if in_body && depth == 2 {
                    in_body = false;
                }
                depth -= 1;
            }
            Event::Text(t) => {
                if let Some(parent) = stack.last_mut() {
                    let s = t.decode().map(|c| c.into_owned()).unwrap_or_default();
                    let s = if s.as_bytes().contains(&b'&') {
                        quick_xml::escape::unescape(&s)
                            .map(|c| c.into_owned())
                            .unwrap_or(s)
                    } else {
                        s
                    };
                    if !s.is_empty() {
                        push_text(parent, s);
                    }
                }
            }
            Event::GeneralRef(e) => {
                if let Some(parent) = stack.last_mut() {
                    let name = String::from_utf8_lossy(&e).into_owned();
                    let s = resolve_entity(&name);
                    push_text(parent, s);
                }
            }
            Event::CData(t) => {
                if let Some(parent) = stack.last_mut() {
                    push_text(parent, String::from_utf8_lossy(&t).into_owned());
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(saw_body)
}

fn push_text(parent: &mut El, s: String) {
    if let Some(Node::Text(prev)) = parent.children.last_mut() {
        prev.push_str(&s);
    } else {
        parent.children.push(Node::Text(s));
    }
}

fn resolve_entity(name: &str) -> String {
    match name {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        n if n.starts_with("#x") => u32::from_str_radix(&n[2..], 16)
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default(),
        n if n.starts_with('#') => n[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// `xmlns:p="uri"` declarations for every canonical prefix (used on roots we write so verbatim
/// subtrees with any known prefix stay valid).
pub fn all_ooxml_decls() -> String {
    let mut s = String::new();
    let mut seen: Vec<&str> = Vec::new();
    for (p, u) in NAMESPACES {
        if seen.contains(p)
            || matches!(*p, "rel" | "ct")
            || u.starts_with("urn:oasis")
            || u.starts_with("http://purl.oclc")
        {
            continue;
        }
        if [
            "office", "style", "text", "table", "draw", "fo", "xlink", "dc", "meta", "number",
            "svg", "manifest", "loext", "quire",
        ]
        .contains(p)
        {
            continue;
        }
        seen.push(p);
        write!(s, " xmlns:{p}=\"{u}\"").ok();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_prefixes() {
        let x = br#"<x:document xmlns:x="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><x:body><x:p><x:r><x:t xml:space="preserve"> a &amp; b </x:t></x:r></x:p></x:body></x:document>"#;
        let root = parse(x).unwrap();
        assert_eq!(root.name, "w:document");
        let t = root.find("w:t").unwrap();
        assert_eq!(t.text(), " a & b ");
        assert_eq!(t.attr("xml:space"), Some("preserve"));
        assert!(t.to_xml().contains("a &amp; b"));
    }
}
