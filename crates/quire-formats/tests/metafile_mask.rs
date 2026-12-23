//! A metafile picture drawn by exclusive or, a black shape over it, and the picture again: Word
//! shows the picture inside the shape only.

use quire_formats::metafile::raster_fallback;

fn rec(ty: u32, params: &[i32]) -> Vec<u8> {
    let mut r = [ty, 8 + params.len() as u32 * 4].map(u32::to_le_bytes).concat();
    r.extend(params.iter().flat_map(|v| v.to_le_bytes()));
    r
}

/// The colour (and opacity) at each point of a 100 x 100 EMF of `recs`, drawn without a pen. Its
/// brushes are blue (1) and black (2).
fn colors(recs: &[Vec<u8>], points: &[(u32, u32)]) -> Vec<[u8; 4]> {
    let mut b = rec(1, &[0; 25]);
    for (at, v) in [(8, [0, 0, 99, 99]), (24, [0, 0, 2500, 2500]), (72, [1000, 1000, 250, 250])] {
        b[at..at + 16].copy_from_slice(&v.map(i32::to_le_bytes).concat());
    }
    b[40..44].copy_from_slice(b" EMF");
    let setup = [rec(37, &[i32::MIN + 8]), rec(39, &[1, 0, 0xFF0000, 0]), rec(39, &[2, 0, 0, 0])];
    for r in setup.iter().chain(recs) {
        b.extend(r);
    }
    b.extend(rec(14, &[0, 16, 20]));
    let (w, h, px) = raster_fallback(&b, 4.0, 3000).unwrap();
    points.iter().map(|&(x, y)| ((y * h / 100 * w + x * w / 100) * 4) as usize).map(|i| px[i..i + 4].try_into().unwrap()).collect()
}

#[test]
fn a_picture_masked_by_exclusive_or_shows_inside_the_mask() {
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let picture = [rec(33, &[]), rec(30, &[0, 0, 90, 90]), rec(37, &[1]), rec(43, &[0, 0, 100, 100]), rec(34, &[-1])].concat();
    let mask = [rec(37, &[2]), rec(3, &[0, 0, 0, 0, 3, 50, 5, 95, 80, 5, 80])].concat();
    let (xor, copy) = (rec(20, &[7]), rec(20, &[13]));
    let points = [(50, 50), (10, 10), (50, 85), (95, 95)];
    let masked = [xor.clone(), picture.clone(), copy.clone(), mask.clone(), xor.clone(), picture.clone(), copy.clone()];
    assert_eq!(colors(&masked, &points), [BLUE, [0; 4], [0; 4], [0; 4]]);
    // Another picture the second time isn't a mask.
    let other = [rec(37, &[1]), rec(43, &[40, 40, 60, 60])].concat();
    assert_eq!(colors(&[xor.clone(), picture, copy.clone(), mask, xor, other, copy], &points)[1], BLUE);
}
