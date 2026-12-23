//! Presentation MathML, as ODF formula objects hold it, as Office Math XML (`m:*`), which the math
//! layout draws. Word converts them the same way.

use crate::xml::{El, escape};

/// Operators that take limits and an operand.
fn is_nary(e: &El) -> Option<String> {
    let t = e.text();
    let t = t.trim();
    (e.local() == "mo" && t.chars().count() == 1 && "∑∏∐∫∬∭∮∯∰⋀⋁⋂⋃".contains(t)).then(|| t.to_owned())
}

/// `e`, or what it holds when it's only a wrapper around one element.
fn only(e: &El) -> &El {
    let mut inner = e.elements();
    match (e.local(), inner.next(), inner.next()) {
        ("mrow" | "mstyle", Some(one), None) => only(one),
        _ => e,
    }
}

pub(super) fn to_omml(e: &El, out: &mut String) {
    let children: Vec<&El> = e.elements().collect();
    let part = |tag: &str, i: usize, out: &mut String| {
        out.push_str(&format!("<m:{tag}>"));
        to_omml(children[i], out);
        out.push_str(&format!("</m:{tag}>"));
    };
    match (e.local(), children.len()) {
        ("semantics", 1..) => to_omml(children[0], out),
        ("annotation" | "annotation-xml", _) => {}
        ("mi" | "mn" | "mo" | "mtext" | "ms", _) => {
            let t = e.text();
            if t.is_empty() {
                return;
            }
            // Single letters are italic, names and numbers upright; quoted text is in the font of
            // the text around.
            let props = match e.local() {
                "mtext" | "ms" => "<m:nor/>",
                "mi" if e.attr("mathvariant").map_or(t.chars().count() == 1, |v| v == "italic") => "",
                _ => "<m:sty m:val=\"p\"/>",
            };
            let props = if props.is_empty() { String::new() } else { format!("<m:rPr>{props}</m:rPr>") };
            out.push_str(&format!("<m:r>{props}<m:t>{}</m:t></m:r>", escape(&t)));
        }
        ("mfrac", 2..) => {
            out.push_str("<m:f>");
            part("num", 0, out);
            part("den", 1, out);
            out.push_str("</m:f>");
        }
        ("msqrt", _) => {
            out.push_str("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>");
            row(&children, out);
            out.push_str("</m:e></m:rad>");
        }
        ("mroot", 2..) => {
            out.push_str("<m:rad>");
            part("deg", 1, out);
            part("e", 0, out);
            out.push_str("</m:rad>");
        }
        ("msup" | "msub" | "msubsup" | "munder" | "mover" | "munderover", 2..) if is_nary(only(children[0])).is_some() => nary(e, None, out),
        ("msup", 2..) => {
            out.push_str("<m:sSup>");
            part("e", 0, out);
            part("sup", 1, out);
            out.push_str("</m:sSup>");
        }
        ("msub", 2..) => {
            out.push_str("<m:sSub>");
            part("e", 0, out);
            part("sub", 1, out);
            out.push_str("</m:sSub>");
        }
        ("msubsup", 3..) => {
            out.push_str("<m:sSubSup>");
            part("e", 0, out);
            part("sub", 1, out);
            part("sup", 2, out);
            out.push_str("</m:sSubSup>");
        }
        ("munder", 2..) => {
            out.push_str("<m:limLow>");
            part("e", 0, out);
            part("lim", 1, out);
            out.push_str("</m:limLow>");
        }
        ("mover", 2..) => {
            let over = only(children[1]).text();
            let accent = match over.trim() {
                "^" | "ˆ" | "\u{302}" => Some('\u{302}'),
                "~" | "˜" | "\u{303}" => Some('\u{303}'),
                "¯" | "‾" | "\u{305}" => Some('\u{305}'),
                "→" | "⃗" => Some('\u{20D7}'),
                "˙" | "\u{307}" => Some('\u{307}'),
                "¨" | "\u{308}" => Some('\u{308}'),
                _ => None,
            };
            match accent {
                Some(c) => {
                    out.push_str(&format!("<m:acc><m:accPr><m:chr m:val=\"{c}\"/></m:accPr>"));
                    part("e", 0, out);
                    out.push_str("</m:acc>");
                }
                None => {
                    out.push_str("<m:limUpp>");
                    part("e", 0, out);
                    part("lim", 1, out);
                    out.push_str("</m:limUpp>");
                }
            }
        }
        ("munderover", 3..) => {
            out.push_str("<m:limUpp><m:e><m:limLow>");
            part("e", 0, out);
            part("lim", 1, out);
            out.push_str("</m:limLow></m:e>");
            part("lim", 2, out);
            out.push_str("</m:limUpp>");
        }
        ("mfenced", _) => {
            let beg = escape(e.attr("open").unwrap_or("("));
            let end = escape(e.attr("close").unwrap_or(")"));
            out.push_str(&format!("<m:d><m:dPr><m:begChr m:val=\"{beg}\"/><m:endChr m:val=\"{end}\"/></m:dPr><m:e>"));
            row(&children, out);
            out.push_str("</m:e></m:d>");
        }
        ("mtable", _) => {
            out.push_str("<m:m>");
            for r in children.into_iter().filter(|c| c.local() == "mtr") {
                out.push_str("<m:mr>");
                for d in r.elements().filter(|c| c.local() == "mtd") {
                    out.push_str("<m:e>");
                    row(&d.elements().collect::<Vec<_>>(), out);
                    out.push_str("</m:e>");
                }
                out.push_str("</m:mr>");
            }
            out.push_str("</m:m>");
        }
        _ => row(&children, out),
    }
}

/// Elements side by side: an operator with limits takes what's after it as its operand.
fn row(items: &[&El], out: &mut String) {
    let mut i = 0;
    while let Some(&e) = items.get(i) {
        i += 1;
        let limits = matches!(e.local(), "msup" | "msub" | "msubsup" | "munder" | "mover" | "munderover") && e.elements().next().is_some_and(|b| is_nary(only(b)).is_some());
        if limits || is_nary(e).is_some() {
            let operand = items.get(i);
            i += operand.is_some() as usize;
            nary(e, operand.copied(), out);
        } else {
            to_omml(e, out);
        }
    }
}

/// An operator, alone or with its limits, and its operand.
fn nary(e: &El, operand: Option<&El>, out: &mut String) {
    let parts: Vec<&El> = if e.local() == "mo" { vec![e] } else { e.elements().collect() };
    let Some(chr) = is_nary(only(parts[0])) else { return };
    let (sub, sup) = match e.local() {
        "msub" | "munder" => (parts.get(1), None),
        "msup" | "mover" => (None, parts.get(1)),
        _ => (parts.get(1), parts.get(2)),
    };
    let loc = if e.local().starts_with("mu") || e.local() == "mover" { "undOvr" } else { "subSup" };
    let hide = |tag: &str, part: Option<&&El>| if part.is_none() { format!("<m:{tag}Hide m:val=\"1\"/>") } else { String::new() };
    out.push_str(&format!("<m:nary><m:naryPr><m:chr m:val=\"{chr}\"/><m:limLoc m:val=\"{loc}\"/>{}{}</m:naryPr>", hide("sub", sub), hide("sup", sup)));
    for (tag, part) in [("sub", sub), ("sup", sup), ("e", operand.as_ref())] {
        out.push_str(&format!("<m:{tag}>"));
        if let Some(p) = part {
            to_omml(p, out);
        }
        out.push_str(&format!("</m:{tag}>"));
    }
    out.push_str("</m:nary>");
}
