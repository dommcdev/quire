//! `quire-cli audit PATH… [--top N] [--show-issues] [--no-layout] [--pdf]`
//!
//! Scans one or more `.docx` files or directories, tests open → layout → [pdf] → save → validate → reopen → layout,
//! reports every crash/validation error/round-trip regression, and ranks unhandled OOXML tags and
//! special package parts by real-world frequency.

use std::collections::{BTreeMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::Instant;

use quire_formats::SaveFormat;
use quire_formats::docx::{Severity, ValidationIssue, audit_package, validate};
use quire_layout::Engine;
use quire_model::{Block, Story};

pub fn run_audit(args: &[String]) {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut top_n: usize = 30;
    let mut show_issues = false;
    let mut run_layout = true;
    let mut run_pdf = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--top" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse().ok()) {
                    top_n = v;
                    i += 1;
                }
            }
            "--show-issues" => show_issues = true,
            "--no-layout" => run_layout = false,
            "--pdf" => run_pdf = true,
            p => paths.push(PathBuf::from(p)),
        }
        i += 1;
    }

    if paths.is_empty() {
        eprintln!("usage: quire-cli audit PATH… [--top N] [--show-issues] [--no-layout] [--pdf]");
        std::process::exit(2);
    }

    let mut files: Vec<PathBuf> = Vec::new();
    for p in &paths {
        collect_docx(p, &mut files);
    }
    files.sort();
    if files.is_empty() {
        eprintln!("No .docx files found.");
        return;
    }

    let t_start = Instant::now();
    let mut eng = Engine::new();

    let mut total = 0usize;
    let mut open_ok = 0usize;
    let mut layout_ok = 0usize;
    let mut pdf_ok = 0usize;
    let mut save_ok = 0usize;
    let mut reopen_ok = 0usize;
    let mut text_exact = 0usize;
    let mut pages_exact = 0usize;
    let mut valid_save_clean = 0usize;
    let mut no_new_save_errors = 0usize;
    let mut source_clean = 0usize;

    // Aggregated telemetry: tag -> (files_count, total_occurrences)
    let mut unhandled_tags: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut special_parts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut total_tags_seen = 0usize;
    let mut handled_tags_seen = 0usize;

    // Validation issue breakdown on saved outputs: (kind, sample_msg) -> (files_count, total_count)
    let mut save_issue_kinds: BTreeMap<&'static str, (usize, usize, String)> = BTreeMap::new();
    let mut failures: Vec<String> = Vec::new();
    let mut detailed_issues: Vec<String> = Vec::new();

    for path in &files {
        total += 1;
        let label = path.display().to_string();
        let Ok(bytes) = std::fs::read(path) else {
            failures.push(format!("{label}: failed to read file"));
            continue;
        };

        // 1. Source telemetry
        if let Ok(audit) = audit_package(&bytes) {
            total_tags_seen += audit.total_tags;
            handled_tags_seen += audit.handled_tags;
            for (tag, count) in audit.unhandled_tags {
                let entry = unhandled_tags.entry(tag).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += count;
            }
            for (cat, count) in audit.part_categories {
                let entry = special_parts.entry(cat).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += count;
            }
        }

        // 2. Source validation baseline
        let src_issues = catch_unwind(AssertUnwindSafe(|| validate(&bytes))).unwrap_or_default();
        let src_errs = src_issues.iter().filter(|x| x.severity == Severity::Error).count();
        if src_errs == 0 {
            source_clean += 1;
        }

        // 3. Open
        let open_res = catch_unwind(AssertUnwindSafe(|| quire_formats::open(&bytes, &label)));
        let doc = match open_res {
            Ok(Ok(d)) => {
                open_ok += 1;
                d
            }
            Ok(Err(e)) => {
                failures.push(format!("{label}: OPEN ERROR: {e}"));
                continue;
            }
            Err(_) => {
                failures.push(format!("{label}: OPEN PANIC"));
                continue;
            }
        };

        // 4. Layout (+ optional PDF export)
        let mut pages1: Option<usize> = None;
        if run_layout {
            eng.clear_cache();
            let layout_res = catch_unwind(AssertUnwindSafe(|| eng.layout(&doc)));
            match layout_res {
                Ok(lay) => {
                    layout_ok += 1;
                    pages1 = Some(lay.pages.len());
                    if run_pdf {
                        let pdf_res = catch_unwind(AssertUnwindSafe(|| quire_pdf::export(&doc, &lay, &mut eng)));
                        match pdf_res {
                            Ok(Ok(b)) if b.starts_with(b"%PDF-") => pdf_ok += 1,
                            Ok(Ok(_)) => failures.push(format!("{label}: PDF INVALID HEADER")),
                            Ok(Err(e)) => failures.push(format!("{label}: PDF ERROR: {e}")),
                            Err(_) => failures.push(format!("{label}: PDF PANIC")),
                        }
                    }
                }
                Err(_) => {
                    failures.push(format!("{label}: LAYOUT PANIC"));
                }
            }
        }

        // 5. Save
        let save_res = catch_unwind(AssertUnwindSafe(|| quire_formats::save(&doc, SaveFormat::Docx)));
        let saved = match save_res {
            Ok(Ok(b)) => {
                save_ok += 1;
                b
            }
            Ok(Err(e)) => {
                failures.push(format!("{label}: SAVE ERROR: {e}"));
                continue;
            }
            Err(_) => {
                failures.push(format!("{label}: SAVE PANIC"));
                continue;
            }
        };

        // 6. Validate saved output
        let saved_issues: Vec<ValidationIssue> =
            catch_unwind(AssertUnwindSafe(|| validate(&saved))).unwrap_or_else(|_| {
                vec![ValidationIssue {
                    severity: Severity::Error,
                    part: "<validator>".into(),
                    kind: "validator-panic",
                    message: "validator panicked".into(),
                }]
            });
        let saved_errors: Vec<&ValidationIssue> =
            saved_issues.iter().filter(|x| x.severity == Severity::Error).collect();
        if saved_errors.is_empty() {
            valid_save_clean += 1;
            no_new_save_errors += 1;
        } else {
            let src_keys: HashSet<(&str, &str, &str)> = src_issues
                .iter()
                .filter(|x| x.severity == Severity::Error)
                .map(|x| (x.part.as_str(), x.kind, x.message.as_str()))
                .collect();
            let new_errors: Vec<&ValidationIssue> = saved_errors
                .iter()
                .copied()
                .filter(|x| !src_keys.contains(&(x.part.as_str(), x.kind, x.message.as_str())))
                .collect();
            if new_errors.is_empty() {
                no_new_save_errors += 1;
            }
            let report_errs = if new_errors.is_empty() { &saved_errors } else { &new_errors };
            let mut seen_kinds: HashSet<&'static str> = HashSet::new();
            for iss in report_errs {
                let e = save_issue_kinds
                    .entry(iss.kind)
                    .or_insert_with(|| (0, 0, format!("{} — {}", iss.part, iss.message)));
                if seen_kinds.insert(iss.kind) {
                    e.0 += 1;
                }
                e.1 += 1;
            }
            if !new_errors.is_empty() || show_issues {
                let first = report_errs[0];
                detailed_issues.push(format!(
                    "{label}: {} save error(s) ({} NEW, src had {src_errs}) — e.g. {first}",
                    saved_errors.len(),
                    new_errors.len()
                ));
            }
        }

        // 7. Re-open & compare round-trip invariants
        let reopen_res = catch_unwind(AssertUnwindSafe(|| quire_formats::open(&saved, &label)));
        match reopen_res {
            Ok(Ok(doc2)) => {
                reopen_ok += 1;
                let t1 = doc.plain_text();
                let t2 = doc2.plain_text();
                let p1 = doc.para_paths(Story::Body).len();
                let p2 = doc2.para_paths(Story::Body).len();
                let tbl1 = doc.body.iter().filter(|b| matches!(b, Block::Table(_))).count();
                let tbl2 = doc2.body.iter().filter(|b| matches!(b, Block::Table(_))).count();
                if t1 == t2 && p1 == p2 && tbl1 == tbl2 {
                    text_exact += 1;
                } else if show_issues || detailed_issues.len() < 25 {
                    detailed_issues.push(format!(
                        "{label}: RT DRIFT text_len={}→{} paras={}→{} tables={}→{}",
                        t1.len(),
                        t2.len(),
                        p1,
                        p2,
                        tbl1,
                        tbl2
                    ));
                }
                if let Some(pg1) = pages1 {
                    eng.clear_cache();
                    if let Ok(lay2) = catch_unwind(AssertUnwindSafe(|| eng.layout(&doc2))) {
                        let pg2 = lay2.pages.len();
                        if pg1 == pg2 {
                            pages_exact += 1;
                        } else if show_issues || detailed_issues.len() < 40 {
                            detailed_issues.push(format!("{label}: RT PAGE DRIFT pages={pg1}→{pg2}"));
                        }
                    } else {
                        failures.push(format!("{label}: REOPEN LAYOUT PANIC"));
                    }
                }
            }
            Ok(Err(e)) => {
                failures.push(format!("{label}: REOPEN ERROR: {e}"));
            }
            Err(_) => {
                failures.push(format!("{label}: REOPEN PANIC"));
            }
        }
    }

    let elapsed = t_start.elapsed().as_secs_f64();
    let pct = |n: usize, d: usize| if d == 0 { 0.0 } else { (n as f64 / d as f64) * 100.0 };

    println!("=== Quire DOCX Corpus Audit ({total} files in {elapsed:.2}s) ===");
    println!("  Open OK:             {open_ok:>4}/{total} ({:.1}%)", pct(open_ok, total));
    if run_layout {
        println!("  Layout OK:           {layout_ok:>4}/{open_ok} ({:.1}%)", pct(layout_ok, open_ok));
        if run_pdf {
            println!("  PDF export OK:       {pdf_ok:>4}/{layout_ok} ({:.1}%)", pct(pdf_ok, layout_ok));
        }
    }
    println!("  Save OK:             {save_ok:>4}/{open_ok} ({:.1}%)", pct(save_ok, open_ok));
    println!("  Re-open OK:          {reopen_ok:>4}/{save_ok} ({:.1}%)", pct(reopen_ok, save_ok));
    println!("  RT text+struct 100%: {text_exact:>4}/{reopen_ok} ({:.1}%)", pct(text_exact, reopen_ok));
    if run_layout {
        println!("  RT page-count 100%:  {pages_exact:>4}/{reopen_ok} ({:.1}%)", pct(pages_exact, reopen_ok));
    }
    println!(
        "  Zero NEW errors:     {no_new_save_errors:>4}/{save_ok} ({:.1}%)  [strict clean: {valid_save_clean}/{save_ok}, src clean: {source_clean}/{total}]",
        pct(no_new_save_errors, save_ok)
    );
    println!(
        "  WML element coverage: {handled_tags_seen}/{total_tags_seen} ({:.1}%)",
        pct(handled_tags_seen, total_tags_seen)
    );

    if !save_issue_kinds.is_empty() {
        println!("\n--- Saved DOCX Validation Errors (by kind) ---");
        let mut sorted: Vec<_> = save_issue_kinds.into_iter().collect();
        sorted.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(b.1.1.cmp(&a.1.1)));
        for (kind, (files_n, occ_n, sample)) in sorted {
            println!("  {kind:<18} {:>4} files ({:>5}x)  e.g. {sample}", files_n, occ_n);
        }
    }

    if !special_parts.is_empty() {
        println!("\n--- Special Package Parts Seen ---");
        let mut sorted: Vec<_> = special_parts.into_iter().collect();
        sorted.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(b.1.1.cmp(&a.1.1)));
        for (cat, (files_n, occ_n)) in sorted {
            println!("  {cat:<24} {:>4} files ({:>5} parts)", files_n, occ_n);
        }
    }

    if !unhandled_tags.is_empty() && top_n > 0 {
        println!("\n--- Top {top_n} Unhandled OOXML Elements (ranked by files affected) ---");
        let mut sorted: Vec<_> = unhandled_tags.into_iter().collect();
        sorted.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(b.1.1.cmp(&a.1.1)));
        for (tag, (files_n, occ_n)) in sorted.into_iter().take(top_n) {
            println!("  {tag:<44} {:>4} files ({:>6}x)", files_n, occ_n);
        }
    }

    if !failures.is_empty() {
        println!("\n--- Crashes / Hard Failures ({}) ---", failures.len());
        let limit = if show_issues { failures.len() } else { 20 };
        for f in failures.iter().take(limit) {
            println!("  {f}");
        }
        if failures.len() > limit {
            println!("  ... and {} more (re-run with --show-issues)", failures.len() - limit);
        }
    }

    if !detailed_issues.is_empty() {
        println!("\n--- Sample Validation / Round-Trip Issues ({}) ---", detailed_issues.len());
        let limit = if show_issues { detailed_issues.len() } else { 15 };
        for d in detailed_issues.iter().take(limit) {
            println!("  {d}");
        }
        if detailed_issues.len() > limit {
            println!("  ... and {} more (re-run with --show-issues)", detailed_issues.len() - limit);
        }
    }
}

fn collect_docx(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("docx")) {
            out.push(path.to_path_buf());
        }
        return;
    }
    let Ok(rd) = std::fs::read_dir(path) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_docx(&p, out);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("docx")) {
            out.push(p);
        }
    }
}
