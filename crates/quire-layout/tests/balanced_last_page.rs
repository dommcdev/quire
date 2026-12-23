//! Columns before a continuous section break: those of the section's last page are balanced, also
//! after full pages and with a float above its anchor there. Counts of lines measured in Word.
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

fn para(text: &str) -> Paragraph {
    let mut p = Paragraph::new(text, Arc::default());
    p.props.line = Some(LineSpacing::Exact(300)); // 15pt
    p.props.space_after = Some(0);
    p.props.widow_control = Some(false);
    p
}

/// A top-and-bottom shape 100pt wide and `h` tall, `y` below the top margin.
fn with_shape(mut p: Paragraph, y: f32, h: f32) -> Paragraph {
    let anchor = Anchor { wrap: Wrap::TopBottom, rel_x: AnchorRel::Column, rel_y: AnchorRel::Margin, y: units::pt_to_emu(y), layout_in_cell: true, ..Default::default() };
    let shape = Drawing { cx: units::pt_to_emu(100.0), cy: units::pt_to_emu(h), anchor: Some(anchor), parts: Vec::new(), chart_data: None, pad: [0.0; 4], source_xml: "".into() };
    p.insert_object(0, Inline::Shape(Arc::new(shape)), &Arc::default());
    p
}

/// The lines in each column of 20 lines, page by page, with a line in one column after them.
fn lines(mut paras: Vec<Paragraph>, mode: u32) -> Vec<[usize; 2]> {
    let section = |columns| Section { page_w: 12240, page_h: 8000, margin_left: 1000, margin_right: 1000, margin_top: 1000, margin_bottom: 1000, columns, column_space: 400, start: SectionStart::Continuous, ..Default::default() };
    let n = paras.len();
    let mut mark = para("");
    mark.section = Some(Arc::new(section(2)));
    paras.extend([mark, para("Next")]);
    let mut d = Document { body: paras.into_iter().map(Block::para).collect(), ..Default::default() };
    d.final_section = Arc::new(section(1));
    Arc::make_mut(&mut d.settings).compat_mode = mode as _;
    let l = Engine::new().layout(&d);
    l.pages
        .iter()
        .map(|p| {
            let mut c = [0; 2];
            for i in &p.items {
                if let Item::Para(p) = i
                    && (p.path[0] as usize) < n
                {
                    c[usize::from(p.x > 300.0)] += p.lines.len();
                }
            }
            c
        })
        .collect()
}

fn texts(n: usize) -> Vec<Paragraph> {
    (0..n).map(|i| para(&format!("p{i}"))).collect()
}

#[test]
fn the_last_page_after_full_columns_is_balanced() {
    for mode in [14, 15] {
        let mut paras = texts(60);
        paras[30].props.page_break_before = Some(true);
        assert_eq!(lines(paras, mode), [[20, 10], [15, 15]], "mode {mode}");
    }
}

#[test]
fn balanced_columns_go_around_a_float_above_its_anchor() {
    for mode in [14, 15] {
        let mut paras = texts(26);
        paras[5] = with_shape(paras[5].clone(), 30.0, 50.0);
        assert_eq!(lines(paras, mode), [[11, 15]], "mode {mode}");
    }
}

#[test]
fn columns_an_anchor_leaves_are_balanced_before_word_2013() {
    for (mode, first) in [(14, [17, 17]), (15, [20, 14])] {
        let mut paras = texts(60);
        paras[34] = with_shape(paras[34].clone(), 0.0, 150.0);
        assert_eq!(lines(paras, mode), [first, [8, 18]], "mode {mode}");
    }
}
