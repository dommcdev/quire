use quire_formats::{SaveFormat, open, save};
use quire_model::numbering::Level;
use quire_model::*;
use std::sync::Arc;

#[test]
fn undefined_levels_do_not_indent_or_count() {
    // Word: level 8 starts at x=252 pt, levels 12 and 9 at x=72 pt.
    let mut doc = Document::default();
    let levels = (0..9)
        .map(|i| Level::new(i, NumFormat::Decimal, "%9.", 3600, 360))
        .collect();
    let num_id = Arc::make_mut(&mut doc.numbering).add_levels(levels);
    doc.body = [8, 12, 8, 9, 8]
        .into_iter()
        .map(|level| {
            let mut p = Paragraph::new("Item", Arc::default());
            p.props.numbering = Some(Some(NumRef { num_id, level }));
            Block::para(p)
        })
        .collect();
    let doc = open(&save(&doc, SaveFormat::Docx).unwrap(), "levels.docx").unwrap();
    let mut counter = Counter::default();
    let mut labels = Vec::new();
    for block in &doc.body {
        let Block::Para(p) = block else { panic!() };
        let props = doc.styles.resolve_para(&p.props, &doc.numbering);
        let nr = props.numbering.flatten().unwrap();
        labels.push(counter.next(&doc.numbering, nr));
        assert_eq!(
            props.indent_left.unwrap_or(0),
            if nr.level == 8 { 3600 } else { 0 }
        );
    }
    assert_eq!(
        labels,
        [
            Some("1.".into()),
            None,
            Some("2.".into()),
            None,
            Some("3.".into())
        ]
    );
}
