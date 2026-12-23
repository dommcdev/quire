//! The text of a chain of linked text boxes runs from each one on into the next, a line only going
//! in one where it fits whole; text past the bottom of a box without a next one is cut off there.
//! Measured in Word with 40pt high boxes and 12pt lines.

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// A 80pt wide box: name, the next one's name, height, anchoring, and its paragraphs.
type Box<'a> = (&'a str, &'a str, f32, VAlign, &'a [&'a str]);

/// The lines in each box, with how far down it they start (whole points), and whether it cuts them off.
fn lines(boxes: &[Box]) -> Vec<(Vec<(i32, String)>, bool)> {
    configured_lines(boxes, |_, _| {})
}

fn configured_lines(
    boxes: &[Box],
    configure: impl Fn(usize, &mut ShapePart),
) -> Vec<(Vec<(i32, String)>, bool)> {
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    st.default_chars.size = Some(20);
    st.default_para = ParaProps {
        space_before: Some(0),
        space_after: Some(0),
        line: Some(LineSpacing::Exact(240)),
        ..Default::default()
    };
    d.styles_changed();
    let mut p = Paragraph::new("", Arc::default());
    for (i, (id, next, h, v_align, text)) in boxes.iter().enumerate() {
        let mut part = ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: 0.0,
            flip_h: false,
            flip_v: false,
            geom: Geom::Preset("rect".into(), Vec::new()),
            fill: None,
            line: None,
            line_w: 0.0,
            image: None,
            text: text
                .iter()
                .map(|t| Block::para(Paragraph::new(*t, Arc::default())))
                .collect(),
            insets: [0.0; 4],
            v_align: *v_align,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: ShapeEffects {
                link: Some(Arc::new(TextLink {
                    id: (*id).into(),
                    next: (*next).into(),
                })),
                ..Default::default()
            },
        };
        configure(i, &mut part);
        let anchor = Anchor {
            wrap: Wrap::None,
            x: 0,
            y: i as i64 * 100 * 12_700,
            rel_x: AnchorRel::Column,
            rel_y: AnchorRel::Paragraph,
            ..Default::default()
        };
        let shape = Drawing {
            cx: 80 * 12_700,
            cy: (h * 12_700.0) as i64,
            anchor: Some(anchor),
            parts: vec![part],
            chart_data: None,
            pad: [0.0; 4],
            source_xml: "".into(),
        };
        p.insert_object(i * 3, Inline::Shape(Arc::new(shape)), &Arc::default());
    }
    d.body = vec![Block::para(p)];
    let l = Engine::new().layout(&d);
    let shapes = l.pages[0].items.iter().filter_map(|i| {
        if let Item::Shape { y, text, .. } = i {
            Some((*y, text))
        } else {
            None
        }
    });
    let line = |top: f32, p: &ParaPlace| {
        let lines = p.lines.clone().map(|i| i as usize);
        lines
            .map(|i| {
                (
                    (p.line_top(i) - top).round() as i32,
                    p.layout.shaped.text[p.layout.lines[i].bytes.start as usize
                        ..p.layout.lines[i].bytes.end as usize]
                        .trim()
                        .to_string(),
                )
            })
            .collect::<Vec<_>>()
    };
    shapes
        .map(|(top, text)| {
            let items = text.iter().flat_map(|t| &t.items);
            (
                items
                    .filter_map(|i| {
                        if let Item::Para(p) = i {
                            Some(line(top, p))
                        } else {
                            None
                        }
                    })
                    .flatten()
                    .collect(),
                text.iter().any(|t| t.bottom.is_some()),
            )
        })
        .collect()
}

fn at(l: &[(i32, &str)]) -> Vec<(i32, String)> {
    l.iter().map(|(y, t)| (*y, t.to_string())).collect()
}

const TOP: VAlign = VAlign::Top;

#[test]
fn text_runs_from_box_to_box() {
    let text = &["1", "2", "3", "4", "5", "6", "7", "8"];
    let got = lines(&[
        ("a", "b", 40.0, VAlign::Bottom, text),
        ("b", "c", 30.0, TOP, &[]),
        ("c", "", 60.0, TOP, &[]),
    ]);
    assert_eq!(got[0], (at(&[(4, "1"), (16, "2"), (28, "3")]), false));
    assert_eq!(got[1], (at(&[(0, "4"), (12, "5")]), false));
    assert_eq!(got[2], (at(&[(0, "6"), (12, "7"), (24, "8")]), false));
}

#[test]
fn a_box_takes_a_line_too_tall_for_it() {
    let got = lines(&[("a", "b", 8.0, TOP, &["1", "2"]), ("b", "", 40.0, TOP, &[])]);
    assert_eq!((&got[0].0, &got[1].0), (&at(&[(0, "1")]), &at(&[(0, "2")])));
}

#[test]
fn shading_does_not_displace_a_too_tall_first_line() {
    let got = configured_lines(
        &[("a", "b", 8.0, TOP, &["1", "2"]), ("b", "", 40.0, TOP, &[])],
        |_, part| {
            if let Some(Block::Para(p)) = part.text.first_mut() {
                Arc::make_mut(p).props.shading = Some(Some(Rgb(0x00ff00)));
            }
        },
    );
    assert_eq!((&got[0].0, &got[1].0), (&at(&[(0, "1")]), &at(&[(0, "2")])));
}

#[test]
fn unwrapped_text_is_not_repeated_in_the_next_box() {
    let long = "these words together are much wider than eighty points";
    let got = configured_lines(
        &[
            ("a", "b", 15.0, TOP, &[long, "end"]),
            ("b", "", 40.0, TOP, &[]),
        ],
        |i, part| part.no_wrap = i == 0,
    );
    assert_eq!(
        (&got[0].0, &got[1].0),
        (&at(&[(0, long)]), &at(&[(0, "end")]))
    );
}

#[test]
fn turned_box_continues_after_its_last_visible_line() {
    let got = configured_lines(
        &[
            ("a", "b", 15.0, TOP, &["1", "2", "3", "4", "5", "6", "7"]),
            ("b", "", 40.0, TOP, &[]),
        ],
        |i, part| {
            if i == 0 {
                part.text_rot = 90.0;
            }
        },
    );
    assert_eq!(got[1].0, at(&[(0, "7")]));
}

#[test]
fn own_texts_run_together_and_a_later_link_wins() {
    let got = lines(&[
        ("a", "b", 40.0, TOP, &["1", "2"]),
        ("b", "", 40.0, TOP, &["3", "4"]),
    ]);
    assert_eq!(
        (&got[0].0, &got[1].0),
        (&at(&[(0, "1"), (12, "23"), (24, "4")]), &at(&[]))
    );
    let long = &["1", "2", "3", "4", "5"];
    let got = lines(&[
        ("a", "c", 40.0, TOP, long),
        ("b", "c", 40.0, TOP, long),
        ("c", "", 40.0, TOP, &[]),
    ]);
    assert!(got[0].1, "cut off");
    assert_eq!(got[2].0, at(&[(0, "4"), (12, "5")]));
}

#[test]
fn only_text_past_the_bottom_is_cut_off() {
    assert!(!lines(&[("a", "a", 40.0, TOP, &["1", "2", "3"])])[0].1);
    assert!(lines(&[("a", "a", 40.0, TOP, &["1", "2", "3", "4"])])[0].1);
}
