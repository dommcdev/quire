use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn only_normal_table_supplies_an_implicit_zero_indent() {
    // Word, 1-inch page margin, 80 twips of left padding, no tblInd.
    let mut engine = Engine::new();
    for mode in [11, 12, 14, 15] {
        for name in ["Base Style", "Normal Table"] {
            let mut d = Document::default();
            Arc::make_mut(&mut d.settings).compat_mode = mode;
            Arc::make_mut(&mut d.final_section).margin_left = 1440;
            let mut base = Style::para("Base", name);
            base.kind = StyleKind::Table;
            base.is_default = true;
            let mut child = Style::para("Child", "Child");
            child.kind = StyleKind::Table;
            child.based_on = Some("Base".into());
            d.styles = Arc::new(StyleSheet::new(
                Default::default(),
                Default::default(),
                vec![base, child],
            ));
            d.styles_changed();
            let mut t = Table::new(1, 1, 5000, Arc::default());
            t.props.style = Some("Child".into());
            t.props.indent = None;
            t.props.borders = None;
            t.props.cell_margins.left = Some(80);
            t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Based", Arc::default()))];
            d.body = vec![Block::Table(Arc::new(t))];
            let layout = engine.layout(&d);
            let x = layout.pages[0]
                .items
                .iter()
                .find_map(|i| {
                    if let Item::Para(p) = i {
                        Some(p.x)
                    } else {
                        None
                    }
                })
                .unwrap();
            let word = if mode < 15 && name == "Normal Table" {
                72.02
            } else {
                75.98
            };
            assert!((x - word).abs() < 0.1, "{mode} {name}: {x} vs {word}");
        }
    }
}
