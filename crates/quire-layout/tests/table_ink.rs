use std::sync::Arc;

use quire_layout::print::{CutJoin, Junction, Rule, RuleGrid};
use quire_layout::{Engine, Item};
use quire_model::*;
use quire_place::pdf::Page;

#[test]
fn single_borders_on_letter() {
    // Word 16.0.20729, mode 15, 600 dpi. Two 2400-twip columns, 1440-twip
    // margins, sz=4, 300-twip lines. PDF `re` operands in drawing order.
    let page = Page::new(12240.0, 15840.0);
    let mut rects = Vec::new();
    let mut draw = |rule: Rule, x, w, h| {
        rule.bars(x, 72.0, w, h, Rgb::BLACK, |bar| {
            rects.push(page.bar_f32(bar.edges))
        });
    };
    draw(
        Rule::Join {
            columns: RuleGrid {
                offset: 0.25,
                float: None,
                absolute: false,
                nested: false,
            },
            duplicate: true,
            junction: 0.5,
            split: false,
            tiled: false,
        },
        72.0,
        0.5,
        0.5,
    );
    draw(
        Rule::Across {
            columns: RuleGrid {
                offset: 0.25,
                float: None,
                absolute: false,
                nested: false,
            },
            left: 0.5,
            right: 0.5,
            bottom: false,
            open_left: false,
            junction_left: Junction::None,
            top_corners: [false; 2],
            cut_joins: [CutJoin::None; 2],
        },
        72.25,
        120.0,
        0.5,
    );
    draw(
        Rule::Join {
            columns: RuleGrid {
                offset: 120.25,
                float: None,
                absolute: false,
                nested: false,
            },
            duplicate: false,
            junction: 0.5,
            split: true,
            tiled: false,
        },
        192.0,
        0.5,
        0.5,
    );
    draw(
        Rule::Down {
            columns: RuleGrid {
                offset: 0.25,
                float: None,
                absolute: false,
                nested: false,
            },
            top: 0.5,
            bottom: 0.0,
            corner: true,
            junction: 0.0,
        },
        72.0,
        0.5,
        15.5,
    );
    assert_eq!(
        rects,
        [
            [72.024, 719.52, 0.48, 0.48],
            [72.024, 719.52, 0.48, 0.48],
            [72.504, 719.52, 119.54, 0.48],
            [192.05, 719.52, 0.48, 0.48],
            [72.024, 704.5, 0.48, 15.024],
        ]
    );
}

#[test]
fn floating_table_snaps_anchor_before_columns() {
    // Word strip-grid-007/-008: moving the page anchor from 2179 to 2180
    // twips shifts all three borders by one dot.
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    Arc::make_mut(&mut doc.final_section).margin_left = 1417;
    let mut table = Table::new(1, 2, 6041, Arc::default());
    table.grid = vec![3020, 3021];
    table.props.fixed_layout = true;
    table.props.width = TblWidth {
        w: 6041,
        kind: WidthType::Dxa,
    };
    table.props.float = Some(TableFloat {
        x: 2179,
        y: 2000,
        x_align: None,
        y_align: None,
        h_anchor: AnchorRel::Page,
        v_anchor: AnchorRel::Page,
        dist: [0; 4],
    });
    table.rows[0].props.height = Some((400, HeightRule::Exact));
    for (anchor, x, expected) in [
        (AnchorRel::Page, 2179, [907, 2165, 3424]),
        (AnchorRel::Page, 2180, [908, 2166, 3425]),
        // Word strip-grid-017/-018: the margin and tblpX snap separately.
        (AnchorRel::Margin, 2177, [1497, 2755, 4014]),
        (AnchorRel::Margin, 2178, [1498, 2756, 4015]),
    ] {
        let float = table.props.float.as_mut().unwrap();
        float.x = x;
        float.h_anchor = anchor;
        doc.body = vec![Block::Table(Arc::new(table.clone()))];
        let layout = Engine::new().layout(&doc);
        let mut strips = Vec::new();
        for it in &layout.pages[0].items {
            if let Item::Line {
                x,
                y,
                w,
                h,
                style: rule @ Rule::Down { .. },
                color,
                ..
            } = it
            {
                rule.bars(*x, *y, *w, *h, *color, |bar| {
                    if bar.edges[3] - bar.edges[2] > 50 {
                        strips.push(bar.edges[0]);
                    }
                });
            }
        }
        strips.sort_unstable();
        assert_eq!(strips, expected);
    }
}

#[test]
fn bottom_rule_reaches_left_without_a_side() {
    // Word open-bottom-012/-016: no side extends the bottom to dot 623;
    // explicit nil stops it at the column edge (629).
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 11;
    Arc::make_mut(&mut doc.final_section).margin_left = 1440;
    let mut table = Table::new(2, 1, 2431, Arc::default());
    table.props.width = TblWidth {
        w: 2431,
        kind: WidthType::Dxa,
    };
    table.props.fixed_layout = true;
    table.props.indent = Some(70);
    table.props.cell_margins.left = Some(0);
    for row in &mut table.rows {
        row.props.height = Some((601, HeightRule::Exact));
    }
    for (left, expected) in [(None, 623), (Some(Border::NIL), 629)] {
        table.props.borders = Some(Borders {
            top: Some(Border::single(4, Rgb(0x00AA00))),
            between: Some(Border::single(4, Rgb(0xAA0000))),
            bottom: Some(Border::single(4, Rgb(0xAA00AA))),
            left,
            ..Default::default()
        });
        doc.body = vec![Block::Table(Arc::new(table.clone()))];
        let layout = Engine::new().layout(&doc);
        let mut starts = Vec::new();
        for item in &layout.pages[0].items {
            if let Item::Line {
                x,
                y,
                w,
                h,
                color,
                style: rule @ Rule::Across { bottom: true, .. },
                ..
            } = item
            {
                rule.bars(*x, *y, *w, *h, *color, |bar| starts.push(bar.edges[0]));
            }
        }
        assert_eq!(starts, [expected]);
    }
}

#[test]
fn unequal_single_strokes_use_horizontal_ink_at_top_corners() {
    // Word ordinary-joins-020/-026. The blue sides start below the red
    // corners. A 12-dot stroke reserves 13 dots and prints its left piece separately.
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 14;
    Arc::make_mut(&mut doc.final_section).margin_top = 1440;
    Arc::make_mut(&mut doc.final_section).margin_left = 1440;
    let mut table = Table::new(1, 1, 2400, Arc::default());
    table.props.fixed_layout = true;
    table.props.indent = Some(70);
    table.props.cell_margins.left = Some(0);
    table.props.cell_margins.right = Some(0);
    table.rows[0].props.height = Some((302, HeightRule::Exact));
    let red = Rgb(0xFF0000);
    let blue = Rgb(0x0000FF);
    let sources: &[(u8, &[[i32; 4]])] = &[
        (9, &[[625, 1625, 600, 609], [1625, 1629, 600, 609]]),
        (
            12,
            &[
                [625, 629, 600, 612],
                [629, 1625, 600, 612],
                [1625, 1629, 600, 612],
            ],
        ),
    ];
    for &(size, expected) in sources {
        table.props.borders = Some(Borders {
            top: Some(Border::single(size.into(), red)),
            bottom: Some(Border::single(4, red)),
            left: Some(Border::single(4, blue)),
            right: Some(Border::single(4, blue)),
            ..Default::default()
        });
        doc.body = vec![Block::Table(Arc::new(table.clone()))];
        let layout = Engine::new().layout(&doc);
        let mut corners = Vec::new();
        for it in &layout.pages[0].items {
            if let Item::Line {
                x,
                y,
                w,
                h,
                style: rule @ (Rule::Across { .. } | Rule::Join { .. }),
                color,
                ..
            } = it
            {
                rule.bars(*x, *y, *w, *h, *color, |bar| {
                    if bar.edges[2] == 600 {
                        assert_eq!(bar.color, red);
                        corners.push(bar.edges);
                    }
                });
            }
        }
        assert_eq!(corners, expected);
    }
}

#[test]
fn continued_cell_joins_the_neighbours_top_stroke() {
    // Word merged-joins-same-096: the horizontal stroke ends at the side
    // strip's near edge, then the four-dot junction prints separately.
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let mut table = Table::new(2, 2, 4800, Arc::default());
    table.props.fixed_layout = true;
    table.props.width = TblWidth {
        w: 4800,
        kind: WidthType::Dxa,
    };
    table.props.borders = None;
    let red = Rgb(0xBB0000);
    for row in &mut table.rows {
        row.props.height = Some((254, HeightRule::Exact));
        row.cells[1].props.borders.left = Some(Border::single(4, red));
    }
    table.rows[0].cells[1].props.v_merge = VMerge::Restart;
    table.rows[1].cells[1].props.v_merge = VMerge::Continue;
    table.rows[1].cells[0].props.borders.top = Some(Border::single(4, red));
    doc.body = vec![Block::Table(Arc::new(table))];
    let layout = Engine::new().layout(&doc);
    let mut row_top = Vec::new();
    for it in &layout.pages[0].items {
        if let Item::Line {
            x,
            y,
            w,
            h,
            style: rule @ (Rule::Across { .. } | Rule::Join { .. }),
            color,
            ..
        } = it
        {
            rule.bars(*x, *y, *w, *h, *color, |bar| {
                let [l, r, t, b] = bar.edges;
                row_top.push([l, r, b - t]);
            });
        }
    }
    assert_eq!(row_top, [[600, 1598, 4], [1598, 1602, 4]]);
}

#[test]
fn cut_table_restarts_with_joined_corners() {
    // Word page-cut-15-between-4-4-2, page 2. The opening border
    // covers the inner seam once and the two outside corners twice.
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    let section = Arc::make_mut(&mut doc.final_section);
    section.margin_top = 1417;
    section.margin_bottom = 12430;
    let mut table = Table::new(4, 2, 6000, Arc::default());
    table.grid = vec![3000, 3000];
    table.props.fixed_layout = true;
    table.props.width = TblWidth {
        w: 6000,
        kind: WidthType::Dxa,
    };
    let red = Rgb(0xAA0000);
    let blue = Rgb(0x0000AA);
    let side = Some(Border::single(4, blue));
    let across = Some(Border::single(4, red));
    table.props.borders = Some(Borders {
        top: across,
        bottom: across,
        left: side,
        right: side,
        between: Some(Border::single(8, Rgb(0x00AA00))),
        inside_v: side,
        ..Default::default()
    });
    for row in &mut table.rows {
        row.props.height = Some((801, HeightRule::Exact));
    }
    doc.body = vec![Block::Table(Arc::new(table))];
    let layout = Engine::new().layout(&doc);
    let mut opening = Vec::new();
    for it in &layout.pages[1].items {
        if let Item::Line {
            x,
            y,
            w,
            h,
            style: rule @ Rule::Across { .. },
            color,
            ..
        } = it
        {
            rule.bars(*x, *y, *w, *h, *color, |bar| {
                if bar.edges[2] == 590 {
                    opening.push((bar.edges, bar.color));
                }
            });
        }
    }
    assert_eq!(
        opening,
        [
            ([600, 604, 590, 594], blue),
            ([600, 604, 590, 594], red),
            ([604, 1850, 590, 594], red),
            ([1850, 1854, 590, 594], red),
            ([1854, 3100, 590, 594], red),
            ([3100, 3104, 590, 594], blue),
            ([3100, 3104, 590, 594], red),
        ]
    );
}

#[test]
fn side_stroke_meets_the_closing_bar() {
    // Word's closing junctions in Cool16066 and tdf58944: the row bottom
    // falls at 2858.4 dots, the side stroke ends at dot 2858 and the
    // closing bar (sz=4) starts at dot 2859, and the side stroke runs
    // down that one dot to meet it.
    let mut rects = Vec::new();
    Rule::Meet {
        columns: RuleGrid {
            offset: 0.25,
            float: None,
            absolute: false,
            nested: false,
        },
    }
    .bars(72.0, 343.008, 0.5, 0.5, Rgb::BLACK, |bar| rects.push(bar.edges));
    assert_eq!(rects, [[600, 604, 2858, 2859]]);
}

#[test]
fn solid_cell_fill_and_line_background() {
    // Word 16.0.20729, g-3 and cell-fill-g3. Word paints the cell and the area
    // behind the line separately in all three modes, excluding the borders.
    let mut doc = Document::default();
    let mut table = Table::new(3, 2, 4800, Arc::default());
    table.props.fixed_layout = true;
    table.props.width = TblWidth {
        w: 4800,
        kind: WidthType::Dxa,
    };
    table.props.cell_margins = Margins {
        top: Some(0),
        bottom: Some(0),
        left: Some(108),
        right: Some(108),
    };
    let border = Some(Border {
        style: BorderStyle::Single,
        size: 4,
        space: 0,
        color: Color::Rgb(Rgb(0x113355)),
    });
    table.props.borders = Some(Borders {
        left: border,
        top: border,
        right: border,
        bottom: border,
        between: border,
        inside_v: border,
        ..Default::default()
    });
    for row in &mut table.rows {
        for cell in &mut row.cells {
            let mut para = Paragraph::new("A0000", Arc::default());
            para.props.line = Some(LineSpacing::Exact(300));
            para.props.space_before = Some(0);
            para.props.space_after = Some(0);
            cell.blocks = vec![Block::para(para)];
            cell.props.shading = Some(Some(Rgb(0xBBFFDD)));
        }
    }
    doc.body = vec![Block::Table(Arc::new(table))];
    let page = Page::new(12240.0, 15840.0);
    let legacy = [
        [66.864, 704.5, 119.52, 15.024],
        [72.024, 704.5, 109.2, 15.024],
    ];
    let modern = [
        [72.504, 704.5, 119.54, 15.024],
        [77.664, 704.5, 109.2, 15.024],
    ];
    for (mode, expected) in [(11, legacy), (14, legacy), (15, modern)] {
        Arc::make_mut(&mut doc.settings).compat_mode = mode;
        let layout = Engine::new().layout(&doc);
        let mut rects = Vec::new();
        let (x, y, w, h, color, shade) = layout.pages[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Rect {
                    x,
                    y,
                    w,
                    h,
                    color,
                    cell: Some(cell),
                    ..
                } => Some((x, y, w, h, color, cell)),
                _ => None,
            })
            .unwrap();
        shade.bars(*x, *y, *w, *h, *color, |bar| {
            rects.push(page.bar_f32(bar.edges))
        });
        assert_eq!(rects, expected, "mode {mode}");
    }
}

#[test]
fn shared_border_compares_size_times_style_weight() {
    // rank-13/14 and rank-31/32: these are the two sides of the measured
    // ties against a size-4 dotDash and triple in Word 16.0.20729.
    let red = Rgb(0xFF0000);
    let blue = Rgb(0x0000FF);
    let mut engine = Engine::new();
    for (style, tie) in [
        (BorderStyle::Other("dotDash"), 32),
        (BorderStyle::Other("triple"), 40),
    ] {
        for (size, winner) in [(tie, blue), (tie + 1, red)] {
            let mut doc = Document::default();
            Arc::make_mut(&mut doc.settings).compat_mode = 15;
            let mut table = Table::new(2, 1, 2400, Arc::default());
            table.props.borders = None;
            table.rows[0].cells[0].props.borders.bottom = Some(Border::single(size, red));
            table.rows[1].cells[0].props.borders.top = Some(Border {
                style,
                ..Border::single(4, blue)
            });
            doc.body = vec![Block::Table(Arc::new(table))];
            let layout = engine.layout(&doc);
            let colors: Vec<_> = layout.pages[0]
                .items
                .iter()
                .filter_map(|it| match it {
                    Item::Line { color, .. } => Some(*color),
                    _ => None,
                })
                .collect();
            assert!(!colors.is_empty());
            assert!(
                colors.iter().all(|&color| color == winner),
                "{style:?} {size}: {colors:?}"
            );
        }
    }
}

#[test]
fn isolated_triple_border_draws_three_stripes() {
    // Word 16.0.20729, stripes-27/28: the shared size-4 triple is
    // painted top-to-bottom horizontally, right-to-left vertically.
    let page = Page::new(12240.0, 15840.0);
    let rects = |horizontal, x, y, w, h, offset| {
        let mut result = Vec::new();
        Rule::Bands {
            offset,
            stroke: 4,
            count: 3,
            horizontal,
        }
        .bars(x, y, w, h, Rgb::BLACK, |b| {
            result.push(page.bar_f32(b.edges))
        });
        result
    };
    assert_eq!(
        rects(true, 72.0, 87.0, 120.0, 2.5, 0.0),
        [
            [72.024, 704.5, 120.02, 0.48],
            [72.024, 703.54, 120.02, 0.48],
            [72.024, 702.58, 120.02, 0.48],
        ]
    );
    assert_eq!(
        rects(false, 190.75, 72.0, 2.5, 15.0, 120.0),
        [
            [192.77, 704.98, 0.48, 15.024],
            [191.81, 704.98, 0.48, 15.024],
            [190.85, 704.98, 0.48, 15.024],
        ]
    );
}

#[test]
fn odd_horizontal_border_reserves_whole_twips_in_row_height() {
    // Word 16.0.20729, p10302-0: sz=3 reserves seven twips per horizontal
    // border. The half twip would move row 3 and the following paragraph.
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    Arc::make_mut(&mut doc.final_section).margin_top = 1456;
    let mut table = Table::new(3, 2, 4720, Arc::default());
    table.props.fixed_layout = true;
    table.props.cell_margins.left = Some(108);
    table.props.cell_margins.right = Some(108);
    let mut borders = table.props.borders.unwrap();
    let border = Some(Border::single(3, Rgb(0x113355)));
    borders.top = border;
    borders.bottom = border;
    borders.between = border;
    table.props.borders = Some(borders);
    let style = Arc::new(CharProps {
        fonts: Fonts::all("Arial"),
        size: Some(20),
        ..Default::default()
    });
    let paragraph = |text, height| {
        let mut p = Paragraph::new(text, style.clone());
        p.props.line = Some(LineSpacing::Exact(height));
        p.props.space_before = Some(0);
        p.props.space_after = Some(0);
        Block::para(p)
    };
    for row in &mut table.rows {
        row.cells[0].blocks = vec![paragraph("A0000", 356)];
        row.cells[1].blocks = vec![paragraph("B0000", 356)];
    }
    doc.body = vec![Block::Table(Arc::new(table)), paragraph("Z0", 300)];
    let layout = Engine::new().layout(&doc);
    let baselines: Vec<_> = layout.pages[0]
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Para(p) if p.path.len() == 1 || p.path[2] == 0 => {
                Some(quire_place::dots(quire_place::from_points(p.baseline(0))))
            }
            _ => None,
        })
        .collect();
    assert_eq!(baselines, [729, 880, 1031, 1163]);
}

#[test]
fn junction_square_where_the_vertical_below_is_missing() {
    // Word prints a junction square in the horizontal strip at every equal
    // single vertical that meets it, even where a merged cell below has no
    // vertical of its own (`41de24930213`, `bf14c9b05261`, `b37d9a4ee66c`:
    // the vertical and its square are one run, 0.48 pt longer than the row).
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    Arc::make_mut(&mut doc.final_section).margin_top = 1440;
    Arc::make_mut(&mut doc.final_section).margin_left = 1440;
    let mut table = Table::new(2, 2, 4800, Arc::default());
    table.props.fixed_layout = true;
    table.props.width = TblWidth { w: 4800, kind: WidthType::Dxa };
    for row in &mut table.rows {
        row.props.height = Some((600, HeightRule::Exact));
    }
    table.rows[1].cells.truncate(1);
    table.rows[1].cells[0].props.grid_span = 2;
    doc.body = vec![Block::Table(Arc::new(table.clone()))];
    let layout = Engine::new().layout(&doc);
    let mut squares = Vec::new();
    for it in &layout.pages[0].items {
        if let Item::Line { x, y, w, h, style: rule @ (Rule::Join { .. } | Rule::Across { .. }), color, .. } = it {
            rule.bars(*x, *y, *w, *h, *color, |bar| {
                if bar.edges[3] - bar.edges[2] == 4 && bar.edges[1] - bar.edges[0] == 4 {
                    squares.push(bar.edges);
                }
            });
        }
    }
    // The inside boundary of the first row gets its square in the strip
    // below it, where the vertical above stands (dots 1600..1604
    // across), as the outside ones do, and only once.
    assert_eq!(squares.iter().filter(|e| **e == [1600, 1604, 850, 854]).count(), 1, "{squares:?}");

}
#[test]
fn junction_squares_centred_at_boundary_and_bottom_offset() {
    // Measured in Word (junction probes, boundary at dot 1600, sz=4):
    // insideH with no vertical touching: square starts at the boundary.
    // A cell's own top border with a vertical above: centred square where
    // the vertical stands, then the cell's own square, then the bar.
    // A bottom piece with no left side given begins six dots early.
    // A bar that simply starts has no square.
    let b = Border::single(4, Rgb::BLACK);
    let strip = |table: Table, y: i32| {
        let mut doc = Document::default();
        Arc::make_mut(&mut doc.settings).compat_mode = 15;
        Arc::make_mut(&mut doc.final_section).margin_top = 1440;
        Arc::make_mut(&mut doc.final_section).margin_left = 1440;
        doc.body = vec![Block::Table(Arc::new(table))];
        let layout = Engine::new().layout(&doc);
        let mut bars = Vec::new();
        for it in &layout.pages[0].items {
            if let Item::Line { x, y: iy, w, h, style: rule, color, .. } = it {
                rule.bars(*x, *iy, *w, *h, *color, |bar| {
                    if bar.edges[2] == y && bar.edges[3] - bar.edges[2] == 4 {
                        bars.push([bar.edges[0], bar.edges[1]]);
                    }
                });
            }
        }
        bars.sort();
        bars.dedup();
        bars
    };
    let table = |borders: Borders| {
        let mut table = Table::new(2, 2, 4800, Arc::default());
        table.props.fixed_layout = true;
        table.props.width = TblWidth { w: 4800, kind: WidthType::Dxa };
        table.props.borders = Some(borders);
        for row in &mut table.rows {
            row.props.height = Some((600, HeightRule::Exact));
        }
        table
    };
    // InsideH only: left bar, square at the boundary, bar.
    let t = table(Borders { between: Some(b), ..Default::default() });
    assert_eq!(strip(t, 850), [[600, 1600], [1600, 1604], [1604, 2600]]);
    // Cell-owned top borders below a vertical: centred square, own square, bar.
    let mut t = table(Borders::default());
    t.rows[0].cells[0].props.borders.right = Some(b);
    t.rows[0].cells[1].props.borders.left = Some(b);
    t.rows[1].cells[0].props.borders.top = Some(b);
    t.rows[1].cells[1].props.borders.top = Some(b);
    assert_eq!(strip(t, 850), [[600, 1598], [1598, 1602], [1602, 1606], [1606, 2600]]);
    // Bottom borders, no left side given: six dots early.
    let mut t = table(Borders::default());
    t.rows[1].cells[0].props.borders.bottom = Some(b);
    t.rows[1].cells[1].props.borders.bottom = Some(b);
    assert_eq!(strip(t, 1100), [[594, 1600], [1594, 1598], [1598, 2600]]);
    // A bottom bar that simply starts: one bar from six dots early, no square.
    let mut t = table(Borders::default());
    t.rows[1].cells[1].props.borders.bottom = Some(b);
    assert_eq!(strip(t, 1100), [[1594, 2600]]);
}

#[test]
fn vertical_starts_in_the_whole_strip_and_its_square_is_painted_again_where_the_bar_ends() {
    // Word random tables `jq15nil2` and `jq15thick6` (mode 15): where a
    // cell's top is `nil`, the verticals beside it still split off their
    // square in the top strip and that square is painted twice; a
    // size-18 bar makes the strip between rows 19 dots high and every
    // vertical's main piece starts below the whole strip.
    let b = Border::single(4, Rgb::BLACK);
    let mut doc = Document::default();
    Arc::make_mut(&mut doc.settings).compat_mode = 15;
    Arc::make_mut(&mut doc.final_section).margin_top = 1440;
    Arc::make_mut(&mut doc.final_section).margin_left = 1440;
    let mut table = Table::new(2, 3, 7200, Arc::default());
    table.grid = vec![2400, 2400, 2400];
    table.props.fixed_layout = true;
    table.props.width = TblWidth { w: 7200, kind: WidthType::Dxa };
    table.props.borders = Some(Borders {
        top: Some(b), left: Some(b), bottom: Some(b), right: Some(b),
        between: Some(b), inside_v: Some(b), ..Default::default()
    });
    table.rows[0].cells[1].props.borders.top = Some(Border::NIL);
    table.rows[0].cells[1].props.borders.bottom = Some(Border::single(18, Rgb::BLACK));
    for row in &mut table.rows {
        row.props.height = Some((600, HeightRule::Exact));
    }
    doc.body = vec![Block::Table(Arc::new(table))];
    let layout = Engine::new().layout(&doc);
    let mut bars = Vec::new();
    for it in &layout.pages[0].items {
        if let Item::Line { x, y, w, h, style: rule, color, .. } = it {
            rule.bars(*x, *y, *w, *h, *color, |bar| bars.push(bar.edges));
        }
    }
    // Top strip squares at the middle cell's boundaries, twice each.
    for x in [1600, 2600] {
        assert_eq!(bars.iter().filter(|e| **e == [x, x + 4, 600, 604]).count(), 2, "{bars:?}");
    }
    // The strip between the rows is 19 dots: no vertical main piece
    // starts inside it (the first row's bottom is at dot 850, so the
    // second row's mains start at 869).
    assert!(bars.iter().any(|e| e[0] == 600 && e[2] == 869), "{bars:?}");
    assert!(!bars.iter().any(|e| e[0] == 600 && e[2] > 850 && e[2] < 869 && e[3] - e[2] > 19), "{bars:?}");
}

#[test]
fn nested_anchor_rounds_to_the_even_dot_from_halfway() {
    // A nested table's anchor at 1530 twips is 637.5 dots and Word
    // rounds it up to the even dot (`1d566de30c17`); at 1542 twips it
    // is 642.5 dots and rounds down to the even dot
    // (`lrnested15n11`).
    let mut rects = Vec::new();
    for x in [76.5, 77.1] {
        Rule::Down {
            columns: RuleGrid { offset: 0.25, float: None, absolute: false, nested: true },
            top: 0.5,
            bottom: 0.0,
            corner: false,
            junction: 0.0,
        }
        .bars(x, 72.0, 0.5, 15.5, Rgb::BLACK, |bar| rects.push(bar.edges));
    }
    assert_eq!(rects[0][0], 636);
    assert_eq!(rects[2][0], 640);
}
