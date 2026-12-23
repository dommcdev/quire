//! TIFF pictures whose samples are indices into a colour map.

use quire_formats::metafile::{decode_raster, raster_size};

/// A picture of one row in either byte order: three colours, picked by the samples.
fn tiff(big: bool, bits: u16, width: u16, row: &[u8]) -> Vec<u8> {
    let short = |v: u16| if big { v.to_be_bytes() } else { v.to_le_bytes() };
    let long = |v: u32| if big { v.to_be_bytes() } else { v.to_le_bytes() };
    let n = 1usize << bits;
    let mut map = vec![0u16; 3 * n];
    for (i, [r, g, b]) in [[0xFF00, 0, 0], [0, 0x8000, 0], [0, 0, 0xFF00]].into_iter().enumerate().take(n) {
        (map[i], map[n + i], map[2 * n + i]) = (r, g, b);
    }
    // The header, the entries, the row and the map.
    let tags = [(256, width), (257, 1), (258, bits), (259, 1), (262, 3), (273, 0), (277, 1), (278, 1), (279, row.len() as u16), (320, 0)];
    let data = 8 + 2 + tags.len() * 12 + 4;
    let mut out = if big { b"MM\0*".to_vec() } else { b"II*\0".to_vec() };
    out.extend(long(8));
    out.extend(short(tags.len() as u16));
    for (tag, value) in tags {
        out.extend(short(tag));
        out.extend(short(if matches!(tag, 273 | 320) { 4 } else { 3 }));
        out.extend(long(if tag == 320 { map.len() as u32 } else { 1 }));
        match tag {
            273 => out.extend(long(data as u32)),
            320 => out.extend(long((data + row.len()) as u32)),
            _ => out.extend([short(value), [0; 2]].concat()),
        }
        if tag == 320 {
            // Its values are two bytes each.
            let kind = out.len() - 10;
            out[kind..kind + 2].copy_from_slice(&short(3));
        }
    }
    out.extend(long(0));
    out.extend(row);
    out.extend(map.into_iter().flat_map(short));
    out
}

#[test]
fn indices_pick_the_colours() {
    let (red, green, blue) = ([255, 0, 0, 255], [0, 128, 0, 255], [0, 0, 255, 255]);
    for big in [false, true] {
        for (bits, row, pixels) in [(8, &[2u8, 0, 1][..], [blue, red, green]), (4, &[0x20, 0x10], [blue, red, green]), (1, &[0b0100_0000], [red, green, red])] {
            let data = tiff(big, bits, 3, row);
            assert_eq!(raster_size(&data), Some((3, 1)), "{bits} bits");
            assert_eq!(decode_raster(&data), Some((3, 1, pixels.concat())), "{bits} bits, big-endian: {big}");
        }
    }
}
