//! Word's `EQ` fields: characters set over each other, fractions, roots, boxes and the like,
//! written as switches with their elements in parentheses, `EQ \f(1,2)`.

use std::ops::Range;

use crate::Paragraph;

/// An `EQ` field.
#[derive(Clone, Debug, PartialEq)]
pub struct EqField {
    /// Its instruction, with its letters' formatting.
    pub code: Paragraph,
}

/// A piece of an `EQ` field.
#[derive(Clone, Debug, PartialEq)]
pub enum EqNode {
    /// Letters, as a range of the instruction's bytes.
    Text(Range<usize>),
    /// A switch, by its letter, at an offset in the instruction.
    Switch {
        kind: char,
        at: usize,
        options: Vec<EqOption>,
        args: Vec<Vec<EqNode>>,
    },
}

/// An option of a switch, like the `\up8` of `\s\up8(2)`.
#[derive(Clone, Debug, PartialEq)]
pub struct EqOption {
    pub name: String,
    pub value: Option<i32>,
    /// The character given to `\lc`, `\rc`, `\bc`, `\fc` and `\vc`.
    pub ch: Option<char>,
}

impl EqField {
    /// Whether a field's instruction is that of an `EQ` field.
    pub fn is_one(instr: &str) -> bool {
        instr.split_whitespace().next().is_some_and(|w| {
            w.split('\\')
                .next()
                .is_some_and(|w| w.eq_ignore_ascii_case("EQ"))
        })
    }

    /// What the field shows, unless it's malformed.
    pub fn nodes(&self) -> Option<Vec<EqNode>> {
        let text = &self.code.text;
        let start = text.len() - text.trim_start().len();
        let mut p = Parser {
            text,
            at: start + text.get(start..start + 2).map_or(0, str::len),
        };
        p.spaces();
        while p.general().is_some() {}
        let nodes = p.nodes(0)?;
        p.rest().is_empty().then_some(nodes)
    }

    /// The general switches before the others, `jc2` and the like, for the dialog that made it.
    pub fn switches(&self) -> impl Iterator<Item = &str> {
        let text = &self.code.text[..];
        let mut p = Parser {
            text,
            at: text.find("\\*").unwrap_or(text.len()),
        };
        std::iter::from_fn(move || p.general().map(|r| &text[r]))
    }

    /// Its letters, one element after the other.
    pub fn plain_text(&self) -> String {
        fn add(nodes: &[EqNode], text: &str, out: &mut String) {
            for n in nodes {
                match n {
                    EqNode::Text(r) => out.push_str(&text[r.clone()]),
                    EqNode::Switch { args, .. } => args.iter().for_each(|a| add(a, text, out)),
                }
            }
        }
        let mut out = String::new();
        add(&self.nodes().unwrap_or_default(), &self.code.text, &mut out);
        out
    }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn spaces(&mut self) {
        self.at = self.text.len() - self.rest().trim_start_matches(' ').len();
    }

    /// The name of the general switch that's next.
    fn general(&mut self) -> Option<Range<usize>> {
        self.rest().strip_prefix("\\*")?;
        self.at += 2;
        self.spaces();
        let from = self.at;
        let rest = self.rest();
        self.at += match rest.strip_prefix('"') {
            Some(quoted) => quoted.find('"').map_or(rest.len(), |i| i + 2),
            None => rest
                .find(|c: char| c.is_whitespace() || c == '\\')
                .unwrap_or(rest.len()),
        };
        let name = from..self.at;
        self.spaces();
        Some(name)
    }

    /// Letters and switches up to the end, or of an element up to its separator.
    fn nodes(&mut self, nesting: usize) -> Option<Vec<EqNode>> {
        // A single instruction text node can contain arbitrarily many nested switches.
        if nesting > 64 {
            return None;
        }
        let mut out = Vec::new();
        let mut from = self.at;
        let mut depth = 0;
        let end = |out: &mut Vec<EqNode>, from: usize, to: usize| {
            if to > from {
                out.push(EqNode::Text(from..to));
            }
        };
        while let Some(c) = self.rest().chars().next() {
            match c {
                '\\' => {
                    end(&mut out, from, self.at);
                    let kind = self.rest()[1..].chars().next()?;
                    if kind == '*' {
                        return None;
                    } else if kind.is_ascii_alphabetic() {
                        out.push(self.switch(nesting)?);
                        from = self.at;
                    } else {
                        // The character itself.
                        self.at += 1;
                        from = self.at;
                        self.at += kind.len_utf8();
                    }
                    continue;
                }
                '(' => depth += 1,
                ')' if depth > 0 => depth -= 1,
                ')' | ',' | ';' if nesting > 0 && depth == 0 => break,
                _ => {}
            }
            self.at += c.len_utf8();
        }
        end(&mut out, from, self.at);
        Some(out)
    }

    fn switch(&mut self, nesting: usize) -> Option<EqNode> {
        let at = self.at;
        let kind = self.rest()[1..].chars().next()?.to_ascii_lowercase();
        if !"abdfilorsx".contains(kind) {
            return None;
        }
        self.at += 2;
        let mut options = Vec::new();
        loop {
            self.spaces();
            let Some(after) = self.rest().strip_prefix('\\') else {
                break;
            };
            let name: String = after
                .chars()
                .take_while(char::is_ascii_alphabetic)
                .take(3)
                .collect::<String>()
                .to_ascii_lowercase();
            if name.is_empty() {
                return None;
            }
            // (`\lc\c` names its character, which another backslash may go before.)
            let (mut value, mut ch) = (None, None);
            if matches!(name.as_str(), "lc" | "rc" | "bc" | "fc" | "vc") {
                self.at += 1 + name.len();
                if self.rest().starts_with('\\') {
                    self.at += 1;
                }
                ch = self.rest().chars().next();
                self.at += ch?.len_utf8();
            } else {
                self.at += 1 + name.len();
                self.spaces();
                let digits = self.rest().chars().take_while(char::is_ascii_digit).count();
                value = self.rest()[..digits].parse().ok();
                self.at += digits;
            }
            options.push(EqOption { name, value, ch });
        }
        if !self.rest().starts_with('(') {
            return None;
        }
        self.at += 1;
        let mut args = Vec::new();
        loop {
            // The list keeps its separators.
            let from = self.at;
            let mut arg = self.nodes(nesting + 1)?;
            let end = self.rest().chars().next()?;
            self.at += 1;
            if kind == 'l' && end != ')' {
                if let Some(EqNode::Text(r)) = arg.last_mut().filter(|_| from < self.at) {
                    r.end = self.at;
                } else {
                    arg.push(EqNode::Text(self.at - 1..self.at));
                }
            }
            args.push(arg);
            if end == ')' {
                break;
            }
        }
        let fits = match kind {
            'f' => args.len() == 2,
            'b' | 'x' => args.len() == 1,
            'r' => args.len() <= 2,
            'i' => args.len() == 3,
            _ => true,
        };
        fits.then_some(EqNode::Switch {
            kind,
            at,
            options,
            args,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(code: &str) -> EqField {
        EqField {
            code: Paragraph::new(code, Default::default()),
        }
    }

    #[test]
    fn deeply_nested_switches_fail_without_exhausting_the_stack() {
        let code = format!("EQ {}x{}", r"\x(".repeat(10_000), ")".repeat(10_000));
        assert!(field(&code).nodes().is_none());
    }

    #[test]
    fn switches_elements_and_errors() {
        let f = field(r#" EQ \* jc2 \* "Font:MS Mincho" \o\ad(\s\up 10(ab),c) d"#);
        assert_eq!(f.plain_text(), "abc d");
        let nodes = f.nodes().unwrap();
        let EqNode::Switch {
            kind: 'o',
            options,
            args,
            ..
        } = &nodes[0]
        else {
            panic!("{nodes:?}")
        };
        assert_eq!((options[0].name.as_str(), args.len()), ("ad", 2));
        let EqNode::Switch {
            kind: 's', options, ..
        } = &args[0][0]
        else {
            panic!("{args:?}")
        };
        assert_eq!(
            (options[0].name.as_str(), options[0].value),
            ("up", Some(10))
        );
        for (code, text) in [
            (r"eq \f((a,c);b)", "(a,c)b"),
            (r"eq a\,b", "a,b"),
            (r"eq \l(a,b)", "a,b"),
            (r"eq \b\lc\{(x) ", "x "),
            (r"eq a (b)", "a (b)"),
            ("eq )", ")"),
            ("eq", ""),
        ] {
            assert_eq!(field(code).plain_text(), text, "{code}");
        }
        for code in [
            r"eq \q(a)",
            r"eq \f(a)",
            r"eq \x(a,b)",
            r"eq \o(a,b",
            r"eq a \* MERGEFORMAT",
        ] {
            assert_eq!(field(code).nodes(), None, "{code}");
        }
        assert!(
            EqField::is_one(r" eq\f(a,b)") && EqField::is_one("EQ") && !EqField::is_one("EQUAL")
        );
    }
}
