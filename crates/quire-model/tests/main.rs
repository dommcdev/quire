//! All of this crate's tests, in one program: linking each file by itself wrote gigabytes on every run.
//! Add a `mod` line for a new file. Run one file with `cargo test -p quire-model NAME::`.

mod deleted_rows;
mod list_instances;
mod move_table_rows;
mod picture_adjust;
mod style_numbering_indent;
mod symbol_ink;
mod tab_stop_order;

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
