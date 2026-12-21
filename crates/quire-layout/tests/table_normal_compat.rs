use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn normal_size_and_alignment_in_styled_cells() {
    // Word, fixed-width table: only Normal's 12pt and left alignment yield to the
    // table when overrideTableStyleFontSizeAndJustification is disabled.
    for (size, enabled, expected, align) in [
        (24, false, 8.0, Align::Right),
        (24, true, 12.0, Align::Left),
        (48, false, 24.0, Align::Right),
        (48, true, 24.0, Align::Left),
    ] {
        let mut normal = Style::para("Normal", "Normal");
        normal.is_default = true;
        normal.chars.size = Some(size);
        normal.para.align = Some(Align::Left);
        let mut style = Style::para("T", "Test");
        style.kind = StyleKind::Table;
        style.table_cond.push(TableCond {
            kind: Some(CondKind::WholeTable),
            chars: CharProps {
                size: Some(16),
                ..Default::default()
            },
            para: ParaProps {
                align: Some(Align::Right),
                ..Default::default()
            },
            ..Default::default()
        });
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).override_table_style_font_size_and_justification = enabled;
        doc.styles = Arc::new(StyleSheet::new(
            CharProps::default(),
            ParaProps::default(),
            vec![normal, style],
        ));
        let mut table = Table::new(1, 1, 6000, Arc::default());
        table.props.style = Some("T".into());
        table.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Test", Arc::default()))];
        doc.body = vec![Block::Table(Arc::new(table))];
        let layout = Engine::new().layout(&doc);
        let p = layout.pages[0]
            .items
            .iter()
            .find_map(|i| match i {
                Item::Para(p) => Some(&p.layout),
                _ => None,
            })
            .unwrap();
        assert_eq!(p.geom.align, align);
        assert_eq!(
            p.shaped.styles[p.shaped.clusters[0].style as usize].size,
            expected
        );
    }
}
