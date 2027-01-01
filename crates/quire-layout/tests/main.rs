//! All of this crate's tests, in one program: linking each file by itself wrote gigabytes on every run.
//! Add a `mod` line for a new file. Run one file with `cargo test -p quire-layout NAME::`.

mod chinese_marks;
mod column_rule;
mod east_asian_dots;
mod endless_pages;
mod field_advance;
mod html_autospacing;
mod inline_pictures;
mod kerning_across_runs;
mod note_columns;
mod note_separator;
mod numbering_tabs;
mod old_kern_tables;
mod own_width;
mod page_ends;
mod page_ink;
mod paragraph_decor;
mod placed_objects;
mod row_splits;
mod tab_leaders;
mod table_ink;
mod text_alignment;

#[test]
fn every_file_is_listed() {
    let listed = include_str!("main.rs");
    for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests")).unwrap() {
        let name = file.unwrap().file_name().into_string().unwrap();
        if let Some(name) = name.strip_suffix(".rs").filter(|&n| n != "main") {
            assert!(
                listed.lines().any(|l| l == format!("mod {name};")),
                "add `mod {name};` to tests/main.rs"
            );
        }
    }
}
