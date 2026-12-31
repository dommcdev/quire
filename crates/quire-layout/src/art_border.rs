//! Page borders of repeated pictures (`w:val="starsShadowed"` and the like).

use std::sync::Arc;

use quire_model::*;

use crate::Item;

/// The filled paths of a balloon tile, 3096 units wide and high, with their colour and whether
/// they have an outline (from Word's own drawing of it).
const BALLOONS: [(u32, bool, &str); 8] = [
    (0x4040FFFF, true, "M 139 538 C 139 833 382 1073 682 1073 C 979 1073 1224 833 1224 538 C 1224 242 979 0 682 0 C 382 0 139 242 139 538 Z"),
    (0xFF40EFFF, true, "M 1027 830 C 1027 1094 1238 1308 1498 1308 C 1759 1308 1973 1094 1973 830 C 1973 569 1759 355 1498 355 C 1238 355 1027 569 1027 830 Z"),
    (0xFF8000FF, true, "M 180 1387 C 180 1666 386 1889 638 1889 C 890 1889 1097 1666 1097 1387 C 1097 1114 890 888 638 888 C 386 888 180 1114 180 1387 Z M 1016 1741 L 1048 1945 L 1108 1859 L 1228 1828 L 1076 1770 L 1016 1741 Z"),
    (0xFF40EFFF, true, "M 1751 1268 L 1751 1444 L 1840 1357 L 1902 1357 L 1751 1268 Z"),
    (0xC0C0FFFF, false, "M 602 233 L 787 324 L 833 418 L 833 463 L 1063 418 L 924 139 L 787 94 L 602 233 Z"),
    (0xFFC0FFFF, false, "M 1478 583 L 1646 667 L 1690 746 L 1690 787 L 1896 746 L 1771 504 L 1646 463 L 1478 583 Z"),
    (0xFFDFBFFF, false, "M 509 1092 L 674 1176 L 718 1255 L 718 1296 L 924 1255 L 802 1013 L 674 972 L 509 1092 Z"),
    (0x000000FF, true, "M 1163 1254 L 1254 1348 L 1254 1439 L 1669 1808 L 1856 1856 L 2041 2041 L 2317 2411 L 2226 3104 M 1808 1439 L 1902 1576 L 1948 1801 L 2041 1844 L 2087 2476 L 2272 2742 L 2596 3104 M 1115 1902 L 1254 1948 L 1348 2041 L 1624 2180 L 2087 2226 L 2596 2502 L 2732 2550 L 2917 2735"),
];

fn part(
    rect: [f32; 4],
    geom: Geom,
    fill: Option<u32>,
    line: Option<u32>,
    line_w: f32,
) -> ShapePart {
    ShapePart {
        rect,
        rot: 0.0,
        flip_h: false,
        flip_v: false,
        geom,
        fill,
        line,
        line_w,
        image: None,
        text: Vec::new(),
        insets: [0.0; 4],
        v_align: VAlign::Top,
        fit_text: false,
        no_wrap: false,
        text_rot: 0.0,
        warp: None,
        effects: ShapeEffects::default(),
    }
}

/// One picture of an art border, `size` points wide and high.
fn tile(border: Border, size: f32) -> Arc<Drawing> {
    const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    let parts = if border.style == BorderStyle::CrossStitch {
        // Four diagonals join the thirds of the square. Word keeps the same
        // 0.14 pt stroke at 5, 12 and 20 pt, using the page border colour.
        let ink = border.color.rgb().unwrap_or(Rgb::BLACK).0 << 8 | 0xFF;
        let lines = ["M 1 0 L 3 2", "M 0 1 L 2 3", "M 0 2 L 2 0", "M 1 3 L 3 1"].map(|d| (3.0, 3.0, d.into(), false, true));
        let mut stitches = part(WHOLE, Geom::Paths(lines.into()), None, Some(ink), 0.14);
        stitches.effects.pen.cap = PenEnd::Sharp;
        vec![
            part(
                WHOLE,
                Geom::Preset("rect".into(), Vec::new()),
                Some(0xFFFFFFFF),
                None,
                0.0,
            ),
            stitches,
        ]
    } else if border.style == BorderStyle::Balloons3Colors {
        // Its ground is white, its lines 0.14 pt at any size, the strings behind the balloons.
        let path = |&(ink, line, d): &(u32, bool, &str)| {
            let fill = ink != 0x000000FF;
            // Each string and outline is a stroke of its own.
            let strokes = d.split('M').skip(1).filter(|_| line).map(|p| (3096.0, 3096.0, format!("M{p}").into(), false, true));
            let paths = fill.then(|| (3096.0, 3096.0, d.into(), true, false)).into_iter().chain(strokes);
            part(
                WHOLE,
                Geom::Paths(paths.collect()),
                fill.then_some(ink),
                line.then_some(ink),
                0.14,
            )
        };
        let ground = part(
            WHOLE,
            Geom::Preset("rect".into(), Vec::new()),
            Some(0xFFFFFFFF),
            None,
            0.0,
        );
        std::iter::once(ground)
            .chain(BALLOONS.last().map(path))
            .chain(BALLOONS[..BALLOONS.len() - 1].iter().map(path))
            .collect()
    } else {
        // Measured in a 12 pt tile: 8.9 by 7.9 pt, shadow 0.3 pt right and 0.96 pt down.
        let star = |rect, fill, line| {
            part(
                rect,
                Geom::Preset("star5".into(), Vec::new()),
                Some(fill),
                Some(line),
                size * 0.012,
            )
        };
        vec![
            star([0.16, 0.19, 0.74, 0.66], 0xC0C0C0FF, 0xC0C0C0FF),
            star([0.135, 0.11, 0.74, 0.66], 0xFFFF40FF, 0x808000FF),
        ]
    };
    Arc::new(Drawing {
        cx: units::pt_to_emu(size),
        cy: units::pt_to_emu(size),
        anchor: None,
        parts,
        chart_data: None,
        pad: [0.0; 4],
        source_xml: "".into(),
    })
}

/// Repeats upright pictures along the sides (left, top, right, bottom) that are art borders, and
/// takes those out of `sides`. Adjoining sides share the picture in their corner. The corners are
/// square and those between stretched along the side to fill it (measured in Word).
pub(crate) fn art_border(
    [x0, y0, x1, y1]: [f32; 4],
    sides: &mut [Option<Border>; 4],
    out: &mut Vec<Item>,
) {
    // Corner numbers in reading order, for the left, top, right and bottom edges.
    let mut corners = [false; 4];
    let endpoints = [[0, 2], [0, 1], [1, 3], [2, 3]];
    for (side, border) in sides.iter_mut().enumerate() {
        let Some(b) = border.filter(|b| b.style.is_art()) else {
            continue;
        };
        *border = None;
        let size = b.width_pt();
        let horizontal = side % 2 == 1;
        let length = if horizontal { x1 - x0 } else { y1 - y0 };
        // Word spaces the tiles on a 600 dpi grid, allowing a dot between motifs.
        // At 12 pt on Letter with 24 pt inset: 46 across and 61 down (modes 14 and 15).
        let dot = 72.0 / 600.0;
        // Round the nominal size to printer dots first: 5 pt is 42 dots,
        // giving 109 by 144 tiles on Letter with 24 pt inset.
        let count = (length / (((size / dot).round() + 1.0) * dot)).floor() as usize;
        if count < 2 {
            continue;
        }
        let drawing = tile(b, size);
        let pitch = (length - 2.0 * size) / (count - 2).max(1) as f32;
        for i in 0..count {
            let (at, long) = if i == 0 || i + 1 == count {
                let corner = endpoints[side][usize::from(i > 0)];
                if std::mem::replace(&mut corners[corner], true) {
                    continue;
                }
                (if i == 0 { 0.0 } else { length - size }, size)
            } else {
                (size + pitch * (i - 1) as f32, pitch)
            };
            let (x, w) = if horizontal {
                (x0 + at, long)
            } else {
                (if side == 0 { x0 } else { x1 - size }, size)
            };
            let (y, h) = if !horizontal {
                (y0 + at, long)
            } else {
                (if side == 1 { y0 } else { y1 - size }, size)
            };
            out.push(Item::Shape {
                x,
                y,
                w,
                h,
                drawing: drawing.clone(),
                text: Vec::new(),
                src: None,
                front: false,
                height: 0,
            });
        }
    }
}
