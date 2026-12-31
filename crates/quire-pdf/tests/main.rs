//! All of this crate's tests, in one program: linking each file by itself wrote gigabytes on every run.
//! Add a `mod` line for a new file. Run one file with `cargo test -p quire-pdf NAME::`.

mod expanded_text;
mod grouped_text_box;
mod glyphs_a_font_lacks;
mod picture_smoothing;
mod placed_text;
mod scaled_text_transform;
mod text_outline_paint;

#[test]
fn every_file_is_listed() {
    let listed = include_str!("main.rs");
    for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests")).unwrap() {
        let name = file.unwrap().file_name().into_string().unwrap();
        if let Some(name) = name.strip_suffix(".rs").filter(|&n| n != "main") {
            assert!(listed.lines().any(|l| l == format!("mod {name};")), "add `mod {name};` to tests/main.rs");
        }
    }
}
