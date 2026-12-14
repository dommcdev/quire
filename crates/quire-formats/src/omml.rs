//! Equations typed in a LaTeX-like syntax, as Office Math (OMML), and back: `x^2`, `a_{ij}`,
//! `\frac{a}{b}`, `\sqrt[3]{x}`, `\sum_{i=1}^{n}`, `\int_0^1`, `\left( … \right)`, Greek letters
//! and common symbols, upright functions (`\sin`, `\log`…).

use crate::xml::{self, El, Node};

const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ε"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("rho", "ρ"),
    ("sigma", "σ"),
    ("tau", "τ"),
    ("upsilon", "υ"),
    ("phi", "φ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
    ("times", "×"),
    ("div", "÷"),
    ("pm", "±"),
    ("mp", "∓"),
    ("cdot", "·"),
    ("le", "≤"),
    ("leq", "≤"),
    ("ge", "≥"),
    ("geq", "≥"),
    ("ne", "≠"),
    ("neq", "≠"),
    ("approx", "≈"),
    ("equiv", "≡"),
    ("sim", "∼"),
    ("propto", "∝"),
    ("infty", "∞"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("leftarrow", "←"),
    ("Rightarrow", "⇒"),
    ("Leftrightarrow", "⇔"),
    ("in", "∈"),
    ("notin", "∉"),
    ("subset", "⊂"),
    ("subseteq", "⊆"),
    ("cup", "∪"),
    ("cap", "∩"),
    ("forall", "∀"),
    ("exists", "∃"),
    ("emptyset", "∅"),
    ("ldots", "…"),
    ("cdots", "⋯"),
    ("degree", "°"),
    ("prime", "′"),
    ("hbar", "ℏ"),
];

const FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "log", "ln", "exp", "lim", "max", "min", "det", "gcd",
];

const NARY: &[(&str, &str)] = &[
    ("sum", "∑"),
    ("prod", "∏"),
    ("int", "∫"),
    ("iint", "∬"),
    ("oint", "∮"),
    ("bigcup", "⋃"),
    ("bigcap", "⋂"),
];

fn esc(s: &str) -> String {
    xml::escape(s)
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
    /// Inside a matrix: cells end at `&`, rows at `\\`, the matrix at `\end`.
    in_cell: bool,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn command(&mut self) -> String {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        if self.i == start && self.peek().is_some() {
            self.i += 1;
        }
        self.s[start..self.i].iter().collect()
    }

    fn ahead(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(k, c)| self.s.get(self.i + k) == Some(&c))
    }

    /// `\begin{name} … \end{name}` after `\begin`: a matrix (bracketed for pmatrix, bmatrix,
    /// vmatrix) or cases (a brace and an equation array).
    fn environment(&mut self) -> String {
        self.skip_spaces();
        let mut name = String::new();
        if self.peek() == Some('{') {
            self.i += 1;
            while let Some(c) = self.peek() {
                self.i += 1;
                if c == '}' {
                    break;
                }
                name.push(c);
            }
        }
        let outer = self.in_cell;
        self.in_cell = true;
        let mut rows: Vec<Vec<String>> = vec![Vec::new()];
        loop {
            let cell = self.expr(None);
            rows.last_mut().unwrap().push(cell);
            if self.peek() == Some('&') {
                self.i += 1;
            } else if self.ahead("\\\\") {
                self.i += 2;
                rows.push(Vec::new());
            } else {
                if self.ahead("\\end") {
                    self.i += 4;
                    self.skip_spaces();
                    if self.peek() == Some('{') {
                        while let Some(c) = self.peek() {
                            self.i += 1;
                            if c == '}' {
                                break;
                            }
                        }
                    }
                }
                break;
            }
        }
        self.in_cell = outer;
        rows.retain(|r| r.iter().any(|c| !c.is_empty()));
        if name == "cases" {
            let lines: String = rows.iter().map(|r| format!("<m:e>{}</m:e>", r.join("<m:r><m:t>  </m:t></m:r>"))).collect();
            return format!("<m:d><m:dPr><m:begChr m:val=\"{{\"/><m:endChr m:val=\"\"/></m:dPr><m:e><m:eqArr>{lines}</m:eqArr></m:e></m:d>");
        }
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
        let body: String = rows.iter().map(|r| format!("<m:mr>{}</m:mr>", (0..cols).map(|k| format!("<m:e>{}</m:e>", r.get(k).map(String::as_str).unwrap_or(""))).collect::<String>())).collect();
        let m = format!("<m:m>{body}</m:m>");
        let (open, close) = match name.as_str() {
            "pmatrix" => ("(", ")"),
            "bmatrix" => ("[", "]"),
            "vmatrix" => ("|", "|"),
            "Vmatrix" => ("‖", "‖"),
            _ => return m,
        };
        format!("<m:d><m:dPr><m:begChr m:val=\"{open}\"/><m:endChr m:val=\"{close}\"/></m:dPr><m:e>{m}</m:e></m:d>")
    }

    fn skip_spaces(&mut self) {
        while self.peek() == Some(' ') {
            self.i += 1;
        }
    }

    /// A sequence up to `end` (or the end of input).
    fn expr(&mut self, end: Option<char>) -> String {
        let mut out = String::new();
        let mut text = String::new();
        let flush = |text: &mut String, out: &mut String| {
            if !text.is_empty() {
                out.push_str(&format!("<m:r><m:t>{}</m:t></m:r>", esc(text)));
                text.clear();
            }
        };
        while let Some(c) = self.peek() {
            if Some(c) == end {
                break;
            }
            if c == '\\'
                && self.s[self.i..]
                    .iter()
                    .collect::<String>()
                    .starts_with("\\right")
            {
                break;
            }
            if self.in_cell && (c == '&' || self.ahead("\\\\") || self.ahead("\\end")) {
                break;
            }
            match c {
                '^' | '_' => {
                    // A script on the last thing written (its text's last character).
                    let base = if !text.is_empty() {
                        let last = text.pop().map(|c| c.to_string()).unwrap_or_default();
                        flush(&mut text, &mut out);
                        format!("<m:r><m:t>{}</m:t></m:r>", esc(&last))
                    } else {
                        take_last_element(&mut out)
                    };
                    out.push_str(&self.scripts(base));
                }
                _ => {
                    let atom = self.atom();
                    match atom {
                        Atom::Text(t) => text.push_str(&t),
                        Atom::Xml(x) => {
                            flush(&mut text, &mut out);
                            out.push_str(&x);
                        }
                    }
                }
            }
        }
        flush(&mut text, &mut out);
        out
    }

    /// `^…` and/or `_…` on `base`.
    fn scripts(&mut self, base: String) -> String {
        let (mut sub, mut sup) = (None, None);
        while let Some(c @ ('^' | '_')) = self.peek() {
            self.i += 1;
            let arg = self.argument();
            if c == '^' {
                sup = Some(arg)
            } else {
                sub = Some(arg)
            }
        }
        match (sub, sup) {
            (Some(b), Some(p)) => format!(
                "<m:sSubSup><m:e>{base}</m:e><m:sub>{b}</m:sub><m:sup>{p}</m:sup></m:sSubSup>"
            ),
            (Some(b), None) => format!("<m:sSub><m:e>{base}</m:e><m:sub>{b}</m:sub></m:sSub>"),
            (None, Some(p)) => format!("<m:sSup><m:e>{base}</m:e><m:sup>{p}</m:sup></m:sSup>"),
            (None, None) => base,
        }
    }

    /// A braced group or a single atom, as OMML.
    fn argument(&mut self) -> String {
        self.skip_spaces();
        if self.peek() == Some('{') {
            self.i += 1;
            let e = self.expr(Some('}'));
            if self.peek() == Some('}') {
                self.i += 1;
            }
            return e;
        }
        match self.atom() {
            Atom::Text(t) => format!("<m:r><m:t>{}</m:t></m:r>", esc(&t)),
            Atom::Xml(x) => x,
        }
    }

    fn atom(&mut self) -> Atom {
        let Some(c) = self.peek() else {
            return Atom::Text(String::new());
        };
        self.i += 1;
        match c {
            '{' => {
                let e = self.expr(Some('}'));
                if self.peek() == Some('}') {
                    self.i += 1;
                }
                Atom::Xml(e)
            }
            '\\' => {
                let name = self.command();
                match name.as_str() {
                    "frac" => {
                        let (n, d) = (self.argument(), self.argument());
                        Atom::Xml(format!("<m:f><m:num>{n}</m:num><m:den>{d}</m:den></m:f>"))
                    }
                    "sqrt" => {
                        self.skip_spaces();
                        let deg = (self.peek() == Some('[')).then(|| {
                            self.i += 1;
                            let d = self.expr(Some(']'));
                            if self.peek() == Some(']') {
                                self.i += 1;
                            }
                            d
                        });
                        let e = self.argument();
                        Atom::Xml(match deg {
                            Some(d) => format!("<m:rad><m:deg>{d}</m:deg><m:e>{e}</m:e></m:rad>"),
                            None => format!("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{e}</m:e></m:rad>"),
                        })
                    }
                    "begin" => Atom::Xml(self.environment()),
                    "left" => {
                        let open = self.delimiter();
                        let e = self.expr(None);
                        let close = if self.s[self.i..]
                            .iter()
                            .collect::<String>()
                            .starts_with("\\right")
                        {
                            self.i += "\\right".len();
                            self.delimiter()
                        } else {
                            String::new()
                        };
                        Atom::Xml(format!("<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{e}</m:e></m:d>", esc(&open), esc(&close)))
                    }
                    n if NARY.iter().any(|(k, _)| *k == n) => {
                        let chr = NARY
                            .iter()
                            .find(|(k, _)| *k == n)
                            .map(|(_, v)| *v)
                            .unwrap_or("∫");
                        let (mut sub, mut sup) = (String::new(), String::new());
                        while let Some(c @ ('^' | '_')) = self.peek() {
                            self.i += 1;
                            let arg = self.argument();
                            if c == '^' {
                                sup = arg
                            } else {
                                sub = arg
                            }
                        }
                        self.skip_spaces();
                        // The body: the next term, with its own scripts.
                        let body = if self.peek().is_some_and(|c| c != '}' && c != ']') {
                            let b = self.argument();
                            if matches!(self.peek(), Some('^' | '_')) {
                                self.scripts(b)
                            } else {
                                b
                            }
                        } else {
                            String::new()
                        };
                        let loc = if chr.starts_with('∫') || chr == "∬" || chr == "∮" {
                            "subSup"
                        } else {
                            "undOvr"
                        };
                        Atom::Xml(format!("<m:nary><m:naryPr><m:chr m:val=\"{chr}\"/><m:limLoc m:val=\"{loc}\"/></m:naryPr><m:sub>{sub}</m:sub><m:sup>{sup}</m:sup><m:e>{body}</m:e></m:nary>"))
                    }
                    n if FUNCTIONS.contains(&n) => Atom::Xml(format!(
                        "<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>{n}</m:t></m:r>"
                    )),
                    n => match SYMBOLS.iter().find(|(k, _)| *k == n) {
                        Some((_, v)) => Atom::Text((*v).into()),
                        // `\,` `\ ` and unknown commands: a space, or the name as written.
                        None if n == "," || n == " " || n == ";" => Atom::Text(" ".into()),
                        None => Atom::Text(n.to_owned()),
                    },
                }
            }
            c => Atom::Text(c.to_string()),
        }
    }

    fn delimiter(&mut self) -> String {
        self.skip_spaces();
        match self.peek() {
            Some('.') => {
                self.i += 1;
                String::new()
            }
            Some('\\') => {
                self.i += 1;
                match self.command().as_str() {
                    "{" => "{".into(),
                    "}" => "}".into(),
                    "|" => "‖".into(),
                    "langle" => "⟨".into(),
                    "rangle" => "⟩".into(),
                    other => other.into(),
                }
            }
            Some(c) => {
                self.i += 1;
                c.to_string()
            }
            None => String::new(),
        }
    }
}

enum Atom {
    Text(String),
    Xml(String),
}

/// Removes and returns the last top-level element of an OMML fragment (a script's base).
fn take_last_element(out: &mut String) -> String {
    let Ok(root) = xml::parse(format!("<x>{out}</x>").as_bytes()) else {
        return String::new();
    };
    let mut kids: Vec<&El> = root.elements().collect();
    let Some(last) = kids.pop() else {
        return String::new();
    };
    let mut rest = String::new();
    for k in kids {
        k.write_to(&mut rest);
    }
    *out = rest;
    let mut s = String::new();
    last.write_to(&mut s);
    s
}

/// The equation typed as `src`, as an `m:oMath` element.
pub fn from_latex(src: &str) -> String {
    let chars: Vec<char> = src.trim().chars().collect();
    let mut p = Parser { s: &chars, i: 0, in_cell: false };
    let mut body = String::new();
    while p.i < chars.len() {
        body.push_str(&p.expr(None));
        if p.i < chars.len() {
            // A stray `}` or `\right`: skip it.
            p.i += 1;
        }
    }
    format!("<m:oMath>{body}</m:oMath>")
}

/// An `m:oMath` (or `m:oMathPara`) element written back in the LaTeX-like syntax, as far as it
/// goes (unknown structures give their text).
pub fn to_latex(omml: &str) -> Option<String> {
    let root = xml::parse(omml.as_bytes()).ok()?;
    let mut out = String::new();
    write_latex(&root, &mut out);
    Some(out.trim().to_owned())
}

/// A command's argument, always in braces.
fn braced(e: Option<&El>) -> String {
    let g = group(e);
    if g.starts_with('{') { g } else { format!("{{{g}}}") }
}

fn group(e: Option<&El>) -> String {
    let mut s = String::new();
    if let Some(e) = e {
        write_latex(e, &mut s);
    }
    let s = s.trim().to_owned();
    if s.chars().count() == 1 {
        s
    } else {
        format!("{{{s}}}")
    }
}

fn write_latex(e: &El, out: &mut String) {
    let attr = |e: &El, child: &str| {
        e.child(child)
            .and_then(|c| c.attr("m:val"))
            .map(str::to_owned)
    };
    match e.name.as_str() {
        "m:r" => {
            let t = e.child("m:t").map(|t| t.text()).unwrap_or_default();
            let upright = e.child("m:rPr").and_then(|p| attr(p, "m:sty")).as_deref() == Some("p");
            if upright && FUNCTIONS.contains(&t.as_str()) {
                out.push_str(&format!("\\{t} "));
                return;
            }
            for ch in t.chars() {
                match SYMBOLS
                    .iter()
                    .find(|(_, v)| v.chars().next() == Some(ch) && v.chars().count() == 1)
                {
                    Some((k, _)) if !ch.is_ascii() => out.push_str(&format!("\\{k} ")),
                    _ => out.push(ch),
                }
            }
        }
        "m:f" => out.push_str(&format!(
            "\\frac{}{}",
            braced(e.child("m:num")),
            braced(e.child("m:den"))
        )),
        "m:sSup" => out.push_str(&format!(
            "{}^{}",
            group(e.child("m:e")),
            group(e.child("m:sup"))
        )),
        "m:sSub" => out.push_str(&format!(
            "{}_{}",
            group(e.child("m:e")),
            group(e.child("m:sub"))
        )),
        "m:sSubSup" => out.push_str(&format!(
            "{}_{}^{}",
            group(e.child("m:e")),
            group(e.child("m:sub")),
            group(e.child("m:sup"))
        )),
        "m:rad" => {
            let deg = e.child("m:deg").filter(|d| d.elements().next().is_some());
            match deg {
                Some(d) => out.push_str(&format!(
                    "\\sqrt[{}]{}",
                    group(Some(d)).trim_matches(['{', '}']),
                    braced(e.child("m:e"))
                )),
                None => out.push_str(&format!("\\sqrt{}", braced(e.child("m:e")))),
            }
        }
        "m:nary" => {
            let chr = e
                .child("m:naryPr")
                .and_then(|p| attr(p, "m:chr"))
                .unwrap_or_else(|| "∫".into());
            let name = NARY
                .iter()
                .find(|(_, v)| *v == chr)
                .map(|(k, _)| *k)
                .unwrap_or("int");
            out.push_str(&format!("\\{name}"));
            let (sub, sup) = (
                e.child("m:sub").filter(|s| s.elements().next().is_some()),
                e.child("m:sup").filter(|s| s.elements().next().is_some()),
            );
            if sub.is_some() {
                out.push_str(&format!("_{}", group(sub)));
            }
            if sup.is_some() {
                out.push_str(&format!("^{}", group(sup)));
            }
            out.push_str(&format!(" {}", group(e.child("m:e"))));
        }
        "m:m" => {
            let rows: Vec<String> = e
                .children_named("m:mr")
                .map(|r| {
                    r.children_named("m:e")
                        .map(|c| {
                            let mut s = String::new();
                            write_latex(c, &mut s);
                            s.trim().to_owned()
                        })
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect();
            out.push_str(&format!("\\begin{{matrix}} {} \\end{{matrix}}", rows.join(" \\\\ ")));
        }
        "m:eqArr" => {
            let rows: Vec<String> = e
                .children_named("m:e")
                .map(|c| {
                    let mut s = String::new();
                    write_latex(c, &mut s);
                    s.trim().to_owned()
                })
                .collect();
            out.push_str(&format!("\\begin{{matrix}} {} \\end{{matrix}}", rows.join(" \\\\ ")));
        }
        "m:d" => {
            let pr = e.child("m:dPr");
            let open = pr
                .and_then(|p| attr(p, "m:begChr"))
                .unwrap_or_else(|| "(".into());
            let close = pr
                .and_then(|p| attr(p, "m:endChr"))
                .unwrap_or_else(|| ")".into());
            let side = |c: &str| match c {
                "" => ".".to_owned(),
                "{" => "\\{".into(),
                "}" => "\\}".into(),
                c => c.into(),
            };
            let mut inner = String::new();
            for x in e.children_named("m:e") {
                if !inner.is_empty() {
                    inner.push_str(", ");
                }
                write_latex(x, &mut inner);
            }
            out.push_str(&format!(
                "\\left{}{}\\right{}",
                side(&open),
                inner.trim(),
                side(&close)
            ));
        }
        "m:rPr" | "m:ctrlPr" | "m:fPr" | "m:radPr" | "m:naryPr" | "m:dPr" | "m:sSupPr"
        | "m:sSubPr" | "m:sSubSupPr" => {}
        _ => {
            for c in &e.children {
                if let Node::El(c) = c {
                    write_latex(c, out);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latex_to_omml_and_back() {
        let m = from_latex(r"x^2 + y_1 = \frac{a}{b}");
        assert!(m.contains("<m:sSup><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup>"), "{m}");
        assert!(m.contains("<m:f><m:num><m:r><m:t>a</m:t></m:r></m:num><m:den><m:r><m:t>b</m:t></m:r></m:den></m:f>"), "{m}");
        assert_eq!(
            to_latex(&m).unwrap(),
            r"x^2 + y_1 = \frac{a}{b}"
        );
        let m = from_latex(r"\sum_{i=1}^{n} i^2 = \frac{n(n+1)(2n+1)}{6}");
        assert!(
            m.contains("m:val=\"∑\"") && m.contains("<m:sub><m:r><m:t>i=1</m:t></m:r></m:sub>"),
            "{m}"
        );
        let back = to_latex(&m).unwrap();
        assert!(back.starts_with(r"\sum_{i=1}^n"), "{back}");
        let m = from_latex(r"\sqrt[3]{x} + \sqrt{\alpha} \le \left( \sin x \right)");
        assert!(
            m.contains("<m:deg><m:r><m:t>3</m:t></m:r></m:deg>")
                && m.contains("α")
                && m.contains("≤")
                && m.contains("<m:sty m:val=\"p\"/>"),
            "{m}"
        );
        assert!(m.contains("m:begChr m:val=\"(\""), "{m}");
        // Round trips through the syntax are stable.
        for src in [
            r"\frac{1}{2}",
            r"e^{i\pi} + 1 = 0",
            r"\int_0^1 x dx",
            r"a_{ij}^{2}",
        ] {
            let once = to_latex(&from_latex(src)).unwrap();
            assert_eq!(to_latex(&from_latex(&once)).unwrap(), once, "{src}");
        }
    }
}
