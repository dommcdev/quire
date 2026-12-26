//! Hinted Windows font metrics for script placement, including when using stand-ins.
//! VDMX yMax and -yMin minus rounded OS/2 win metrics, in pixels, encoded
//! relative to 'm' (zero). Sampled at round(600 * half_points / 144) for
//! every half-point size covered by VDMX (8..=255 ppem). Each face has
//! regular, bold, italic and bold italic pairs of ascent and descent deltas.

pub(super) type Hints = [(&'static [u8], &'static [u8]); 4];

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
