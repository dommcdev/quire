use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// HTML auto spacing after a cell's last paragraph goes, but stays after a list item (measured in
/// Word: 14 pt).
#[test]
fn auto_space_after_a_list_item_that_ends_a_cell_stays() {
    let height = |list: bool| {
        let mut doc = Document::default();
        let id = Arc::make_mut(&mut doc.numbering).add_list(ListKind::Numbered);
        let mut p = Paragraph::new("x", Arc::default());
        (p.props.before_auto, p.props.after_auto) = (Some(true), Some(true));
        p.props.numbering = list.then_some(Some(NumRef { num_id: id, level: 0 }));
        let mut t = Table::new(1, 1, 4000, Arc::default());
        t.rows[0].cells[0].blocks = vec![Block::para(p)];
        doc.body = vec![Block::Table(Arc::new(t))];
        let l = Engine::new().layout(&doc);
        l.tables[0].bottom - l.tables[0].top
    };
    let more = height(true) - height(false);
    assert!((more - 14.0).abs() < 0.3, "{more}");
}

/// Between two list items it goes only if they're of the same list definition.
#[test]
fn auto_space_between_items_goes_within_one_list_only() {
    let gap = |same: bool| {
        let mut doc = Document::default();
        let n = Arc::make_mut(&mut doc.numbering);
        let ids = [n.add_list(ListKind::Numbered), n.add_list(ListKind::Numbered)];
        doc.body = [ids[0], ids[!same as usize]]
            .map(|num_id| {
                let mut p = Paragraph::new("x", Arc::default());
                (p.props.before_auto, p.props.after_auto) = (Some(true), Some(true));
                p.props.numbering = Some(Some(NumRef { num_id, level: 0 }));
                Block::para(p)
            })
            .to_vec();
        let l = Engine::new().layout(&doc);
        let y: Vec<f32> = l.pages[0].items.iter().filter_map(|i| if let Item::Para(p) = i { Some(p.oy) } else { None }).collect();
        y[1] - y[0]
    };
    let more = gap(false) - gap(true);
    assert!((more - 14.0).abs() < 0.3, "{more}");
}
