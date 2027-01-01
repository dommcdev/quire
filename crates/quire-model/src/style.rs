//! Named styles and the property cascade:
//! document defaults → paragraph style chain (`basedOn`) → numbering level → character style
//! chain → direct formatting.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::doc::{Margins, NO_BANDS, VAlign};
use crate::numbering::Numbering;
use crate::props::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleKind {
    Paragraph,
    Character,
    Table,
    Numbering,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub kind: StyleKind,
    pub based_on: Option<Arc<str>>,
    /// Style of the paragraph Enter creates after this one.
    pub next: Option<Arc<str>>,
    pub link: Option<Arc<str>>,
    pub para: ParaProps,
    pub chars: CharProps,
    /// Table-level properties of a table style (borders, cell margins).
    pub table: Option<crate::doc::TableProps>,
    /// A table style's formatting for the whole table and its conditional parts.
    pub table_cond: Vec<TableCond>,
    pub is_default: bool,
    pub hidden: bool,
    pub ui_priority: Option<i32>,
    pub q_format: bool,
    /// The style's original XML. Written back verbatim while `dirty` is false, so table-style
    /// conditional formats and everything else we don't model survive a round trip.
    pub source_xml: Option<Arc<str>>,
    pub dirty: bool,
}

/// The parts of a table a table style formats differently (`w:tblStylePr/@w:type`), in the
/// order they apply (later wins).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CondKind {
    WholeTable,
    Band1Vert,
    Band2Vert,
    Band1Horz,
    Band2Horz,
    FirstCol,
    LastCol,
    FirstRow,
    LastRow,
    NeCell,
    NwCell,
    SeCell,
    SwCell,
}

impl CondKind {
    pub fn parse(s: &str) -> Option<CondKind> {
        Some(match s {
            "wholeTable" => CondKind::WholeTable,
            "band1Vert" => CondKind::Band1Vert,
            "band2Vert" => CondKind::Band2Vert,
            "band1Horz" => CondKind::Band1Horz,
            "band2Horz" => CondKind::Band2Horz,
            "firstCol" => CondKind::FirstCol,
            "lastCol" => CondKind::LastCol,
            "firstRow" => CondKind::FirstRow,
            "lastRow" => CondKind::LastRow,
            "neCell" => CondKind::NeCell,
            "nwCell" => CondKind::NwCell,
            "seCell" => CondKind::SeCell,
            "swCell" => CondKind::SwCell,
            _ => return None,
        })
    }
}

/// Formatting a table style gives one part of a table.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TableCond {
    pub kind: Option<CondKind>,
    pub chars: CharProps,
    pub para: ParaProps,
    /// `Some(None)` takes away the shading of the parts below.
    pub shading: Option<Option<Rgb>>,
    pub shade_pattern: Option<ShadePattern>,
    pub v_align: Option<VAlign>,
    pub margins: Margins,
    pub borders: Borders,
    /// Where the part's rows put the table (`w:trPr/w:jc`).
    pub row_align: Option<Align>,
    /// Whether the part's rows are repeated on every page (`w:trPr/w:tblHeader`).
    pub header: Option<bool>,
}

impl Style {
    pub fn para(id: &str, name: &str) -> Style {
        Style {
            id: id.into(),
            name: name.into(),
            kind: StyleKind::Paragraph,
            based_on: None,
            next: None,
            link: None,
            para: ParaProps::default(),
            chars: CharProps::default(),
            table: None,
            table_cond: Vec::new(),
            is_default: false,
            hidden: false,
            ui_priority: None,
            q_format: true,
            source_xml: None,
            dirty: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleSheet {
    pub default_chars: CharProps,
    pub default_para: ParaProps,
    pub styles: Vec<Style>,
    index: FxHashMap<Arc<str>, usize>,
    /// Raw `w:docDefaults` for verbatim round trip while defaults are untouched.
    pub defaults_xml: Option<Arc<str>>,
    pub defaults_dirty: bool,
}

/// Fully resolved character formatting for layout. Fonts are still [`FontRef`]s (theme slots
/// resolve against the document theme in layout).
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedChar {
    pub props: CharProps,
}

impl StyleSheet {
    pub fn new(default_chars: CharProps, default_para: ParaProps, styles: Vec<Style>) -> StyleSheet {
        let mut s = StyleSheet { default_chars, default_para, styles, ..Default::default() };
        s.reindex();
        s
    }

    pub fn reindex(&mut self) {
        self.index = self.styles.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
    }

    /// A table style's conditional formats, inherited ones first, and its table-level
    /// properties (the nearest style in the chain that has them).
    pub fn table_style(&self, id: &str) -> (Vec<TableCond>, Option<crate::doc::TableProps>) {
        let mut chain = Vec::new();
        let mut cur = self.get(id);
        while let Some(st) = cur {
            if chain.len() > 10 || chain.iter().any(|s: &&Style| s.id == st.id) {
                break;
            }
            chain.push(st);
            cur = st.based_on.as_deref().and_then(|b| self.get(b));
        }
        let mut props = chain.iter().find_map(|s| s.table.clone());
        // Cell margins and indent inherit along the basedOn chain (Word's Normal Table pads
        // cells 0.075" on the left and right with tblInd=0, which a Table Grid that only sets
        // borders keeps).
        if let Some(p) = props.as_mut() {
            // Borders come all together from the nearest style that has any (measured in Word).
            p.borders = chain.iter().filter_map(|s| s.table.as_ref()?.borders).find(|b| !b.is_empty());
            for s in &chain {
                if let Some(t) = &s.table {
                    p.indent = p.indent.or(t.indent);
                    p.align = p.align.or(t.align);
                    let (m, d) = (&mut p.cell_margins, &t.cell_margins);
                    m.top = m.top.or(d.top);
                    m.left = m.left.or(d.left);
                    m.bottom = m.bottom.or(d.bottom);
                    m.right = m.right.or(d.right);
                    p.cell_spacing = p.cell_spacing.or(t.cell_spacing);
                    p.bidi = p.bidi.or(t.bidi);
                    for (own, base) in [(&mut p.row_band_size, t.row_band_size), (&mut p.col_band_size, t.col_band_size)] {
                        *own = if matches!(*own, 0 | NO_BANDS) && base > 0 { base } else { *own };
                    }
                }
            }
        }
        // Only the built-in name "Normal Table" supplies an implicit zero indent, even
        // without tblPr. Neither the style id nor w:default does so (measured in Word).
        if chain.iter().any(|s| &*s.name == "Normal Table") {
            props.get_or_insert_default().indent.get_or_insert(0);
        }
        let conds = chain.iter().rev().flat_map(|s| s.table_cond.iter().cloned()).collect();
        (conds, props)
    }

    pub fn get(&self, id: &str) -> Option<&Style> {
        self.index.get(id).map(|&i| &self.styles[i])
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Style> {
        let i = *self.index.get(id)?;
        Some(&mut self.styles[i])
    }

    /// Adds or replaces a style by id.
    pub fn upsert(&mut self, style: Style) {
        match self.index.get(&style.id) {
            Some(&i) => self.styles[i] = style,
            None => {
                self.index.insert(style.id.clone(), self.styles.len());
                self.styles.push(style);
            }
        }
    }

    /// The default style of a kind (`w:default="1"`); when several claim it, the last one wins
    /// (ECMA-376 §17.7.4.17).
    pub fn default_of(&self, kind: StyleKind) -> Option<&Style> {
        self.styles.iter().rfind(|s| s.kind == kind && s.is_default)
    }

    /// Looks a style up by display name ("heading 1", "Title"), case-insensitively.
    pub fn by_name(&self, name: &str) -> Option<&Style> {
        self.styles.iter().find(|s| s.name.eq_ignore_ascii_case(name))
    }

    /// The paragraph style id a paragraph uses: its own, or the default paragraph style.
    pub fn para_style_id<'a>(&'a self, props: &'a ParaProps) -> Option<&'a str> {
        match &props.style {
            Some(s) if self.get(s).is_some() => Some(s),
            _ => self.default_of(StyleKind::Paragraph).map(|s| &*s.id),
        }
    }

    /// The `basedOn` chain from root to `id` (cycle-safe, at most 16 deep).
    pub fn chain(&self, id: &str) -> Vec<&Style> {
        let mut out = Vec::new();
        let mut cur = self.get(id);
        while let Some(s) = cur {
            if out.len() >= 16 || out.iter().any(|o: &&Style| o.id == s.id) {
                break;
            }
            out.push(s);
            cur = s.based_on.as_deref().and_then(|b| self.get(b));
        }
        out.reverse();
        out
    }

    /// Resolved paragraph properties: defaults → style chain → numbering level → direct.
    pub fn resolve_para(&self, direct: &ParaProps, numbering: &Numbering) -> ParaProps {
        let mut out = self.default_para.clone();
        // Which style brings the list: the nearest in the chain with w:numPr.
        // Word does not apply numbering solely from w:lvl/w:pStyle when the style has no w:numPr
        // (measured in Word).
        let chain = self.para_style_id(direct).map(|id| self.chain(id)).unwrap_or_default();
        let list_at = chain.iter().rposition(|s| s.para.numbering.is_some());
        let level_para = |nr: Option<Option<NumRef>>| -> Option<&ParaProps> {
            let nr = nr.flatten()?;
            numbering.level(nr.num_id, nr.level).map(|l| &l.para)
        };
        // A list taken off (`w:numId` 0) by a style or on the paragraph takes the left and first-line
        // indents of the styles before it with it (measured in Word); its own indents still apply.
        for (i, s) in chain.iter().enumerate() {
            // A list from a style puts its level's indents over the styles before it; that style
            // and the ones based on it keep their own indents (Word).
            if Some(i) == list_at
                && direct.numbering.is_none()
                && let Some(lp) = level_para(s.para.numbering)
            {
                out.merge_from(lp);
            }
            if s.para.numbering == Some(None) {
                (out.indent_left, out.indent_first) = (Some(0), Some(0));
                (out.indent_left_chars, out.indent_first_chars) = (None, None);
            }
            out.merge_from(&s.para);
            if s.para.outline_level.is_none()
                && let Some(lvl) = Self::builtin_heading_outline(&s.name, &s.id)
            {
                out.outline_level = Some(lvl);
            }
        }
        if direct.numbering == Some(None) {
            (out.indent_left, out.indent_first) = (Some(0), Some(0));
            (out.indent_left_chars, out.indent_first_chars) = (None, None);
        }
        // A list set on the paragraph puts its level's indents over every style's.
        if direct.numbering.is_some() {
            out.numbering = direct.numbering;
            if let Some(lp) = level_para(direct.numbering) {
                out.merge_from(lp);
            }
        }
        let mut d = direct.clone();
        d.style = None;
        out.merge_from(&d);
        out.style = self.para_style_id(direct).map(Into::into);
        // (Without a document grid.)
        out.space_from_lines(240);
        out
    }

    /// Infers Word's built-in outline level (0..=8) for Heading 1..9 styles when `w:outlineLvl` is
/// omitted (e.g. Google Docs DOCX exports).
fn builtin_heading_outline(name: &str, id: &str) -> Option<u8> {
    let parse = |s: &str, prefix: &str| -> Option<u8> {
        let rest = s.get(..prefix.len())?.eq_ignore_ascii_case(prefix).then(|| &s[prefix.len()..])?;
        let n: u8 = rest.parse().ok()?;
        (1..=9).contains(&n).then_some(n - 1)
    };
    parse(name, "heading ").or_else(|| parse(id, "Heading"))
}

/// Resolved character properties of a run in a paragraph with `para_style`.
    pub fn resolve_char(&self, para_style: Option<&str>, direct: &CharProps) -> CharProps {
        let mut out = self.default_chars.clone();
        if let Some(id) = para_style {
            for s in self.chain(id) {
                out.merge_from(&s.chars);
            }
        }
        if let Some(cs) = &direct.style
            // (DOCX has the built-in style's English name, DOC gets its English ID.)
            && !(direct.toc_link && [Some(&**cs), self.get(cs).map(|s| &*s.name)].into_iter().flatten().any(|s| s.eq_ignore_ascii_case("Hyperlink")))
        {
            // OOXML §17.7.3 toggle-property XOR semantics: a character style toggling on
            // bold/italic/caps/smallCaps/strike when the paragraph style already has it on flips it off
            // (e.g. Emphasis italic inside an italic blockquote becomes upright). The other toggle
            // properties (strike, outline, shadow, emboss, imprint, vanish) do the same. One turning
            // it off changes nothing, and with the property on in the document's defaults both are
            // the other way round (measured in Word).
            let mut char_style = CharProps::default();
            for s in self.chain(cs) {
                char_style.merge_from(&s.chars);
            }
            macro_rules! xor_toggle {
                ($f:ident) => {
                    if let Some(on) = char_style.$f {
                        let base = self.default_chars.$f.unwrap_or(false);
                        char_style.$f = Some(on ^ out.$f.unwrap_or(base) ^ base);
                    }
                };
            }
            xor_toggle!(bold);
            xor_toggle!(italic);
            xor_toggle!(cs_bold);
            xor_toggle!(cs_italic);
            xor_toggle!(caps);
            xor_toggle!(small_caps);
            xor_toggle!(strike);
            xor_toggle!(dstrike);
            xor_toggle!(outline);
            xor_toggle!(shadow);
            xor_toggle!(emboss);
            xor_toggle!(imprint);
            xor_toggle!(hidden);
            // A character style's highlight is not shown (measured in Word in modes 11, 12, 14
            // and 15: direct, paragraph-style and docDefaults highlights print, a character
            // style's does not, and it does not override those either; its shading does print).
            char_style.highlight = None;
            out.merge_from(&char_style);
        }
        let mut d = direct.clone();
        d.style = None;
        out.merge_from(&d);
        out.style = direct.style.clone();
        if let Some(s) = &direct.symbol {
            let font = Some(FontRef::Name(s.font.clone()));
            out.fonts = Fonts { ascii: font.clone(), h_ansi: font.clone(), east_asia: font.clone(), cs: font };
        }
        out
    }

    /// Paragraph styles to offer in the style menu, in Google Docs order first.
    pub fn menu_styles(&self) -> Vec<&Style> {
        const ORDER: &[&str] =
            &["Normal", "Title", "Subtitle", "Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "Heading6"];
        let mut out: Vec<&Style> = ORDER.iter().filter_map(|id| self.get(id)).collect();
        for s in &self.styles {
            if s.kind == StyleKind::Paragraph && !s.hidden && s.q_format && !out.iter().any(|o| o.id == s.id) {
                out.push(s);
            }
        }
        out
    }

    /// Google Docs' default styles: Arial 11pt, 1.15 line spacing, its Title/Subtitle/Heading 1–6.
    pub fn google_docs_defaults() -> StyleSheet {
        let default_chars = CharProps {
            fonts: Fonts::all("Arial"),
            size: Some(22),
            color: Some(Color::Rgb(Rgb::BLACK)),
            lang: Some("en".into()),
            ..Default::default()
        };
        let default_para = ParaProps {
            space_before: Some(0),
            space_after: Some(0),
            line: Some(LineSpacing::Multiple(1.15)),
            widow_control: Some(true),
            ..Default::default()
        };
        let mut normal = Style::para("Normal", "Normal");
        normal.is_default = true;
        let mut styles = vec![normal];
        let mut heading = |id: &str, name: &str, size: u16, before: i32, after: i32, color: Option<u32>, outline: Option<u8>, italic: bool| {
            let mut s = Style::para(id, name);
            s.based_on = Some("Normal".into());
            s.next = Some("Normal".into());
            s.para = ParaProps {
                space_before: Some(before),
                space_after: Some(after),
                keep_next: Some(true),
                keep_lines: Some(true),
                outline_level: outline,
                ..Default::default()
            };
            s.chars = CharProps {
                size: Some(size),
                color: color.map(|c| Color::Rgb(Rgb(c))),
                italic: italic.then_some(true),
                ..Default::default()
            };
            styles.push(s);
        };
        heading("Title", "Title", 52, 0, 60, None, None, false);
        heading("Subtitle", "Subtitle", 30, 0, 320, Some(0x666666), None, false);
        heading("Heading1", "heading 1", 40, 400, 120, None, Some(0), false);
        heading("Heading2", "heading 2", 32, 360, 120, None, Some(1), false);
        heading("Heading3", "heading 3", 28, 320, 80, Some(0x434343), Some(2), false);
        heading("Heading4", "heading 4", 24, 280, 80, Some(0x666666), Some(3), false);
        heading("Heading5", "heading 5", 22, 240, 80, Some(0x666666), Some(4), false);
        heading("Heading6", "heading 6", 22, 240, 80, Some(0x666666), Some(5), true);
        let mut link = Style::para("Hyperlink", "Hyperlink");
        link.kind = StyleKind::Character;
        link.chars = CharProps {
            color: Some(Color::Rgb(Rgb(0x1155CC))),
            underline: Some(Underline::Single),
            ..Default::default()
        };
        styles.push(link);
        let mut list = Style::para("ListParagraph", "List Paragraph");
        list.based_on = Some("Normal".into());
        list.para.indent_left = Some(720);
        list.para.contextual_spacing = Some(true);
        styles.push(list);
        // Word's default table style: tables without their own style get 0.075" side padding
        // from it (with no default table style at all, Word pads cells by nothing).
        let mut table = Style::para("TableNormal", "Normal Table");
        table.kind = StyleKind::Table;
        table.is_default = true;
        table.hidden = true;
        table.ui_priority = Some(99);
        table.table = Some(crate::doc::TableProps {
            indent: Some(0),
            cell_margins: crate::doc::Margins { top: Some(0), left: Some(108), bottom: Some(0), right: Some(108) },
            ..Default::default()
        });
        styles.push(table);
        StyleSheet::new(default_chars, default_para, styles)
    }

    /// Display name for a style id ("heading 1" → "Heading 1").
    pub fn display_name(&self, id: &str) -> String {
        let name = self.get(id).map_or(id, |s| &s.name);
        let mut c = name.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    }
}
