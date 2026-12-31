//! Word's PDF coordinates for a printer form on pages unlike the standard ones
//! (measured on `own-pages/lab` q1_11910_16840, q1_a4_badland and tdf115861).

use quire_place::pdf::Page;

#[test]
fn word_page_scale_uses_nearest_form_and_custom_paper() {
    // A4 width perturbed to 11910 twips, height 16840: Word keeps the A4 printer form.
    let a4 = Page::new_oriented(11910.0, 16840.0, false);
    assert_eq!((a4.x(4500), a4.y(6500)), ("540.12".into(), "61.92".into()));
    // A4 dimensions with `w:orient="landscape"`: Letter's form turned to landscape.
    let turned = Page::new_oriented(11906.0, 16838.0, true);
    assert_eq!(turned.y(6500), "61.824");
    // 8.5 x 4.055 in is not a standard form: the page is its own form.
    let custom = Page::new_oriented(12240.0, 5840.0, false);
    assert_eq!((custom.x(4500), custom.y(2000)), ("540.1".into(), "51.864".into()));
}
