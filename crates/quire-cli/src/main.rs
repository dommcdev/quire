//! `quire-cli info FILE…` — open, lay out and summarize documents.
//! `quire-cli convert IN OUT` — open IN and save OUT (format from extension).
//! `quire-cli text FILE` — print plain text.
//! `quire-cli fixtures DIR` — generate DOCX compatibility test fixtures.
//! `quire-cli compat DIR [--lo] [--dpi 150] [--out DIFF_DIR]` — pixel-diff compatibility harness.
mod compat;

use std::path::Path;
use std::time::Instant;

use quire_layout::{Engine, Item};
use quire_model::*;

fn open(path: &str) -> Document {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    quire_formats::open(&bytes, path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn info(path: &str) {
    let t0 = Instant::now();
    let doc = open(path);
    let t_open = t0.elapsed();
    let mut eng = Engine::new();
    let t1 = Instant::now();
    let l = eng.layout(&doc);
    let t_layout = t1.elapsed();
    let t2 = Instant::now();
    let _ = eng.layout(&doc);
    let t_relayout = t2.elapsed();
    let paras = doc.para_paths(Story::Body).len();
    let tables = doc.body.iter().filter(|b| matches!(b, Block::Table(_))).count();
    let lines: usize = l.pages.iter().flat_map(|p| p.items.iter()).map(|i| match i { Item::Para(pp) => pp.lines.len(), _ => 0 }).sum();
    println!(
        "{path}: {} pages, {paras} paragraphs, {tables} tables, {lines} lines, {} styles, {} lists, {} headers/footers, {} images | open {:.1} ms, layout {:.1} ms, relayout {:.2} ms",
        l.pages.len(),
        doc.styles.styles.len(),
        doc.numbering.nums.len(),
        doc.header_footers.len(),
        doc.media.len(),
        t_open.as_secs_f64() * 1e3,
        t_layout.as_secs_f64() * 1e3,
        t_relayout.as_secs_f64() * 1e3
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("info") => args[1..].iter().for_each(|p| info(p)),
        Some("convert") => {
            let doc = open(&args[1]);
            let fmt = quire_formats::SaveFormat::from_name(&args[2]).expect("output extension");
            let bytes = quire_formats::save(&doc, fmt).expect("save");
            std::fs::write(&args[2], bytes).expect("write");
        }
        Some("text") => print!("{}", open(&args[1]).plain_text()),
        Some("metafile") => {
            let b = std::fs::read(&args[1]).expect("read");
            let svg = quire_formats::metafile::to_svg(&b).expect("not a metafile");
            std::fs::write(&args[2], svg).expect("write");
        }
        Some("pdf") => {
            let doc = open(&args[1]);
            let mut eng = Engine::new();
            let l = eng.layout(&doc);
            let t = Instant::now();
            let bytes = quire_pdf::export(&doc, &l, &mut eng).expect("pdf");
            eprintln!("{} pages, {} KB in {:.0} ms", l.pages.len(), bytes.len() / 1024, t.elapsed().as_secs_f64() * 1e3);
            std::fs::write(&args[2], bytes).expect("write");
        }
        Some("fixtures") => {
            let dir = args.get(1).map(Path::new).unwrap_or_else(|| Path::new("tests/compat"));
            compat::generate_fixtures(dir);
        }
        Some("compat") => compat::run_compat(&args[1..]),
        _ => eprintln!("usage: quire-cli info FILE… | convert IN OUT | text FILE | pdf IN OUT.pdf | fixtures DIR | compat DIR [--lo] [--dpi 150] [--out DIFF_DIR]"),
    }
}
