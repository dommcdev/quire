//! Hinted Windows font metrics for script placement, including when using stand-ins.
//! VDMX yMax and -yMin minus rounded OS/2 win metrics, in pixels, encoded
//! relative to 'm' (zero). Sampled at round(600 * half_points / 144) for
//! every half-point size covered by VDMX (8..=255 ppem). Each face has
//! regular, bold, italic and bold italic pairs of ascent and descent deltas.

pub(super) type Hints = [(&'static [u8], &'static [u8]); 4];

fn of(name: &str) -> Option<&'static Hints> {
    Some(match name {
        "arial" => &ARIAL,
        "times new roman" => &TIMES_NEW_ROMAN,
        "courier new" => &COURIER_NEW,
        "georgia" => &GEORGIA,
        "verdana" => &VERDANA,
        "trebuchet ms" => &TREBUCHET_MS,
        _ => return None,
    })
}

/// How far a face's hinted ascent and descent are from its rounded ones at a size in half points.
pub(super) fn deltas(name: &str, bold: bool, italic: bool, half_points: usize) -> (i32, i32) {
    let Some(hints) = of(name) else { return (0, 0) };
    let (a, d) = hints[bold as usize + 2 * italic as usize];
    let at = |h: &[u8]| half_points.checked_sub(2).and_then(|i| h.get(i)).map_or(0, |&h| i32::from(h) - i32::from(b'm'));
    (at(a), at(d))
}

#[rustfmt::skip]
pub(super) const ARIAL: Hints = [
    (b"nnmmmnnmmmnmmmlmllllmlllllllllllkllllklklkklklkkkklkkkklkkkk",
     b"mmmnmmmnmmmnnnnnmmmnnnnnmnnnnnoonnnnnmonmmnnmmonmnnmnmnonnnn"),
    (b"nnmmnnnonnonmnnnoooopoooopoppppppppppppqrqqqqrqqrqsrrrrsrrsr",
     b"mmmnnnmnnnnoooononnnoononnnnooooooomolnmmmmmmmnnmnmnmmnnnnnn"),
    (b"nnnmmnmnmmnmllmmllllmmllllllllllklllkklklkkkkkkkkkkkkkjkkjkj",
     b"nmmnnnnnnnmonnnnnmnnnoonmnmmnnnnnnmmnmnnmnmmmnnnmnnmmmnnmnnm"),
    (b"nnmmmnnmmmnmmnmnmmnmonnnnonnnnnoopppppppppopppqpqqqqqqqqqqqr",
     b"mmmnmnmnnmmnnnnnnnmnnonnnnnnonooonnnnmmmmmmmmmnmmmmmmmnnnnmn"),
];
#[rustfmt::skip]
pub(super) const TIMES_NEW_ROMAN: Hints = [
    (b"nmmlnmmmnnmmnmmnmnmnmmnmnmmmnmmmlmmmmnnnmmmmnnonnnonnonnnnno",
     b"mmmmnnnnnnnnnnooooooooopppppppppppqoooonnnnnnoooooooooppoooo"),
    (b"ommmomnnoonooonoopnooopopopoppppoppqpqqrppqqrqrrrqrrrrrrrsrs",
     b"mmmmmmmmmmmmmmnnmnmmmmmmmmnmmmmmmmnnmmmmmmmmlmmmmmmmmlmmnmmm"),
    (b"mmmlnnnnnnmmmmmnmnmnmmnmnmmmnmmmlmmmmnnnmmmmnmnnmmnmmnmmmnmn",
     b"mmmmnnnnnnnnnnooooooooopppppppppppqoooonnnmmlmnnnmmmmmnommmm"),
    (b"nmmmonoonnnnmnnnnonnnnnnnnnnnnnnnnnnooopnnnooopoonpoopoonpop",
     b"nnnmnmmmmmmmmmmmmmmnmmmmmnmmmmmmmmmmmmmmmmmmlmmmmmmmmlmmmnmm"),
];
#[rustfmt::skip]
pub(super) const GEORGIA: Hints = [
    (b"mnmnnnnmmnmmmmnmmnnmnmmnmlmmmmmmmmmmmmmmmmmmmmnmlnmmmmlmllmm",
     b"mmmmnmmmmmnmmmmmnnnmmmmmnmmmnmnnnmnlllmmmmmmmllllllmmmmmllll"),
    (b"mnmnnnnmmnmmmmnmmnnmnmmnmlmmmmmmmmmmmmmmmmmmmmnmlnmmmmlmllmm",
     b"mmmmnmmmmmnmmmmmnnnmmmmmnmmmnmnnnmnlllmmmmmmmllllllmmmmmllll"),
    (b"mnmnnnnmmnmmmmnmmnnmnmmnmlmmmmmmmmmmmmmmmmmmmmnmlnmmmmlmllmm",
     b"mmmmnmmmmmnmmmmmnnnmmmmmnmmmnmnnnmnlllmmmmmmmllllllmmmmmllll"),
    (b"mnmnnnnmmnmmmmnmmnnmnmmnmlmmmmmmmmmmmmmmmmmmmmnmlnmmmmlmllmm",
     b"mmmmnmmmmmnmmmmmnnnmmmmmnmmmnmnnnmnlllmmmmmmmllllllmmmmmllll"),
];
#[rustfmt::skip]
pub(super) const COURIER_NEW: Hints = [
    (b"lnnmnmmkkkjlkljkjjikjjjhihiijiihhgfighghfgfgggfefeddgefeedee",
     b"mmmmlllllllllkkkkkkkjjjjkjjjiiijiiiiiiiihhhihhhhhgghggggfffg"),
    (b"nnnmmmmmnmlllnmmmlkomnnlmnomnnlonnmmmnonnmmnnommnonnoooppoop",
     b"nmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm"),
    (b"lonnnnmnnnmmmonnnmmomnmmmkjlkljkkjjlkiijhihiiihihhghighghfgh",
     b"mmmmlllmlllllllljjjljjjjjjjjiiijiiiiiiiihhhihhhhghhgfffgffff"),
    (b"nnnmnmnnonmmmmnonnmnnoomnmpnoonnpononnppooonppoopoppqoooqppo",
     b"nmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm"),
];
#[rustfmt::skip]
pub(super) const VERDANA: Hints = [
    (b"mmmmnmmmnmmmnmmmnmmmnlllmmlllmlllmlmlmllmmllmmllllmlmmlllmml",
     b"mmlmmmmmllmmmmllllmmnmmmmmmmmmmmmlmmmmmlllmmmllllllllllllkll"),
    (b"mmmmnmmmnmmmnmmmnmmmnlllmmlllmlllmlmlmllmmllmmllllmlmmlllmml",
     b"mmlmmmmmllmmmmllllmmnmmmmmmmmmmmmlmmmmmlllmmmllllllllllllkll"),
    (b"mmmmnmmmnmmmnmmmnmmmnlllmmlllmlllmlmlmllmmllmmllllmlmmlllmml",
     b"mmlmmmmmllmmmmllllmmnmmmmmmmmmmmmlmmmmmlllmmmllllllllllllkll"),
    (b"mmmmnmmmnmmmnmmmnmmmnlllmmlllmlllmlmlmllmmllmmllllmlmmlllmml",
     b"mmlmmmmmllmmmmllllmmnmmmmmmmmmmmmlmmmmmlllmmmllllllllllllkll"),
];

// All four faces have the same VDMX table.
pub(super) const TREBUCHET_MS: Hints = [(
    b"oonnooooooponpppqoqprpqrrqrrsrrsssssussuuttuvtuuxuuvxvvvxwvx",
    b"nnonnoopooooopppqqrqrrrqqrrssssssttttuuvuuuuuuwwwwxxxxxyyyxy",
); 4];
