use quire_layout::{Engine, Item};
use quire_model::*;
use std::sync::Arc;

#[test]
fn background_snapshot_matches_full_layout_and_keeps_its_caches() {
    let mut doc = Document::default();
    doc.body = (0..260)
        .map(|i| {
            let mut p = Paragraph::new(&format!("Paragraph {i}"), Arc::default());
            p.props.line = Some(LineSpacing::Exact(800));
            Block::para(p)
        })
        .collect();
    let mut engine = Engine::new();
    let preview = engine.layout_upto(&doc, 6);
    assert!(!preview.complete);
    let initial = engine.last_shaped;
    let mut worker = engine.for_background_layout();
    let snapshot = doc.clone();
    let job = std::thread::spawn(move || {
        let layout = worker.layout(&snapshot);
        (worker, layout)
    });
    let full = engine.layout(&doc);
    let (mut worker, result) = job.join().unwrap();
    assert!(initial > 0);
    assert_eq!(worker.last_shaped, engine.last_shaped);
    assert!(result.complete);
    assert_eq!(result.pages.len(), full.pages.len());
    for (page, expected) in result.pages.iter().zip(&full.pages) {
        let positions = |page: &quire_layout::Page| {
            page.items
                .iter()
                .filter_map(|item| match item {
                    Item::Para(p) => Some((p.path.clone(), p.lines.clone(), p.x, p.oy)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(positions(page), positions(expected));
    }
    worker.layout(&doc);
    assert_eq!(worker.last_shaped, 0);
}
