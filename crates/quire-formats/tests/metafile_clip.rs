//! Metafile clip regions, against what Word's PDFs show for the same records: every way of joining
//! a path or rectangle to the clip, clips undone by RestoreDC, and drawing after EndPath.

use quire_formats::metafile::raster_fallback;

const FULL: [i32; 4] = [0, 0, 100, 100];

fn rec(ty: u32, params: &[i32]) -> Vec<u8> {
    let mut r = [ty, 8 + params.len() as u32 * 4].map(u32::to_le_bytes).concat();
    r.extend(params.iter().flat_map(|v| v.to_le_bytes()));
    r
}

/// A blue-brushed 100 x 100 EMF of `recs`; whether each point is painted.
fn painted(recs: &[Vec<u8>], points: &[(u32, u32)]) -> Vec<bool> {
    let mut b = rec(1, &[0; 25]);
    for (at, v) in [(8, [0, 0, 99, 99]), (24, [0, 0, 2500, 2500]), (72, [1000, 1000, 250, 250])] {
        b[at..at + 16].copy_from_slice(&v.map(i32::to_le_bytes).concat());
    }
    b[40..44].copy_from_slice(b" EMF");
    // No pen, and a blue brush.
    let setup = [rec(37, &[i32::MIN + 8]), rec(39, &[1, 0, 0xFF0000, 0]), rec(37, &[1])];
    for r in setup.iter().chain(recs) {
        b.extend(r);
    }
    b.extend(rec(14, &[0, 16, 20]));
    let (w, h, px) = raster_fallback(&b, 4.0, 3000).unwrap();
    points.iter().map(|&(x, y)| px[((y * h / 100 * w + x * w / 100) * 4 + 3) as usize] > 128).collect()
}

fn path(shape: Vec<u8>) -> Vec<u8> {
    [rec(59, &[]), shape, rec(60, &[])].concat()
}

fn triangle() -> Vec<u8> {
    path(rec(3, &[0, 0, 0, 0, 3, 50, 5, 95, 90, 5, 90]))
}

#[test]
fn path_clips_combine_with_the_old_region_like_word() {
    // In the box only, in both, in the triangle only, in neither.
    let points = [(10, 10), (50, 50), (50, 80), (90, 10)];
    let cases = [
        (1, [false, true, false, false]),
        (2, [true, true, true, false]),
        (3, [true, false, true, false]),
        (4, [true, false, false, false]),
        (5, [false, true, true, false]),
    ];
    for (mode, want) in cases {
        let got = painted(&[rec(30, &[0, 0, 60, 60]), triangle(), rec(67, &[mode]), rec(43, &FULL)], &points);
        assert_eq!(got, want, "mode {mode}");
    }
}

#[test]
fn rectangle_and_region_clips() {
    let points = [(30, 30), (60, 60), (90, 90)];
    let (inter, excl, full) = (rec(30, &[20, 20, 70, 80]), rec(29, &[40, 40, 100, 100]), rec(43, &FULL));
    assert_eq!(painted(&[inter.clone(), full.clone()], &points), [true, true, false]);
    assert_eq!(painted(&[inter.clone(), excl, full.clone()], &points), [true, false, false]);
    // Two rectangles as a region; copying no region clears the clip.
    let region = rec(75, &[64, 5, 32, 1, 2, 32, 10, 10, 90, 90, 10, 10, 40, 90, 60, 10, 80, 90]);
    assert_eq!(painted(&[region, full.clone()], &[(30, 30), (50, 50), (70, 70), (90, 90)]), [true, false, true, false]);
    assert_eq!(painted(&[inter.clone(), rec(75, &[0, 5]), full.clone()], &points), [true, true, true]);
    // RestoreDC brings back the clip SaveDC kept.
    assert_eq!(painted(&[rec(33, &[]), inter, rec(34, &[-1]), full], &points), [true, true, true]);
}

#[test]
fn a_finished_path_does_not_swallow_later_drawing() {
    let points = [(10, 10), (50, 50), (90, 10)];
    // The box after EndPath paints at once; the path itself never does.
    assert_eq!(painted(&[triangle(), rec(43, &[0, 0, 30, 30])], &points), [true, false, false]);
    // Ellipses and rounded boxes join paths.
    for shape in [rec(42, &[5, 5, 95, 75]), rec(44, &[5, 5, 95, 75, 80, 60])] {
        assert_eq!(painted(&[path(shape), rec(67, &[1]), rec(43, &FULL)], &[(8, 8), (50, 40), (50, 90)]), [false, true, false]);
    }
}
