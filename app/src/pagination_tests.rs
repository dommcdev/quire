use crate::state::App;
use quire_model::*;
use std::sync::{mpsc, Arc};
use std::time::Duration;

fn large() -> App {
    let mut doc = Document::default();
    doc.body = (0..240)
        .map(|_| {
            let mut p = Paragraph::new("Original", Arc::default());
            p.props.line = Some(LineSpacing::Exact(800));
            Block::para(p)
        })
        .collect();
    App::with_document(doc, None)
}

fn start(app: &mut App) -> mpsc::Receiver<()> {
    let (tx, rx) = mpsc::channel();
    app.waker = Some(Arc::new(move || {
        let _ = tx.send(());
    }));
    assert!(!app.poll_pagination());
    assert!(!app.layout.complete);
    rx
}

#[test]
fn background_completion_updates_page_positions() {
    let mut app = large();
    let pages = app.layout.pages.len();
    start(&mut app)
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert!(app.poll_pagination());
    assert!(app.layout.complete);
    assert!(app.layout.pages.len() > pages);
    assert_eq!(app.page_tops.len(), app.layout.pages.len());
    assert!(!app.poll_pagination());
}

#[test]
fn early_typing_reuses_worker_caches_but_discards_stale_pages() {
    let mut app = large();
    let ready = start(&mut app);
    for key in ["C", "h", "anged"] {
        app.ed.type_text(key);
        app.layout_after_edit();
        assert!(!app.layout.complete);
        assert_eq!(app.engine.last_shaped, 1);
    }
    ready.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(app.poll_pagination());
    assert!(app.layout.complete);
    assert_eq!(app.engine.last_shaped, 1);
    app.relayout();
    assert_eq!(app.engine.last_shaped, 0);
}

#[test]
fn a_queued_result_cannot_replace_an_edit_or_another_document() {
    let mut app = large();
    start(&mut app)
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    app.ed.type_text("Changed");
    app.relayout();
    let edited = app.layout.clone();
    assert!(!app.poll_pagination());
    assert!(Arc::ptr_eq(&edited, &app.layout));
    app.relayout_initial();
    start(&mut app)
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    app.load_doc(Document::default(), None);
    assert!(!app.poll_pagination());
    assert_eq!(app.layout.pages.len(), 1);
}
