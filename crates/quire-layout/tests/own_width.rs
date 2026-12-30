//! A letter's width in Word's font by itself, whatever is kerned, joined or installed (from the font files).
use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn a_letter_has_the_width_of_words_font() {
    for (font, text, widths) in [
        ("Times New Roman", "A A", [1479, 512, 1479]),
        ("Arial Narrow", "of ", [934, 467, 467]),
        ("Calibri", "ti ", [686, 470, 463]),
    ] {
        let props = CharProps {
            fonts: Fonts::all(font),
            size: Some(24),
            kern: Some(2),
            ligatures: Some(true),
            ..Default::default()
        };
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).no_ligatures = false;
        d.body = vec![Block::para(Paragraph::new(text, Arc::new(props)))];
        let l = Engine::new().layout(&d);
        let Item::Para(p) = l.pages[0]
            .items
            .iter()
            .find(|i| matches!(i, Item::Para(_)))
            .unwrap()
        else {
            unreachable!()
        };
        let st = &p.layout.shaped.styles[p.layout.shaped.clusters[0].style as usize];
        assert_eq!(
            [0, 1, 2].map(|i| st.own_width(text, i..i + 1).unwrap()),
            widths,
            "{font}"
        );
        assert!(st.font_name().eq_ignore_ascii_case(font));
    }
}

#[test]
fn empty_autofit_cells_reserve_six_twips_of_text_room() {
    // Word 16.0.20729, empty-width-0. There are no text markers inside the cells;
    // their two fill rectangles span 600..603 and 603..605 printer dots.
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let mut table = Table::new(1, 2, 3200, Arc::default());
    table.props.borders = None;
    table.props.cell_margins.left = Some(0);
    table.props.cell_margins.right = Some(0);
    for cell in &mut table.rows[0].cells {
        cell.props.width = TblWidth::default();
    }
    doc.body = vec![
        Block::para(Paragraph::new("Above", Arc::default())),
        Block::Table(Arc::new(table)),
        Block::para(Paragraph::new("Below", Arc::default())),
    ];
    let layout = Engine::new().layout(&doc);
    let printed: Vec<_> = layout.tables[0]
        .edges
        .iter()
        .map(|&x| quire_place::dots(quire_place::from_points(x)))
        .collect();
    assert_eq!(printed, [600, 603, 605]);
}
