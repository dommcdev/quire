use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::{Border, Borders, Document, PageBorderOffset, PageBorders, Rgb};

#[test]
fn open_page_border_reaches_the_paper_edge() {
    // Word page-sides-16, Letter: PDF rectangle 0 18.84 612.12 0.60004.
    let mut doc = Document::default();
    let mut bottom = Border::single(5, Rgb(0xAA0000));
    bottom.space = 19;
    Arc::make_mut(&mut doc.final_section).page_borders = Some(PageBorders {
        borders: Borders {
            bottom: Some(bottom),
            ..Default::default()
        },
        offset_from: PageBorderOffset::Page,
        ..Default::default()
    });
    let layout = Engine::new().layout(&doc);
    let [Item::Line {
        x,
        y,
        w,
        h,
        grid: true,
        ..
    }] = &layout.pages[0].border_items[..]
    else {
        panic!("expected one solid page border on the printer grid");
    };
    let dots = |p| quire_place::dots(quire_place::from_points(p));
    assert_eq!(
        [dots(*x), dots(*x + *w), dots(*y), dots(*y + *h)],
        [0, 5100, 6437, 6442]
    );
}

#[test]
fn open_text_relative_border_uses_the_snapped_margin() {
    // Word page-sides-05: the left border ends at y=735.456 pt.
    let mut doc = Document::default();
    let section = Arc::make_mut(&mut doc.final_section);
    section.margin_left = 851;
    section.margin_top = 1417;
    section.margin_bottom = 1134;
    let mut left = Border::single(5, Rgb(0xAA0000));
    left.space = 19;
    section.page_borders = Some(PageBorders {
        borders: Borders {
            left: Some(left),
            ..Default::default()
        },
        ..Default::default()
    });
    let layout = Engine::new().layout(&doc);
    let [Item::Line {
        x,
        y,
        w,
        h,
        grid: true,
        ..
    }] = &layout.pages[0].border_items[..]
    else {
        panic!("expected one solid page border on the printer grid");
    };
    let dots = |p| quire_place::dots(quire_place::from_points(p));
    assert_eq!(
        [dots(*x), dots(*x + *w), dots(*y), dots(*y + *h)],
        [191, 196, 590, 6128]
    );
}
