//! Data-bound content controls. A `w:dataBinding` fills its control from a data store (a
//! `customXml` part, or the core/extended document properties) at the node its XPath selects.
//! Only the XPath subset Word writes for bindings is evaluated: child steps with a name test,
//! position and equality predicates, and a final `@attr` or `text()`.

use super::{Package, REL_APP, REL_CORE};
use crate::xml::{El, Node};

/// `w:storeItemID` of the core properties (`docProps/core.xml`).
const CORE_STORE: &str = "{6C3C8BC8-F283-45AE-878A-BAB7291924A1}";
/// `w:storeItemID` of the extended properties (`docProps/app.xml`).
const APP_STORE: &str = "{6668398D-A668-4E3E-A5EB-62B293D839F1}";

/// The content Word shows for a bound block-level control (`content` is its `w:sdtContent`), in
/// place of the stored content: a paragraph holding the bound value, or its placeholder's
/// paragraphs. `None` keeps the stored content (including content that isn't paragraphs).
pub(super) fn bound_content(pkg: &Package, sdt: &El, content: &El) -> Option<El> {
    content.child("w:p")?;
    Some(El {
        name: content.name.clone(),
        attrs: content.attrs.clone(),
        children: bound_paragraphs(pkg, sdt, content)?,
    })
}

/// The content Word shows for a bound inline control (`content` is its `w:sdtContent`): the runs
/// of the bound value or placeholder. `None` keeps the stored content.
pub(super) fn bound_inline(pkg: &Package, sdt: &El, content: &El) -> Option<El> {
    let mut paras = shown(pkg, sdt, content)?;
    Some(El {
        name: content.name.clone(),
        attrs: content.attrs.clone(),
        // A placeholder of several paragraphs doesn't fit in a line: Word shows nothing.
        children: if paras.len() == 1 {
            std::mem::take(&mut paras[0].children)
        } else {
            Vec::new()
        },
    })
}

/// The cell a bound cell-level control (`sdt`, whose content holds the cell `tc`) shows: its
/// properties with the bound value or placeholder. `None` keeps the stored cell.
pub(super) fn bound_cell(pkg: &Package, sdt: &El, tc: &El) -> Option<El> {
    tc.child("w:p")?;
    let mut children = Vec::new();
    if let Some(tcpr) = tc.child("w:tcPr") {
        children.push(Node::El(tcpr.clone()));
    }
    children.extend(bound_paragraphs(pkg, sdt, tc)?);
    Some(El {
        name: tc.name.clone(),
        attrs: tc.attrs.clone(),
        children,
    })
}

/// The paragraphs a bound control shows. The last keeps the stored paragraph's properties, as the
/// placeholder is inserted before that paragraph's mark. (Stored content that is itself a
/// placeholder of several paragraphs, as Quire saves it, ends with that paragraph.)
fn bound_paragraphs(pkg: &Package, sdt: &El, content: &El) -> Option<Vec<Node>> {
    let mut paras = shown(pkg, sdt, content)?;
    let mut stored = content.children_named("w:p");
    let stored = if paras.len() > 1 {
        stored.last()
    } else {
        stored.next()
    };
    if let (Some(p), Some(stored)) = (paras.last_mut(), stored) {
        p.attrs = stored.attrs.clone();
        p.children.retain(|n| !is_ppr(n));
        if let Some(ppr) = stored.child("w:pPr") {
            p.children.insert(0, Node::El(ppr.clone()));
        }
    }
    Some(paras.into_iter().map(Node::El).collect())
}

fn is_ppr(n: &Node) -> bool {
    matches!(n, Node::El(e) if e.name == "w:pPr")
}

/// What a bound control shows, as paragraphs: its value, or if that's empty its placeholder
/// (`w:placeholder`), or five spaces if it has none. `None` keeps the stored content (unbound, a
/// picture or checkbox, a binding this module can't evaluate, a missing data store or node, or a
/// stored placeholder). The value's formatting is the control's `w:sdtPr/w:rPr` overlaid by the
/// stored content's first run; the placeholder style goes.
fn shown(pkg: &Package, sdt: &El, content: &El) -> Option<Vec<El>> {
    let pr = sdt.child("w:sdtPr")?;
    if pr.child("w:picture").is_some() || pr.child("w14:checkbox").is_some() {
        return None;
    }
    // Tracked changes stay as they are stored (measured in Word).
    if ["w:ins", "w:del", "w:moveFrom", "w:moveTo"].iter().any(|n| content.find(n).is_some()) {
        return None;
    }
    let mut value = match bound_text(pkg, pr.child("w:dataBinding")?) {
        Selected::Unsupported => return None,
        // A date control with no data store shows nothing, not its stored date.
        Selected::NoStore if pr.child("w:date").is_some() => String::new(),
        Selected::NoStore | Selected::NoNode => return None,
        Selected::Value(v) => v,
    };
    let mut rpr = pr
        .child("w:rPr")
        .cloned()
        .unwrap_or_else(|| El::new("w:rPr"));
    if value.is_empty() {
        // `w:showingPlcHdr` is a boolean: a bare element, `1`, `true` and `on` show the stored
        // placeholder; `0`, `false`, `off` and no element show the empty value's placeholder
        // (measured in Word over all eight forms, for a present, an empty and an absent
        // property, and for a node that isn't a property at all).
        let showing = pr
            .child("w:showingPlcHdr")
            .is_some_and(|e| e.val().is_none_or(|v| matches!(v, "1" | "true" | "on")));
        if showing && content.find("w:r").is_some() {
            return None;
        }
        return Some(
            placeholder(pkg, pr).unwrap_or_else(|| vec![paragraph(bound_run(&rpr, "     "))]),
        );
    }
    if let Some(date) = pr.child("w:date") {
        let pic = date
            .child("w:dateFormat")
            .and_then(|f| f.val())
            .unwrap_or("M/d/yyyy");
        // The names of months and days are in the control's language, as the stored date has them.
        let lang = date.child("w:lid").and_then(|l| l.val()).unwrap_or("en");
        if !lang.starts_with("en") && (pic.contains("MMM") || pic.contains("ddd")) && content.find("w:t").is_some() {
            return None;
        }
        value = format_date(&value, pic)?;
    }
    // A list control shows the display text of the item whose value is bound.
    if let Some(list) = pr
        .child("w:dropDownList")
        .or_else(|| pr.child("w:comboBox"))
    {
        let item = list
            .children_named("w:listItem")
            .find(|i| i.attr("w:value") == Some(value.as_str()));
        if let Some(text) = item.and_then(|i| i.attr("w:displayText")) {
            value = text.to_owned();
        }
    }
    // Only a multi-line plain-text control keeps the value's line breaks; elsewhere Word drops them.
    let multi_line = pr
        .child("w:text")
        .and_then(|t| t.attr("w:multiLine"))
        .is_some_and(|v| matches!(v, "1" | "true" | "on"));
    if !multi_line {
        value = value.replace(['\r', '\n'], "");
    }

    if let Some(stored) = content.find("w:r").and_then(|r| r.child("w:rPr")) {
        // (Its direction is all the stored run's.)
        rpr.children.retain(|n| !matches!(n, Node::El(e) if e.name == "w:rtl"));
        for c in stored.elements() {
            rpr.children
                .retain(|n| !matches!(n, Node::El(e) if e.name == c.name));
            rpr.children.push(Node::El(c.clone()));
        }
    }
    rpr.children.retain(
        |n| !matches!(n, Node::El(e) if e.name == "w:rStyle" && e.val() == Some("PlaceholderText")),
    );
    Some(vec![paragraph(bound_run(&rpr, &value))])
}

/// The paragraphs (properties and runs) of the glossary entry a control's `w:placeholder` names.
fn placeholder(pkg: &Package, pr: &El) -> Option<Vec<El>> {
    let name = pr.child("w:placeholder")?.child("w:docPart")?.val()?;
    let main = pkg.main_document()?;
    let rel = pkg
        .rels_of(&main)
        .into_iter()
        .find(|r| r.ty.ends_with("/glossaryDocument"))?;
    let glossary = pkg.xml(&pkg.resolve(&main, &rel.target))?;
    let entry = glossary.child("w:docParts")?.elements().find(|e| {
        e.child("w:docPartPr")
            .and_then(|p| p.child("w:name"))
            .and_then(|n| n.val())
            == Some(name)
    })?;
    let mut paras: Vec<El> = entry
        .child("w:docPartBody")?
        .children_named("w:p")
        .cloned()
        .collect();
    for p in &mut paras {
        p.children
            .retain(|n| is_ppr(n) || matches!(n, Node::El(e) if e.name == "w:r"));
    }
    // One paragraph gives only its runs.
    if let [p] = &mut paras[..] {
        p.children.retain(|n| !is_ppr(n));
    }
    (!paras.is_empty()).then_some(paras)
}

fn paragraph(run: El) -> El {
    let mut p = El::new("w:p");
    p.children.push(Node::El(run));
    p
}

/// A run showing `text`; line breaks in the value become `w:br`.
fn bound_run(rpr: &El, text: &str) -> El {
    let mut r = El::new("w:r");
    if !rpr.children.is_empty() {
        r.children.push(Node::El(rpr.clone()));
    }
    for (i, line) in text
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .enumerate()
    {
        if i > 0 {
            r.children.push(Node::El(El::new("w:br")));
        }
        let mut t = El::new("w:t");
        t.attrs.push(("xml:space".into(), "preserve".into()));
        t.children.push(Node::Text(line.into()));
        r.children.push(Node::El(t));
    }
    r
}

/// What a binding selects.
enum Selected {
    /// The binding is one this module can't evaluate.
    Unsupported,
    /// The data store it names isn't in the package.
    NoStore,
    /// A `customXml` data store has no such node.
    NoNode,
    /// The first selected node's text: empty for a document property that isn't set.
    Value(String),
}

fn bound_text(pkg: &Package, binding: &El) -> Selected {
    let Some(steps) = binding.attr("w:xpath").and_then(parse_xpath) else {
        return Selected::Unsupported;
    };
    let Some(store) = binding
        .attr("w:storeItemID")
        .map(str::to_ascii_uppercase)
    else {
        // Without a store Word takes the first data store that selects a node.
        return customxml_items(pkg)
            .iter()
            .find_map(|path| select(&pkg.xml(path)?, &steps))
            .map_or(Selected::NoNode, Selected::Value);
    };
    let value = store_root(pkg, &store).map(|root| select(&root, &steps));
    match value {
        Some(Some(v)) => Selected::Value(v),
        // A document property that isn't set is an empty value, but a node that isn't a
        // property of that store at all selects nothing, so the stored content stands
        // (measured in Word: an absent `keywords` is empty, an absent `nodata` is not).
        _ if (store == CORE_STORE || store == APP_STORE) && is_property(&store, &steps) => {
            Selected::Value(String::new())
        }
        Some(None) => Selected::NoNode,
        None => Selected::NoStore,
    }
}

/// `value` (an ISO 8601 date-time) in the date picture `pic` (a `w:dateFormat`), or `None` for a
/// picture with anything but date fields and literal text.
fn format_date(value: &str, pic: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const DAYS: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    let mut parts = value
        .split('T')
        .next()?
        .split('-')
        .map(|p| p.parse::<u32>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Sakamoto's day of the week (0 = Sunday).
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let wy = if m < 3 { y - 1 } else { y };
    let wd = ((wy + wy / 4 - wy / 100 + wy / 400 + t[m as usize - 1] + d) % 7) as usize;
    let (month, day) = (MONTHS[m as usize - 1], DAYS[wd]);

    let chars: Vec<char> = pic.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            // A quoted literal.
            let end = chars[i + 1..].iter().position(|&x| x == '\'')? + i + 1;
            out.extend(&chars[i + 1..end]);
            i = end + 1;
            continue;
        }
        if !c.is_ascii_alphabetic() {
            out.push(c);
            i += 1;
            continue;
        }
        let n = chars[i..].iter().take_while(|&&x| x == c).count();
        i += n;
        match (c, n) {
            ('y', 4) => out.push_str(&format!("{y:04}")),
            ('y', 1 | 2) => out.push_str(&format!("{:02}", y % 100)),
            ('M', 1) => out.push_str(&m.to_string()),
            ('M', 2) => out.push_str(&format!("{m:02}")),
            ('M', 3) => out.push_str(&month[..3]),
            ('M', 4) => out.push_str(month),
            ('d', 1) => out.push_str(&d.to_string()),
            ('d', 2) => out.push_str(&format!("{d:02}")),
            ('d', 3) => out.push_str(&day[..3]),
            ('d', 4) => out.push_str(day),
            _ => return None,
        }
    }
    Some(out)
}

/// Whether `steps` selects a known property of the core or extended properties store: the
/// last element step names one of that store's properties.
fn is_property(store: &str, steps: &[Step]) -> bool {
    const CORE: &[&str] = &[
        "category",
        "contentStatus",
        "contentType",
        "created",
        "creator",
        "description",
        "identifier",
        "keywords",
        "language",
        "lastModifiedBy",
        "lastPrinted",
        "modified",
        "revision",
        "subject",
        "title",
        "version",
    ];
    const APP: &[&str] = &[
        "Application",
        "AppVersion",
        "Characters",
        "CharactersWithSpaces",
        "Company",
        "DigSig",
        "DocSecurity",
        "HeadingPairs",
        "HLinksChanged",
        "HyperlinkBase",
        "Lines",
        "LinksUpToDate",
        "Manager",
        "Pages",
        "Paragraphs",
        "ScaleCrop",
        "SharedDoc",
        "Template",
        "TitlesOfParts",
        "TotalTime",
        "Words",
    ];
    let known = if store == CORE_STORE { CORE } else { APP };
    steps.iter().rev().find_map(|s| match s {
        Step::Elem { test, .. } => Some(local(test)),
        _ => None,
    }).is_some_and(|name| known.contains(&name))
}

/// The root element of the data store with `store` as its `ds:itemID`.
fn store_root(pkg: &Package, store: &str) -> Option<El> {
    let path = match store {
        CORE_STORE => docprops_path(pkg, REL_CORE, "docProps/core.xml"),
        APP_STORE => docprops_path(pkg, REL_APP, "docProps/app.xml"),
        _ => customxml_items(pkg)
            .into_iter()
            .find(|item| item_id(pkg, item).as_deref() == Some(store))?,
    };
    pkg.xml(&path)
}

fn docprops_path(pkg: &Package, ty: &str, fallback: &str) -> String {
    pkg.rels_of("")
        .into_iter()
        .find(|r| r.ty == ty)
        .map_or_else(|| fallback.to_owned(), |r| pkg.resolve("", &r.target))
}

/// Paths of the `customXml/itemN.xml` data stores, in name order.
fn customxml_items(pkg: &Package) -> Vec<String> {
    let mut items: Vec<String> = pkg
        .parts
        .iter()
        .map(|(p, _)| p.trim_start_matches('/'))
        .filter(|p| {
            p.starts_with("customXml/item")
                && !p.starts_with("customXml/itemProps")
                && p.ends_with(".xml")
        })
        .map(str::to_owned)
        .collect();
    items.sort();
    items
}

/// The `ds:itemID` of a data store, from the `customXmlProps` part its item relates to.
fn item_id(pkg: &Package, item: &str) -> Option<String> {
    let props = pkg
        .rels_of(item)
        .into_iter()
        .find(|r| r.ty.ends_with("/customXmlProps"))?;
    let root = pkg.xml(&pkg.resolve(item, &props.target))?;
    root.attr("ds:itemID").map(str::to_ascii_uppercase)
}

/// One XPath step.
enum Step<'a> {
    /// A child element: name test (`*` or `prefix:local`) and predicates.
    Elem { test: &'a str, preds: Vec<Pred<'a>> },
    /// `@name`: an attribute of the current elements.
    Attr(&'a str),
    /// `text()`: the text of the current elements.
    Text,
}

enum Pred<'a> {
    /// `[n]`: the n-th (1-based) matching child.
    Pos(usize),
    /// `name()='x'` (`full`) or `local-name()='x'`.
    Name { value: &'a str, full: bool },
    /// `@name='x'`.
    Attr { name: &'a str, value: &'a str },
}

/// The local part of a qualified name (`ns0:title` → `title`).
fn local(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, l)| l)
}

fn unquote(s: &str) -> Option<&str> {
    let s = s.trim();
    let b = s.as_bytes();
    (b.len() >= 2 && (b[0] == b'\'' || b[0] == b'"') && b[b.len() - 1] == b[0])
        .then(|| &s[1..s.len() - 1])
}

/// Splits `s` on `sep` where it isn't inside brackets or quotes.
fn split_top(s: &str, sep: char) -> Vec<&str> {
    let (mut out, mut depth, mut quote, mut start) = (Vec::new(), 0usize, None, 0);
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '[') => depth += 1,
            (None, ']') => depth = depth.saturating_sub(1),
            (None, c) if c == sep && depth == 0 => {
                out.push(&s[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

/// Parses an absolute XPath in the forms Word writes for bindings; `None` for anything else.
fn parse_xpath(xpath: &str) -> Option<Vec<Step<'_>>> {
    let body = xpath.trim().strip_prefix('/')?;
    split_top(body, '/').into_iter().map(parse_step).collect()
}

fn parse_step(seg: &str) -> Option<Step<'_>> {
    if seg == "text()" {
        return Some(Step::Text);
    }
    if let Some(name) = seg.strip_prefix('@') {
        return Some(Step::Attr(local(name)));
    }
    let test_end = seg.find('[').unwrap_or(seg.len());
    let test = &seg[..test_end];
    if test.is_empty() {
        return None;
    }
    let mut preds = Vec::new();
    let mut s = &seg[test_end..];
    while !s.is_empty() {
        let inner = s.strip_prefix('[')?;
        let end = close_bracket(inner)?;
        preds.extend(parse_preds(&inner[..end])?);
        s = &inner[end + 1..];
    }
    Some(Step::Elem { test, preds })
}

/// The index of the `]` closing an already-opened bracket in `s`, skipping quoted text.
fn close_bracket(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, ']') => return Some(i),
            _ => {}
        }
    }
    None
}

/// Predicates joined with `and`: a position, or equality tests.
fn parse_preds(body: &str) -> Option<Vec<Pred<'_>>> {
    let body = body.trim();
    if let Ok(n) = body.parse::<usize>() {
        return Some(vec![Pred::Pos(n)]);
    }
    body.split(" and ")
        .map(|atom| parse_atom(atom.trim()))
        .collect()
}

fn parse_atom(atom: &str) -> Option<Pred<'_>> {
    let (lhs, rhs) = atom.split_once('=')?;
    let value = unquote(rhs)?;
    match lhs.trim() {
        "name()" => Some(Pred::Name { value, full: true }),
        "local-name()" => Some(Pred::Name {
            value: local(value),
            full: false,
        }),
        lhs => lhs.strip_prefix('@').map(|name| Pred::Attr {
            name: local(name),
            value,
        }),
    }
}

fn name_matches(e: &El, test: &str) -> bool {
    test == "*" || e.local() == local(test)
}

fn pred_matches(p: &Pred, e: &El, pos: usize) -> bool {
    match p {
        Pred::Pos(n) => pos == *n,
        Pred::Name { value, full: true } => e.name == *value,
        Pred::Name { value, full: false } => e.local() == *value,
        Pred::Attr { name, value } => e
            .attrs
            .iter()
            .any(|(k, v)| local(k) == *name && v.as_str() == *value),
    }
}

/// The string value Word reads for the first node `steps` selects from `root`.
fn select(root: &El, steps: &[Step]) -> Option<String> {
    // The first element step's parent is the document, whose only element child is `root`.
    let mut nodes: Vec<&El> = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        match step {
            Step::Elem { test, preds } => {
                let parents: Vec<Vec<&El>> = if i == 0 {
                    vec![vec![root]]
                } else {
                    nodes.iter().map(|p| p.elements().collect()).collect()
                };
                nodes = parents
                    .into_iter()
                    .flat_map(|kids| {
                        let matching: Vec<&El> =
                            kids.into_iter().filter(|e| name_matches(e, test)).collect();
                        let keep: Vec<&El> = matching
                            .iter()
                            .enumerate()
                            .filter(|(pos, e)| preds.iter().all(|p| pred_matches(p, e, pos + 1)))
                            .map(|(_, e)| *e)
                            .collect();
                        keep
                    })
                    .collect();
            }
            Step::Attr(name) => {
                return nodes.iter().find_map(|n| {
                    n.attrs
                        .iter()
                        .find(|(k, _)| local(k) == *name)
                        .map(|(_, v)| v.clone())
                });
            }
            Step::Text => break,
        }
    }
    nodes.first().map(|n| n.text())
}
