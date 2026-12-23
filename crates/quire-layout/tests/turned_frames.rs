//! Text frames whose text is turned (`w:textDirection`), in the body and in headers: how high they
//! are and what's shaded. Measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// A frame 45pt wide and 90pt high (`rule`) with these paragraphs of 14pt lines, shaded blue.
fn frame(texts: &[&str], rule: &str, direction: &str, align: Align) -> Vec<Paragraph> {
    let para = |t: &&str| {
        let mut p = Paragraph::new(t, Arc::default());
        p.props.line = Some(LineSpacing::Exact(280));
        (p.props.space_before, p.props.space_after, p.props.align) = (Some(0), Some(0), Some(align));
        p.props.shading = Some(Some(Rgb(0x99CCFF)));
        p.props.extra = Some(format!(r#"<w:framePr w:w="900" w:h="1800" w:hRule="{rule}" w:wrap="around" w:vAnchor="page" w:hAnchor="page" w:x="2000" w:y="4000"/><w:textDirection w:val="{direction}"/>"#).into());
        p
    };
    texts.iter().map(para).collect()
}

fn layout(paras: Vec<Paragraph>, header: bool) -> DocLayout {
    let mut d = Document::default();
    let mut blocks: Vec<Block> = paras.into_iter().map(Block::para).collect();
    blocks.push(Block::para(Paragraph::new("", Arc::default())));
    if header {
        Arc::make_mut(&mut d.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks });
        Arc::make_mut(&mut d.final_section).headers = HfRefs { default: Some(0), ..Default::default() };
    } else {
        d.body = blocks;
    }
    Engine::new().layout(&d)
}

/// The turned box: its height, and the shaded parts of its text (from the line's start, across,
/// length along the line, and thickness).
fn shaded(l: &DocLayout) -> (f32, Vec<[f32; 4]>) {
    let (h, w, text) = l.pages[0].items.iter().chain(&l.pages[0].hf_items).find_map(|i| if let Item::Shape { w, h, text, .. } = i { Some((*h, *w, &text[0])) } else { None }).expect("no turned box");
    let (x0, y0) = (text.cx - h / 2.0, text.cy - w / 2.0);
    (h, text.items.iter().filter_map(|i| if let Item::Rect { x, y, w, h, .. } = i { Some([x - x0, y - y0, *w, *h]) } else { None }).collect())
}

#[test]
fn shading_of_text_running_up_starts_at_the_text() {
    for header in [false, true] {
        let (h, parts) = shaded(&layout(frame(&["", "Abc"], "exact", "btLr", Align::Center), header));
        assert!((h - 90.0).abs() < 0.1, "{h}");
        // The empty line from its middle, the text's from further back, and the last one on to the
        // frame's side.
        assert!((parts[0][0] - 45.0).abs() < 0.5 && (parts[0][0] + parts[0][2] - 90.0).abs() < 0.1, "{parts:?}");
        assert!(parts[1][0] < 40.0 && (parts[1][0] + parts[1][2] - 90.0).abs() < 0.1, "{parts:?}");
        assert!((parts[1][1] + parts[1][3] - 45.0).abs() < 0.1, "{parts:?}");
    }
    let (_, down) = shaded(&layout(frame(&["", "Abc"], "exact", "tbRl", Align::Center), false));
    assert!(down.iter().all(|p| p[0].abs() < 0.1 && (p[2] - 90.0).abs() < 0.1), "{down:?}");
}

#[test]
fn a_turned_frame_grows_as_if_its_text_were_level() {
    let height = |rule, n| shaded(&layout(frame(&vec!["x"; n], rule, "btLr", Align::Left), false)).0;
    assert!((height("exact", 8) - 90.0).abs() < 0.1);
    assert!((height("atLeast", 3) - 90.0).abs() < 0.1);
    assert!((height("atLeast", 8) - 8.0 * 14.0).abs() < 0.1);
}
