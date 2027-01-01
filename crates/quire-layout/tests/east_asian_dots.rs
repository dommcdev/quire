//! East Asian letters stand on the printer's dots like others: as Word printed 10.5 pt text in six
//! fonts, in modes 11 and 15.

use std::sync::Arc;

use quire_layout::{Engine, Item};
use quire_model::*;

#[test]
fn east_asian_letters_are_printed_on_whole_dots() {
    for font in ["MS Mincho", "SimSun", "PMingLiU"] {
        let chars = Arc::new(CharProps { fonts: Fonts::all(font), size: Some(21), ..Default::default() });
        let mut doc = Document::default();
        doc.body = vec![Block::para(Paragraph::new("中文輸入漢語國語天地", chars))];
        let layout = Engine::new().layout(&doc);
        let Some(Item::Para(p)) = layout.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!() };
        let line = p.layout.printed(0);
        let xs: Vec<i32> = line.glyphs.iter().map(|g| g.x).collect();
        assert_eq!(xs, [0, 88, 176, 263, 351, 438, 526, 613, 701, 788], "{font}");
    }
}
