//! `quire-cli info FILE…` — open, lay out and summarize documents.
//! `quire-cli convert IN OUT` — open IN and save OUT (format from extension).
//! `quire-cli text FILE` — print plain text.
//! `quire-cli dump FILE` — print each page's laid-out body items (for layout debugging).
//! `quire-cli positions [--accept]` — for each `IN<TAB>OUT` line on stdin, write the laid-out numbers of IN to OUT, without
//!   its text: what `tools/font_setups.py` compares.
//! `quire-cli fixtures DIR` — generate DOCX compatibility test fixtures.
//! `quire-cli compat DIR|FILE… [--lo] [--dpi 150] [--out DIFF_DIR] [--tsv FILE]` — pixel-diff compatibility harness.
//! `quire-cli audit PATH… [--top N] [--show-issues] [--no-layout]` — OOXML corpus audit & validator.
//! `quire-cli validate FILE…` — validate OOXML package & ECMA-376 element order.
//! `quire-cli bench [DIR]` — benchmark open, visible-first layout, full layout and typing.
mod audit;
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

/// Prints each page's body items: paragraphs (path, lines, y range, first text), tables, images
/// and shapes, to see where layout puts things.
fn dump(path: &str) {
    let doc = open(path);
    let mut eng = Engine::new();
    let l = eng.layout(&doc);
    for (pi, p) in l.pages.iter().enumerate() {
        println!(
            "page {} ({}x{}pt, section {}, margins t{} b{} l{} r{})",
            pi + 1,
            p.w,
            p.h,
            p.section,
            p.margin_top,
            p.margin_bottom,
            p.margin_left,
            p.margin_right
        );
        let hf = std::env::var_os("QUIRE_DUMP_HF").is_some();
        for it in p.items.iter().chain(p.hf_items.iter().filter(|_| hf)) {
            match it {
                Item::Para(pp) => {
                    let pl = &pp.layout;
                    let (a, b) = (pp.lines.start as usize, pp.lines.end as usize);
                    let y0 = if a < b { pp.line_top(a) } else { pp.oy };
                    let y1 = if a < b { pp.line_top(b - 1) + pl.lines[b - 1].height } else { pp.oy };
                    let bytes = if a < b { pl.lines[a].bytes.start as usize..pl.lines[b - 1].bytes.end as usize } else { 0..0 };
                    let text: String = pl.shaped.text.get(bytes).unwrap_or("").chars().filter(|c| !c.is_control() && *c != OBJ).take(50).collect();
                    println!("  para {:?} {:?} lines {a}..{b}/{} y {y0:.1}..{y1:.1} x {:.1} {text:?}", pp.story, pp.path, pl.lines.len(), pp.x);
                    if std::env::var_os("QUIRE_DUMP_LINES").is_some() {
                        for l in &pl.lines[a..b] {
                            println!("    line h {:.2} base {:.2} asc {:.2} desc {:.2}", l.height, l.baseline, l.ascent, l.descent);
                        }
                    }
                }
                Item::Image { x, y, w, h, .. } => println!("  image {x:.1},{y:.1} {w:.1}x{h:.1}"),
                Item::Shape { x, y, w, h, .. } => println!("  shape {x:.1},{y:.1} {w:.1}x{h:.1}"),
                Item::Rect { .. } | Item::Pattern { .. } | Item::Line { .. } | Item::Label { .. } | Item::Clip(_) => {}
            }
        }
        for t in l.tables.iter().filter(|t| t.page as usize == pi) {
            println!("  table {:?} y {:.1}..{:.1} x {:.1}..{:.1}", t.path, t.top, t.bottom, t.edges.first().unwrap_or(&0.0), t.edges.last().unwrap_or(&0.0));
        }
    }
}

/// The laid-out numbers of `items`: each paragraph's lines, and in them each cluster's place in the
/// text, left edge and advance.
fn positions(items: &[Item], out: &mut String) {
    use std::fmt::Write;
    for it in items {
        match it {
            Item::Para(pp) => {
                let pl = &pp.layout;
                for l in &pl.lines[pp.lines.start as usize..pp.lines.end as usize] {
                    let base = pp.oy + l.top + l.baseline;
                    write!(out, "L {:.4} {:.4} {:.4} {:.4} {:.4}", pp.x, base, l.height, l.ascent, l.descent).unwrap();
                    for k in l.clusters.clone().map(|k| k as usize) {
                        let c = &pl.shaped.clusters[k];
                        let style = &pl.shaped.styles[c.style as usize];
                        write!(out, "|{} {:.4} {:.4} {:.4} {}", c.start, pl.xs[k], pl.advs[k], style.raise, style.font_name().replace(' ', "_")).unwrap();
                    }
                    out.push('\n');
                }
            }
            Item::Label { x, baseline, .. } => writeln!(out, "T {x:.4} {baseline:.4}").unwrap(),
            Item::Image { x, y, w, h, .. } => writeln!(out, "I {x:.4} {y:.4} {w:.4} {h:.4}").unwrap(),
            Item::Shape { x, y, w, h, text, .. } => {
                writeln!(out, "S {x:.4} {y:.4} {w:.4} {h:.4}").unwrap();
                text.iter().for_each(|t| positions(&t.items, out));
            }
            Item::Rect { x, y, w, h, .. } | Item::Pattern { x, y, w, h, .. } | Item::Line { x, y, w, h, .. } => writeln!(out, "R {x:.4} {y:.4} {w:.4} {h:.4}").unwrap(),
            Item::Clip(_) => {}
        }
    }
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
        Some("dump") => dump(&args[1]),
        Some("metafile") => {
            let b = std::fs::read(&args[1]).expect("read");
            let svg = quire_formats::metafile::to_svg(&b).expect("not a metafile");
            std::fs::write(&args[2], svg).expect("write");
        }
        Some("pdf") => {
            let mut doc = open(&args[1]);
            // Word exports PDFs without revision marks: compare documents with their changes accepted.
            if args.iter().any(|a| a == "--accept") {
                doc.resolve_changes(None, true);
            }
            let mut eng = Engine::new();
            let l = eng.layout(&doc);
            let t = Instant::now();
            let bytes = quire_pdf::export(&doc, &l, &mut eng).expect("pdf");
            eprintln!("{} pages, {} KB in {:.0} ms", l.pages.len(), bytes.len() / 1024, t.elapsed().as_secs_f64() * 1e3);
            std::fs::write(&args[2], bytes).expect("write");
        }
        // Many documents with one engine: "in<TAB>out" lines on stdin. One that fails is left out.
        Some("pdfs") => {
            let accept = args.iter().any(|a| a == "--accept");
            let mut eng = Engine::new();
            for line in std::io::stdin().lines().map_while(Result::ok) {
                let Some((src, out)) = line.split_once('\t') else { continue };
                let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut doc = open(src);
                    if accept {
                        doc.resolve_changes(None, true);
                    }
                    eng.clear_cache();
                    let l = eng.layout(&doc);
                    quire_pdf::export(&doc, &l, &mut eng).expect("pdf")
                }));
                match made {
                    Ok(bytes) => std::fs::write(out, bytes).expect("write"),
                    Err(_) => eng = Engine::new(),
                }
            }
        }
        Some("positions") => {
            let accept = args.iter().any(|a| a == "--accept");
            let mut eng = Engine::new();
            for line in std::io::stdin().lines().map_while(Result::ok) {
                let Some((src, to)) = line.split_once('\t') else { continue };
                let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut doc = open(src);
                    if accept {
                        doc.resolve_changes(None, true);
                    }
                    eng.clear_cache();
                    let mut out = String::new();
                    for p in &eng.layout(&doc).pages {
                        out.push_str("P\n");
                        positions(&p.items, &mut out);
                        positions(&p.hf_items, &mut out);
                    }
                    out
                }));
                match made {
                    Ok(out) => std::fs::write(to, out).expect("write"),
                    Err(_) => eng = Engine::new(),
                }
            }
        }
        Some("fixtures") => {
            let dir = args.get(1).map(Path::new).unwrap_or_else(|| Path::new("tests/compat"));
            compat::generate_fixtures(dir);
        }
        Some("compat") => compat::run_compat(&args[1..]),
        Some("audit") => audit::run_audit(&args[1..]),
        Some("validate") => {
            let mut had_err = false;
            for p in &args[1..] {
                let bytes = std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
                let issues = quire_formats::docx::validate(&bytes);
                let errs = issues.iter().filter(|i| i.severity == quire_formats::docx::Severity::Error).count();
                let warns = issues.len() - errs;
                println!("{p}: {errs} error(s), {warns} warning(s)");
                for i in &issues {
                    println!("  {i}");
                }
                if errs > 0 {
                    had_err = true;
                }
            }
            if had_err {
                std::process::exit(1);
            }
        }
        Some("compare") => {
            let base = open(&args[1]);
            let rev = open(&args[2]);
            let diff = quire_model::compare_documents(&base, &rev, "Quire Compare", "");
            let n = diff.changes().len();
            let fmt = quire_formats::SaveFormat::from_name(&args[3]).unwrap_or(quire_formats::SaveFormat::Docx);
            let bytes = quire_formats::save(&diff, fmt).expect("save compare");
            std::fs::write(&args[3], bytes).expect("write compare");
            eprintln!("Wrote {} tracked change{} to {}", n, if n == 1 { "" } else { "s" }, args[3]);
        }
        Some("bench") => bench(args.get(1).map(Path::new).unwrap_or_else(|| Path::new("/tmp/quire-bench"))),
        _ => eprintln!("usage: quire-cli info FILE… | convert IN OUT | text FILE | dump FILE | positions [--accept] | pdf IN OUT.pdf | fixtures DIR | compat DIR|FILE… [--lo] [--dpi 150] [--out DIFF_DIR] [--tsv FILE] | audit PATH… [--top N] [--show-issues] [--no-layout] | validate FILE… | compare BASE REV OUT.docx | bench [DIR]"),
    }
}

fn synthetic_bmp(w: u32, h: u32, seed: u8) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let img_sz = row * h;
    let file_sz = 54 + img_sz;
    let mut b = Vec::with_capacity(file_sz as usize);
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&file_sz.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&(w as i32).to_le_bytes());
    b.extend_from_slice(&(h as i32).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&img_sz.to_le_bytes());
    b.extend_from_slice(&2835u32.to_le_bytes());
    b.extend_from_slice(&2835u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    let pad = (row - w * 3) as usize;
    for y in 0..h {
        for x in 0..w {
            b.push(((x * 3 + y * 5 + seed as u32 * 17) & 0xFF) as u8);
            b.push(((x * 7 + y * 2 + seed as u32 * 31) & 0xFF) as u8);
            b.push(((x * 11 + y * 13 + seed as u32 * 53) & 0xFF) as u8);
        }
        b.resize(b.len() + pad, 0);
    }
    b
}

fn make_bench_doc(paras: usize, images: usize) -> Document {
    let mut doc = Document::default();
    doc.body.clear();
    let lorem = "The quick brown fox jumps over the lazy dog while Quire lays out paragraphs with Microsoft Word compatible line heights, kerning, and pagination rules across every page of the document.";
    let mut media_names = Vec::new();
    for i in 0..images {
        let bmp = synthetic_bmp(640, 480, i as u8);
        media_names.push(doc.add_media("bmp", "image/bmp", bmp.into()));
    }
    let cp = std::sync::Arc::new(CharProps::default());
    for i in 0..paras {
        let mut p = Paragraph::new(&format!("Paragraph {}: {lorem} {lorem}", i + 1), cp.clone());
        if images > 0 && i % (paras / images).max(1) == 0 {
            let idx = (i / (paras / images).max(1)) % images;
            p.insert_object(
                0,
                Inline::Image(Image {
                    media: media_names[idx].clone(),
                    cx: units::pt_to_emu(220.0),
                    cy: units::pt_to_emu(146.0),
                    xfrm: [0, 0],
                    effect: [0, 0, 0, 0],
                    alt: None,
                    anchor: None,
                    crop: [0.0; 4],
                    adjust: ImageAdjust::default(),
                    source_xml: None,
                }),
                &cp,
            );
        }
        doc.body.push(Block::para(p));
    }
    doc
}

// Time the editor change and replacement of the previous layout together.
// Exclude cursor movement, output and painting. All benchmark paragraphs
// have an ASCII prefix long enough for byte 10, even after an inline image.
fn typing(eng: &mut Engine, doc: Document, mut layout: quire_layout::DocLayout) -> (f64, f64, usize) {
    let mut ed = Editor::new(doc);
    let n = ed.doc.body.len() as u32;
    let mut samples = Vec::new();
    let mut max_shaped = 0;
    for block in [0, n / 2, n - 1] {
        ed.move_to(Pos::body(&[block], 10), false);
        for ch in "Measuring a full line of typed text here.".chars() {
            let mut buf = [0; 4];
            let text = ch.encode_utf8(&mut buf);
            let start = Instant::now();
            ed.type_text(text);
            layout = eng.layout(&ed.doc);
            samples.push(start.elapsed());
            max_shaped = max_shaped.max(eng.last_shaped);
        }
    }
    std::hint::black_box(layout);
    samples.sort_unstable();
    let ms = |pct: usize| samples[(pct * samples.len()).div_ceil(100) - 1].as_secs_f64() * 1e3;
    (ms(50), ms(95), max_shaped)
}

fn bench(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let cases = [
        ("small-1p", 8usize, 0usize),
        ("medium-30p", 260, 0),
        ("huge-200p", 1800, 0),
        ("media-heavy", 140, 20),
    ];
    let t_init = Instant::now();
    let mut eng = Engine::new();
    // Warm up FontSystem once (mirrors app startup).
    let _ = eng.layout(&Document::default());
    let init_ms = t_init.elapsed().as_secs_f64() * 1e3;
    println!("Engine/FontSystem init: {:.2} ms\n", init_ms);
    println!(
        "{:<14} {:>8} {:>9} {:>10} {:>10} {:>10} {:>6} {:>9}",
        "Document", "Size", "Open", "First 6p", "Full", "Relayout", "Pages", "MediaLoad"
    );
    println!("{}", "-".repeat(86));
    let mut typing_results = Vec::new();
    for (name, paras, images) in cases {
        let path = dir.join(format!("{name}.docx"));
        let doc = make_bench_doc(paras, images);
        let bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).expect("save bench");
        std::fs::write(&path, &bytes).expect("write bench");

        let disk = std::fs::read(&path).expect("read bench");
        let t0 = Instant::now();
        let opened = quire_formats::open(&disk, &path.to_string_lossy()).expect("open bench");
        let open_ms = t0.elapsed().as_secs_f64() * 1e3;
        let loaded_media = opened.media.iter().filter(|m| m.data.is_loaded()).count();

        eng.clear_cache();
        let t1 = Instant::now();
        let first = eng.layout_upto(&opened, 6);
        let first_ms = t1.elapsed().as_secs_f64() * 1e3;

        let t2 = Instant::now();
        let full = eng.layout(&opened);
        let full_ms = t2.elapsed().as_secs_f64() * 1e3;

        let t3 = Instant::now();
        let _ = eng.layout(&opened);
        let relayout_ms = t3.elapsed().as_secs_f64() * 1e3;

        println!(
            "{:<14} {:>6} KB {:>6.2} ms {:>7.2} ms {:>7.2} ms {:>7.2} ms {:>6} {:>4}/{:<4}",
            name,
            disk.len() / 1024,
            open_ms,
            first_ms,
            full_ms,
            relayout_ms,
            full.pages.len(),
            loaded_media,
            opened.media.len(),
        );
        drop(first);
        typing_results.push((name, typing(&mut eng, opened, full)));
    }
    println!("\nTyping (edit + layout, no paint; start/middle/end):");
    println!("{:<14} {:>10} {:>10} {:>12}", "Document", "p50", "p95", "Max reshaped");
    for (name, (median, p95, shaped)) in typing_results {
        println!("{name:<14} {median:>7.3} ms {p95:>7.3} ms {shaped:>12}");
    }
    // Optional baseline: nvim headless open of a matching plain-text file.
    let txt_path = dir.join("small-1p.txt");
    let _ = std::fs::write(&txt_path, "The quick brown fox jumps over the lazy dog.\n".repeat(40));
    if let Ok(t) = {
        let t0 = Instant::now();
        std::process::Command::new("nvim")
            .args(["--headless", "-u", "NONE", "+q"])
            .arg(&txt_path)
            .output()
            .map(|_| t0.elapsed().as_secs_f64() * 1e3)
    } {
        println!("\nBaseline `nvim --headless -u NONE +q small-1p.txt`: {:.2} ms", t);
    }
}
