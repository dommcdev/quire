use quire_layout::*;
use quire_model::numbering::Level;
use quire_model::*;
use std::sync::Arc;

#[test]
fn a_fraction_of_a_twip_beyond_a_stop_passes_it() {
    let mut doc = Document::default();
    doc.body.clear();
    // In Word, Arial 12 pt "1." spans 200.15625 twips. At 200 the text
    // goes to the next stop; at 201 it fits, for both kinds of stop.
    for (left, hanging, stop, size, text) in [
        (1080, 200, None, 24, "%1."),
        (1080, 201, None, 24, "%1."),
        (1080, 1080, Some(200), 24, "%1."),
        (1080, 1080, Some(201), 24, "%1."),
        // Arial 11 pt "1.1." ends at 719.953125 twips, just before the default stop.
        (0, -353, None, 22, "%1.1."),
    ] {
        let mut level = Level::new(0, NumFormat::Decimal, text, left, hanging);
        level.chars.fonts = Fonts::all("Arial");
        level.chars.size = Some(size);
        if let Some(pos) = stop {
            level.para.tabs = Some(
                [TabStop {
                    pos,
                    align: TabAlign::Left,
                    leader: TabLeader::None,
                }]
                .into(),
            );
        }
        let num_id = Arc::make_mut(&mut doc.numbering).add_levels(vec![level]);
        let mut p = Paragraph::new("Test item", Arc::default());
        p.props.numbering = Some(Some(NumRef { num_id, level: 0 }));
        doc.body.push(Block::para(p));
    }
    let layout = Engine::new().layout(&doc);
    let starts: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Para(p) => Some(p.layout.lines[0].left),
            _ => None,
        })
        .collect();
    assert_eq!(starts, [72.0, 54.0, 54.0, 10.05, 36.0]);
}
