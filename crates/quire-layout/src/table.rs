//! Table layout: grid columns, cell content laid out unpaged, row heights, vertical merges,
//! shading and borders. Rows are returned separately so pagination can move them as units.

use quire_model::*;

use crate::flow::{layout_unpaged, offset};
use crate::{Engine, Item};

pub(crate) struct RowOut {
    pub height: f32,
    pub header: bool,
    /// Items relative to the table's left edge and the row's top.
    pub items: Vec<Item>,
}

pub(crate) struct TableOut {
    /// Offset of the table's left edge from the column.
    pub x: f32,
    /// Grid column edges from the table's left edge (points), and the scale from the model's
    /// grid widths to these.
    pub edges: Vec<f32>,
    pub scale: f32,
    pub rows: Vec<RowOut>,
}

fn rgb(c: Color) -> Rgb {
    match c {
        Color::Rgb(r) => r,
        Color::Auto => Rgb::BLACK,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_table(
    eng: &mut Engine,
    doc: &Document,
    t: &Table,
    story: Story,
    path: &Path,
    avail: f32,
    counter: &mut Counter,
    page_text: Option<(&str, &str)>,
) -> TableOut {
    let pt = units::twips_to_pt;
    let style = t
        .props
        .style
        .as_deref()
        .and_then(|s| doc.styles.get(s))
        .and_then(|s| s.table.clone());
    let borders = t
        .props
        .borders
        .or(style.as_ref().and_then(|s| s.borders))
        .unwrap_or_default();
    let margins = {
        let m = t.props.cell_margins;
        let sm = style.as_ref().map(|s| s.cell_margins).unwrap_or_default();
        (
            pt(m.top.or(sm.top).unwrap_or(0)),
            pt(m.left.or(sm.left).unwrap_or(108)),
            pt(m.bottom.or(sm.bottom).unwrap_or(0)),
            pt(m.right.or(sm.right).unwrap_or(108)),
        )
    };
    // Grid columns: from tblGrid, else from the first row's cell widths, else equal.
    let ncols = t
        .rows
        .iter()
        .map(|r| r.cells.iter().map(|c| c.span()).sum::<usize>())
        .max()
        .unwrap_or(1)
        .max(1);
    let mut grid: Vec<f32> = t.grid.iter().map(|&g| pt(g)).collect();
    if grid.len() != ncols || grid.iter().any(|&g| g <= 0.0) {
        let first: Vec<f32> = t
            .rows
            .first()
            .map(|r| r.cells.iter().map(|c| pt(c.props.width.w)).collect())
            .unwrap_or_default();
        if first.len() == ncols && first.iter().all(|&w| w > 0.0) {
            grid = first;
        } else {
            grid = vec![avail / ncols as f32; ncols];
        }
    }
    let total: f32 = grid.iter().sum();
    // Percentage-width tables take that share of the column.
    let target = match t.props.width.kind {
        WidthType::Pct if t.props.width.w > 0 => avail * (t.props.width.w as f32 / 5000.0),
        _ => total,
    };
    let scale = if target > avail + 0.5 {
        avail / target
    } else {
        1.0
    } * (target / total.max(1.0));
    for g in &mut grid {
        *g *= scale;
    }
    let width: f32 = grid.iter().sum();
    let mut col_x = vec![0.0f32; ncols + 1];
    for i in 0..ncols {
        col_x[i + 1] = col_x[i] + grid[i];
    }
    let x = match t.props.align {
        Some(Align::Center) => ((avail - width) / 2.0).max(0.0),
        Some(Align::Right) => (avail - width).max(0.0),
        _ => t.props.indent.map_or(0.0, pt),
    };

    struct CellOut {
        col: usize,
        span: usize,
        items: Vec<Item>,
        content_h: f32,
        v_merge: VMerge,
        v_align: VAlign,
        shading: Option<Rgb>,
        borders: Borders,
        mt: f32,
        mb: f32,
    }
    let mut rows: Vec<(Vec<CellOut>, f32)> = Vec::with_capacity(t.rows.len());
    for (ri, row) in t.rows.iter().enumerate() {
        let mut cells = Vec::new();
        let mut col = 0;
        let mut row_h: f32 = 0.0;
        for (ci, cell) in row.cells.iter().enumerate() {
            let span = cell.span().min(ncols.saturating_sub(col)).max(1);
            let cw = col_x[(col + span).min(ncols)] - col_x[col.min(ncols)];
            let cm = cell.props.margins;
            let (mt, ml, mb, mr) = (
                cm.top.map_or(margins.0, pt),
                cm.left.map_or(margins.1, pt),
                cm.bottom.map_or(margins.2, pt),
                cm.right.map_or(margins.3, pt),
            );
            let mut items = Vec::new();
            let mut content_h = 0.0;
            if cell.props.v_merge != VMerge::Continue {
                let mut prefix = path.clone();
                prefix.push(ri as u32);
                prefix.push(ci as u32);
                content_h = layout_unpaged(
                    eng,
                    doc,
                    &cell.blocks,
                    story,
                    &prefix,
                    (cw - ml - mr).max(4.0),
                    counter,
                    page_text,
                    None,
                    &mut items,
                );
                items = items
                    .iter()
                    .map(|it| offset(it, col_x[col] + ml, mt))
                    .collect();
                row_h = row_h.max(content_h + mt + mb);
            }
            cells.push(CellOut {
                col,
                span,
                items,
                content_h,
                v_merge: cell.props.v_merge,
                v_align: cell.props.v_align,
                shading: cell.props.shading,
                borders: cell.props.borders,
                mt,
                mb,
            });
            col += span;
        }
        if let Some((h, rule)) = row.props.height {
            let h = pt(h);
            row_h = match rule {
                HeightRule::Exact => h,
                _ => row_h.max(h),
            };
        }
        rows.push((cells, row_h.max(1.0)));
    }
    // Vertically merged cells: make the merged rows tall enough for the first cell's content.
    for ri in 0..rows.len() {
        for ci in 0..rows[ri].0.len() {
            if rows[ri].0[ci].v_merge != VMerge::Restart {
                continue;
            }
            let col = rows[ri].0[ci].col;
            let mut last = ri;
            while last + 1 < rows.len()
                && rows[last + 1]
                    .0
                    .iter()
                    .any(|c| c.col == col && c.v_merge == VMerge::Continue)
            {
                last += 1;
            }
            let c = &rows[ri].0[ci];
            let need = c.content_h + c.mt + c.mb;
            let have: f32 = rows[ri..=last].iter().map(|r| r.1).sum();
            if need > have {
                rows[last].1 += need - have;
            }
        }
    }
    let heights: Vec<f32> = rows.iter().map(|r| r.1).collect();
    let nrows = rows.len();
    let mut out = Vec::with_capacity(nrows);
    for (ri, (cells, row_h)) in rows.into_iter().enumerate() {
        let mut items = Vec::new();
        let mut lines = Vec::new();
        for c in &cells {
            // Height of the merged block this cell starts (for shading and vertical alignment).
            let mut span_h = row_h;
            if c.v_merge == VMerge::Restart {
                let mut k = ri + 1;
                while k < nrows
                    && t.rows[k]
                        .cells
                        .iter()
                        .scan(0usize, |acc, cc| {
                            let at = *acc;
                            *acc += cc.span();
                            Some((at, cc.props.v_merge))
                        })
                        .any(|(at, vm)| at == c.col && vm == VMerge::Continue)
                {
                    span_h += heights[k];
                    k += 1;
                }
            }
            let (x0, x1) = (col_x[c.col], col_x[(c.col + c.span).min(ncols)]);
            if c.v_merge != VMerge::Continue {
                if let Some(s) = c.shading.or(t.props.shading) {
                    items.push(Item::Rect {
                        x: x0,
                        y: 0.0,
                        w: x1 - x0,
                        h: span_h,
                        color: s,
                    });
                }
                let dy = match c.v_align {
                    VAlign::Top => 0.0,
                    VAlign::Center => ((span_h - c.content_h - c.mt - c.mb) / 2.0).max(0.0),
                    VAlign::Bottom => (span_h - c.content_h - c.mt - c.mb).max(0.0),
                };
                items.extend(c.items.iter().map(|it| offset(it, 0.0, dy)));
            }
            // Borders: each cell draws its top and left; the last row and column close the box.
            let top = if c.v_merge == VMerge::Continue {
                None
            } else {
                c.borders.top.or(if ri == 0 {
                    borders.top
                } else {
                    borders.between
                })
            };
            let left = c.borders.left.or(if c.col == 0 {
                borders.left
            } else {
                borders.inside_v
            });
            let is_last_col = c.col + c.span >= ncols;
            let right = c
                .borders
                .right
                .or(if is_last_col { borders.right } else { None });
            let next_continues = ri + 1 < nrows
                && t.rows[ri + 1]
                    .cells
                    .iter()
                    .scan(0usize, |acc, cc| {
                        let at = *acc;
                        *acc += cc.span();
                        Some((at, cc.props.v_merge))
                    })
                    .any(|(at, vm)| at == c.col && vm == VMerge::Continue);
            let bottom = if ri + 1 == nrows {
                c.borders.bottom.or(borders.bottom)
            } else if next_continues {
                None
            } else {
                c.borders.bottom
            };
            if let Some(b) = top.filter(|b| b.style != BorderStyle::None) {
                let w = b.width_pt();
                lines.push(Item::Line {
                    x: x0 - w / 2.0,
                    y: -w / 2.0,
                    w: x1 - x0 + w,
                    h: w,
                    color: rgb(b.color),
                    style: b.style,
                });
            }
            if let Some(b) = left.filter(|b| b.style != BorderStyle::None) {
                let w = b.width_pt();
                lines.push(Item::Line {
                    x: x0 - w / 2.0,
                    y: 0.0,
                    w,
                    h: row_h,
                    color: rgb(b.color),
                    style: b.style,
                });
            }
            if let Some(b) = right.filter(|b| b.style != BorderStyle::None) {
                let w = b.width_pt();
                lines.push(Item::Line {
                    x: x1 - w / 2.0,
                    y: 0.0,
                    w,
                    h: row_h,
                    color: rgb(b.color),
                    style: b.style,
                });
            }
            if let Some(b) = bottom.filter(|b| b.style != BorderStyle::None) {
                let w = b.width_pt();
                lines.push(Item::Line {
                    x: x0 - w / 2.0,
                    y: row_h - w / 2.0,
                    w: x1 - x0 + w,
                    h: w,
                    color: rgb(b.color),
                    style: b.style,
                });
            }
        }
        items.extend(lines);
        out.push(RowOut {
            height: row_h,
            header: t.rows[ri].props.header,
            items,
        });
    }
    TableOut { x, rows: out, edges: col_x, scale }
}
