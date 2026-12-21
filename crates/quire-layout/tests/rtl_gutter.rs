use quire_model::Section;

#[test]
fn right_binding_swaps_sides_only_on_mirrored_even_pages() {
    // Word's text origins in points with a 54pt gutter, both with and without w:bidi.
    let mut s = Section {
        margin_left: 1440,
        margin_right: 2160,
        gutter: 1080,
        ..Default::default()
    };
    for (rtl, mirror, expected) in [
        (false, false, [126, 126]),
        (false, true, [126, 108]),
        (true, false, [72, 72]),
        (true, true, [72, 162]),
    ] {
        s.rtl_gutter = rtl;
        let left = [false, true].map(|even| s.effective_margins(even, mirror, false).0);
        assert_eq!(left, expected.map(|pt| pt * 20));
    }
}
