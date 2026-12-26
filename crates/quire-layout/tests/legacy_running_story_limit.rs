use quire_layout::Engine;
use quire_model::*;
use std::sync::Arc;

#[test]
fn legacy_headers_and_footers_fit_whole_lines_in_half_a_page() {
    // Word modes 11 and 14 on an 8033-twip sheet: 4016 fits, 4017 drops
    // the second line. The 200/500 twip distances aren't part of that limit.
    let line = |height| {
        let mut p = Paragraph::new("Line", Arc::default());
        p.props.line = Some(LineSpacing::Exact(height));
        p.props.space_after = Some(0);
        Block::para(p)
    };
    let mut engine = Engine::new();
    for (mode, total, exact, header, top, bottom) in [
        (11, 4016, false, 4216, 4216, 3517),
        (14, 4017, false, 600, 900, 7133),
        (14, 4017, true, 4217, 900, 7133),
    ] {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        doc.body = vec![line(240), line(300)];
        let s = Arc::make_mut(&mut doc.final_section);
        s.page_h = 8033;
        (s.margin_top, s.margin_bottom) = (900, 900);
        (s.header_dist, s.footer_dist) = (200, 500);
        s.exact_top = exact;
        s.headers.default = Some(0);
        s.footers.default = Some(1);
        for kind in [HfKind::Header, HfKind::Footer] {
            Arc::make_mut(&mut doc.header_footers).push(HeaderFooter {
                kind,
                blocks: vec![line(400), line(total - 400)],
            });
        }
        let layout = engine.layout(&doc);
        assert_eq!(layout.pages.len(), if bottom < top { 2 } else { 1 });
        let page = &layout.pages[0];
        let twips = |pt: f32| (pt * 20.0).round() as i32;
        assert_eq!((twips(page.body.0), twips(page.body.1)), (top, bottom));
        assert_eq!(twips(page.header_bottom), header);
    }
}
