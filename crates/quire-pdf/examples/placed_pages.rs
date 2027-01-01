//! One page of plain text, placed by `quire_place` and drawn without Quire's layout, to compare
//! with the same page from Word.
//!
//!   placed_pages FAMILY FONT.ttf OUT.pdf [PT]
//!
//! The text is `placed_pages.txt`: Letter, 1 inch margins, left aligned, single spaced, 8 pt after
//! each paragraph, no kerning.

use std::sync::Arc;

use krilla::Document;
use krilla::color::rgb;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::Font;
use quire_pdf::placed::{PlacedGlyph, Run, draw};
use quire_place::hinted::{Face, starting_advance};
use quire_place::{Align, Glyph, Line, LineBox, Spacing, dots, em_dots, exact, pdf, place};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, MetadataProvider, instance::LocationRef, instance::Size};

const TEXT: &str = include_str!("placed_pages.txt");

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [family, path, out, rest @ ..] = &args[..] else { panic!("usage: placed_pages FAMILY FONT.ttf OUT.pdf [PT]") };
    let size: f64 = rest.first().map_or(11.0, |v| v.parse().expect("a size in points"));
    let data = std::fs::read(path).expect("font file");
    let file = FontRef::new(&data).expect("font");
    let upem = i32::from(file.head().unwrap().units_per_em());
    let advances = file.glyph_metrics(Size::unscaled(), LocationRef::default());
    let glyph = |c: char| file.charmap().map(c).unwrap_or_default();
    let design = |c: char| advances.advance_width(glyph(c)).unwrap_or_default() as i32;
    let width = |c: char| pdf::width(family, false, false, c, design(c), upem);

    let mut widths: Vec<u16> = (0..file.maxp().unwrap().num_glyphs())
        .map(|g| pdf::width("", false, false, ' ', advances.advance_width(u32::from(g).into()).unwrap_or_default() as i32, upem) as u16)
        .collect();
    for c in TEXT.chars().filter(|c| *c != '\n') {
        widths[glyph(c).to_u32() as usize] = width(c) as u16;
    }

    // Rule 10: the typographic metrics if the font asks for them, otherwise those of Windows.
    let (os2, hhea) = (file.os2().unwrap(), file.hhea().unwrap());
    let (ascent, descent, gap) = if os2.fs_selection().bits() & 128 != 0 {
        (os2.s_typo_ascender().into(), -i32::from(os2.s_typo_descender()), i32::from(os2.s_typo_line_gap()))
    } else {
        let (a, d) = (i32::from(os2.us_win_ascent()), i32::from(os2.us_win_descent()));
        let height = i32::from(hhea.ascender().to_i16()) - i32::from(hhea.descender().to_i16());
        (a, d, (i32::from(hhea.line_gap().to_i16()) - (a + d - height)).max(0))
    };
    let units = |v: i32| exact(f64::from(v) * 2048.0 / f64::from(upem), size);
    let shape = LineBox::new(units(ascent) + units(gap), units(descent), units(ascent) + units(gap) + units(descent), Spacing::Multiple(240.0), 0.0);

    let font = Font::new_with_widths(data.clone().into(), 0, Arc::from(widths)).expect("font");
    let (page, em, face) = (pdf::Page::new(12240.0, 15840.0), em_dots(size), Face::find(family, false, false));
    let (margin, room, after) = (600.0, 3900.0, 160.0 / 2.4);
    let mut document = Document::new();
    let mut sheet = document.start_page_with(PageSettings::from_wh(612.0, 792.0).unwrap().with_rgb_group(true));
    let mut surface = sheet.surface();
    surface.set_fill(Some(Fill { paint: rgb::Color::new(0, 0, 0).into(), ..Default::default() }));
    let mut top = 600.0;
    for paragraph in TEXT.lines() {
        let mut start = 0;
        while start < paragraph.len() {
            // As many words as fit, by exact widths (rule 2).
            let (mut end, mut x) = (start, 0.0);
            for word in paragraph[start..].split_inclusive(' ') {
                let measure = |s: &str| s.chars().map(|c| units(design(c))).sum::<f64>();
                if end > start && x + measure(word.trim_end()) > room + 2.0 / 1024.0 / 2.4 {
                    break;
                }
                x += measure(word);
                end += word.len();
            }
            let text = &paragraph[start..end];
            let begin = start;
            start = end;
            let last = start == paragraph.len();
            let glyphs: Vec<Glyph> = text
                .chars()
                .map(|c| Glyph { exact: units(design(c)), native: starting_advance(face, c, design(c), upem, em), space: c == ' ' })
                .collect();
            let line = Line { width: room, end: dots(room), align: Align::Left, last, mode15: true };
            let mut printed = Vec::new();
            let shift = place(&glyphs, &line, &mut printed);
            let space = if last { after } else { 0.0 };
            let placed: Vec<PlacedGlyph> = text
                .char_indices()
                .zip(printed)
                .map(|((i, c), advance)| PlacedGlyph { id: glyph(c).to_u32(), text: i..i + c.len_utf8(), advance, width: width(c) })
                .collect();
            let at = (dots(margin) + shift, shape.baseline(top, space));
            let chars: Vec<char> = paragraph.chars().collect();
            let first = paragraph[..begin].chars().count();
            let mut cuts = pdf::operations(&chars, first..first + placed.len(), &[0], true, |_| false);
            cuts.push(first + placed.len());
            let mut x = at.0;
            for cut in cuts.windows(2) {
                let glyphs = &placed[cut[0] - first..cut[1] - first];
                draw(&mut surface, &page, 792.0, &Run { font: &font, em, scale: 1.0, at: (x, at.1), text, glyphs, skew: 0.0, embolden: false, effects: false, paint: Default::default() });
                x += glyphs.iter().map(|g| g.advance).sum::<i32>();
            }
            top += shape.height() + space;
        }
    }
    surface.finish();
    sheet.finish();
    std::fs::write(out, document.finish().expect("PDF")).expect("write");
}
