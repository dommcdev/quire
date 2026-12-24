//! Tables keep room for deleted text that isn't shown, and count deleted rows in their style.
//! Measured in Word.
use quire_layout::*;
use quire_model::*;
use std::sync::Arc;

const LONG: &str = "Donaudampfschifffahrtsgesellschaft";

fn deleted(c: &CharProps) -> Arc<CharProps> {
    Arc::new(CharProps { rev: Some(Arc::new(Revision { kind: RevKind::Delete, id: 1, author: "x".into(), date: None })), ..c.clone() })
}

/// A table of a column of `texts`, `gone` ones deleted, the first with the text of another cell
/// beside it.
fn table(texts: &[(&str, bool)]) -> Document {
    let mut t = Table::new(texts.len(), 2, 1000, Arc::default());
    for (row, (text, gone)) in t.rows.iter_mut().zip(texts) {
        for (c, text) in row.cells.iter_mut().zip([*text, "x"]) {
            c.props.width = TblWidth::default();
            c.blocks = vec![Block::para(Paragraph::new(text, if *gone { deleted(&CharProps::default()) } else { Arc::default() }))];
        }
    }
    Document { body: vec![Block::Table(Arc::new(t)), Block::para(Paragraph::default())], ..Default::default() }
}

/// Where the second column starts.
fn second_column(d: &Document) -> f32 {
    let l = Engine::new().layout(d);
    l.pages[0].items.iter().find_map(|i| match i {
        Item::Para(p) if &*p.layout.shaped.text == "x" => Some(p.x),
        _ => None,
    }).unwrap()
}

#[test]
fn columns_have_room_for_deleted_text() {
    let mut d = table(&[("ab", false), (LONG, true)]);
    // (The other cell in its row stays.)
    let before = second_column(&d);
    d.resolve_changes(None, true);
    assert!(!d.plain_text().contains(LONG));
    let after = second_column(&d);
    assert!((after - before).abs() < 0.01, "{after} vs {before}");
    assert!(after > second_column(&table(&[("ab", false), ("", false)])) + 100.0);
}

#[test]
fn accepting_in_the_editor_takes_the_room_too() {
    let mut e = Editor::new(table(&[("ab", false), (LONG, true)]));
    e.resolve_changes(None, true);
    let left = second_column(&e.doc);
    assert!((left - second_column(&table(&[("ab", false), ("", false)]))).abs() < 0.01, "{left}");
}

#[test]
fn bands_count_deleted_rows() {
    let shades = |gone: Option<usize>| {
        let mut d = table(&[("a", false), ("b", false), ("c", false), ("d", false)]);
        let mut style = Style::para("Bands", "Bands");
        style.kind = StyleKind::Table;
        style.table_cond = vec![TableCond { kind: Some(CondKind::Band1Horz), shading: Some(Some(Rgb(0x123456))), ..Default::default() }];
        d.styles = Arc::new(StyleSheet::new(CharProps::default(), ParaProps::default(), vec![style]));
        let Block::Table(t) = &mut d.body[0] else { unreachable!() };
        let t = Arc::make_mut(t);
        t.props.style = Some("Bands".into());
        t.props.look = Some("0400".into());
        if let Some(i) = gone {
            let rev = Arc::new(Revision { kind: RevKind::Delete, id: 1, author: "x".into(), date: None });
            t.rows[i].props.revisions.push((rev, "".into()));
        }
        d.resolve_changes(None, true);
        let l = Engine::new().layout(&d);
        let mut tops: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Rect { y, color: Rgb(0x123456), .. } = i { Some(*y) } else { None }).collect();
        tops.dedup();
        tops
    };
    // Rows 1 and 3 of four; without the first, only what was the third is left, second now.
    let (all, less) = (shades(None), shades(Some(0)));
    assert_eq!((all.len(), less.len()), (2, 1));
    assert!((all[0] - 72.0).abs() < 1.0 && less[0] > all[0] + 5.0, "{all:?} {less:?}");
}
