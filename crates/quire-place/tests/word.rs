//! Compares placed lines with the numbers in Word's PDFs and with `tools/word_text.py`.
//!
//! `data/lines.tsv` holds synthetic lines that Word and the model agree on; its format is described
//! in the lab's `export.py`. Point `QUIRE_PLACE_DATA` at the lab's `out/` folder to check
//! every stored case.

use quire_place::hinted::{Face, starting_advance};
use quire_place::marks::{
    Bar, Underlined, double_strikethrough, double_underline, strikethrough, underline,
};
use quire_place::pages::{Paragraph, paginate};
use quire_place::{
    Align, Glyph, Line, LineBox, Spacing, dots, letter_spacing, pdf, place, place_after_tab, snap,
};
use std::path::Path;

fn numbers<T: std::str::FromStr>(s: &str) -> Vec<T> {
    s.split([' ', ','])
        .filter(|v| !v.is_empty())
        .map(|v| v.parse().unwrap_or_else(|_| panic!("number {v}")))
        .collect()
}

fn align(s: &str) -> Align {
    match s {
        "left" => Align::Left,
        "center" => Align::Center,
        "right" => Align::Right,
        "both" => Align::Justify,
        other => panic!("alignment {other}"),
    }
}

fn line(s: &str) -> Line {
    let v: Vec<&str> = s.split(' ').collect();
    Line {
        align: align(v[0]),
        last: v[1] == "1",
        mode15: v[2] == "15",
        width: v[3].parse().unwrap(),
        end: v[4].parse().unwrap(),
    }
}

fn spacing(rule: &str, line: f64) -> Spacing {
    match rule {
        "auto" => Spacing::Multiple(line),
        "atLeast" => Spacing::AtLeast(line),
        "exact" => Spacing::Exact(line),
        other => panic!("rule {other}"),
    }
}

/// `rule line ascent descent gap before`, then whatever follows.
fn line_box(s: &str) -> (LineBox, Vec<f64>) {
    let (rule, rest) = s.split_once(' ').unwrap();
    let v = numbers::<f64>(rest);
    (
        {
            let ascent = v[1] + v[3];
            LineBox::new(ascent, v[2], ascent + v[2], spacing(rule, v[0]), v[4])
        },
        v[5..].to_vec(),
    )
}

#[derive(Default, Debug, PartialEq)]
struct Score {
    lines: usize,
    glyphs: usize,
    baselines: usize,
    exact: usize,
}

/// Every result must equal the model's; what equals Word's is counted.
fn check_lines(data: &str) -> Score {
    let mut score = Score::default();
    let (mut out, mut adjust) = (Vec::new(), Vec::new());
    for row in data.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        let p = numbers::<f64>(&f[0][2..]);
        let page = pdf::Page::new(p[0], p[1]);
        let text = f[3];
        let mut widths = Vec::new();
        let glyphs: Vec<Glyph> = f[4]
            .split(' ')
            .zip(text.chars())
            .map(|(g, c)| {
                let v: Vec<&str> = g.split(',').collect();
                widths.push(v[2].parse().unwrap());
                Glyph {
                    exact: v[0].parse().unwrap(),
                    native: v[1].parse().unwrap(),
                    space: c == ' ',
                }
            })
            .collect();

        let shift = place(&glyphs, &line(f[1]), &mut out);
        let (shape, rest) = line_box(f[2]);
        let baseline = shape.baseline(rest[1], rest[0]);
        let model: Vec<&str> = f[8].split(' ').collect();
        assert_eq!(out, numbers::<i32>(f[9]), "advances of {text:?}");
        assert_eq!(
            (shift.to_string().as_str(), baseline.to_string().as_str()),
            (model[0], model[1]),
            "{text:?}"
        );
        assert_eq!(page.y(baseline), model[2], "{text:?}");

        let y_right = page.y(baseline) == f[6];
        let mut right = y_right;
        let (mut x, mut at) = (dots(p[2] / 2.4) + dots(p[3] / 2.4) + shift, 0);
        for (word, model) in f[5].split(';').zip(f[10].split(';')) {
            // Word: glyphs, em, x, Tc, adjustments. Model: x, Tc, adjustments.
            let (w, m): (Vec<&str>, Vec<&str>) =
                (word.split(' ').collect(), model.split(' ').collect());
            let n: usize = w[0].parse().unwrap();
            let tc = pdf::text_op(
                &widths[at..at + n],
                &out[at..at + n],
                pdf::points_f32(w[1].parse().unwrap()),
                &mut adjust,
            );
            assert_eq!(
                (page.x(x).as_str(), &adjust),
                (m[0], &numbers(m[2])),
                "{text:?}"
            );
            assert_eq!(
                pdf::number(tc as f64, 3).parse::<f64>(),
                m[1].parse(),
                "{text:?}"
            );
            let spaced = n < 2 || pdf::number(tc as f64, 3).parse::<f64>() == w[3].parse();
            right &= page.x(x) == w[2] && adjust == numbers::<i32>(w[4]) && spaced;
            x += out[at..at + n].iter().sum::<i32>();
            at += n;
        }
        score.lines += 1;
        score.glyphs += glyphs.len();
        score.baselines += y_right as usize;
        score.exact += right as usize;
    }
    score
}

/// Single calls recorded while the lab's other checks ran against the model.
fn check_calls(data: &str) -> usize {
    let (mut out, mut adjust) = (Vec::new(), Vec::new());
    for row in data.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        match f[0] {
            "P" => {
                let glyphs: Vec<Glyph> = numbers::<f64>(f[2])
                    .into_iter()
                    .zip(numbers::<i32>(f[3]))
                    .zip(f[4].bytes())
                    .map(|((exact, native), s)| Glyph {
                        exact,
                        native,
                        space: s == b'1',
                    })
                    .collect();
                let shift = place(&glyphs, &line(f[1]), &mut out);
                assert_eq!(
                    (shift.to_string().as_str(), &out),
                    (f[5], &numbers(f[6])),
                    "{row}"
                );
            }
            "K" => {
                let glyphs = numbers::<f64>(f[2]).into_iter().zip(numbers::<i32>(f[3]));
                let glyphs: Vec<Glyph> = glyphs
                    .map(|(exact, native)| Glyph {
                        exact,
                        native,
                        space: false,
                    })
                    .collect();
                let (kind, stop) = f[1].split_once(' ').unwrap();
                let start = place_after_tab(&glyphs, stop.parse().unwrap(), align(kind), &mut out);
                assert_eq!(
                    (start.to_string().as_str(), &out),
                    (f[4], &numbers(f[5])),
                    "{row}"
                );
            }
            "B" => {
                let (shape, at, want) =
                    (line_box(f[1]).0, numbers::<f64>(f[2]), numbers::<f64>(f[3]));
                assert_eq!(
                    (shape.baseline(at[0], at[1]) as f64, shape.height()),
                    (want[0], want[1]),
                    "{row}"
                );
            }
            "T" => {
                let tc = pdf::text_op(
                    &numbers(f[1]),
                    &numbers(f[2]),
                    pdf::points_f32(f[3].parse().unwrap()),
                    &mut adjust,
                );
                assert_eq!(adjust, numbers::<i32>(f[5]), "{row}");
                assert_eq!(
                    pdf::number(tc as f64, 3).parse::<f64>(),
                    f[4].parse(),
                    "{row}"
                );
            }
            "C" => {
                let v = numbers::<f64>(f[1]);
                let page = pdf::Page::new(v[0], v[1]);
                assert_eq!(
                    format!("{} {}", page.x(v[2] as i32), page.y(v[2] as i32)),
                    f[2],
                    "{row}"
                );
            }
            other => panic!("record {other}"),
        }
    }
    data.lines().count()
}

/// A face's name, its design advances and its differences by em.
type Measured<'a> = (&'a str, Vec<Option<i32>>, Vec<Vec<i32>>);

/// Widths measured on Windows, one row of design advances per face and then one row per em.
/// `full` lists what differs from the rule at every em, otherwise each row has every character's
/// difference from plain rounding. Returns how many widths were compared.
fn check_widths(data: &str, full: bool) -> usize {
    let ranges = [
        32..=126,
        160..=383,
        880..=1023,
        1024..=1119,
        8208..=8230,
        8240..=8250,
        8364..=8364,
        8482..=8482,
    ];
    let chars: Vec<char> = ranges
        .into_iter()
        .flatten()
        .map(|c| char::from_u32(c).unwrap())
        .collect();
    let mut faces: Vec<Measured> = Vec::new();
    for row in data.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        if f[1] == "0" {
            faces.push((
                f[0],
                f[3].split(',').map(|w| w.parse().ok()).collect(),
                vec![Vec::new(); 1001],
            ));
            continue;
        }
        let off = &mut faces.last_mut().unwrap().2[f[1].parse::<usize>().unwrap()];
        if full {
            *off = vec![0; chars.len()];
            for item in f[2].split(',') {
                let (c, d) = item.split_once(':').unwrap();
                off[chars
                    .binary_search(&char::from_u32(c.parse().unwrap()).unwrap())
                    .unwrap()] = d.parse().unwrap();
            }
        } else {
            *off = f[2].split(',').map(|d| d.parse().unwrap_or(0)).collect();
        }
    }
    let mut compared = 0;
    for (name, widths, ems) in &faces {
        let (family, style) = name.split_once('/').unwrap_or((name, ""));
        let face = Face::find(family, style.contains('b'), style.contains('i'));
        for (em, off) in ems.iter().enumerate().skip(8) {
            if off.is_empty() && !full {
                continue;
            }
            for (i, &c) in chars.iter().enumerate() {
                let Some(width) = widths[i] else { continue };
                let rule = if full {
                    starting_advance(None, c, width, 2048, em as i32)
                } else {
                    (width * em as i32 * 2 + 2048) / 4096
                };
                let want = rule + off.get(i).unwrap_or(&0);
                assert_eq!(
                    starting_advance(face, c, width, 2048, em as i32),
                    want,
                    "{name} {c:?} at {em}"
                );
                compared += 1;
            }
        }
    }
    compared
}

/// Lines cut into operations: mode 15, run starts, the line's start and end, the paragraph and Word's cuts.
fn check_operations(data: &str) -> (usize, usize) {
    let right = data.lines().filter(|row| {
        let f: Vec<&str> = row.split('\t').collect();
        let (text, line): (Vec<char>, Vec<usize>) = (f[3].chars().collect(), numbers(f[2]));
        pdf::operations(&text, line[0]..line[1], &numbers(f[1]), f[0] == "1", |_| false)
            == numbers::<usize>(f[4])
    });
    (right.count(), data.lines().count())
}

/// Whole documents: `page-w page-h top height mode`, the line of the empty paragraph that ends
/// them all, the paragraphs (`before after flags lines` and a line's box) and Word's page and baseline for every line.
/// Returns lines, right baselines, documents and documents with every page break right.
fn check_pages(data: &str) -> [usize; 4] {
    let mut score = [0; 4];
    for row in data.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        let p = numbers::<f64>(f[0]);
        let page = pdf::Page::new(p[0], p[1]);
        let boxes: Vec<(Vec<f64>, Vec<LineBox>)> = f[2]
            .split(';')
            .map(|s| {
                let (spacing, shape) = s.split_once('|').unwrap();
                let v = numbers::<f64>(spacing);
                let lines = vec![line_box(shape).0; v[3] as usize];
                (v, lines)
            })
            .collect();
        let mut paragraphs: Vec<Paragraph> = boxes
            .iter()
            .map(|(v, lines)| {
                let flag = |bit: u32| v[2] as u32 & bit != 0;
                let (widow_control, keep_lines, keep_next, page_break) =
                    (flag(1), flag(2), flag(4), flag(8));
                Paragraph {
                    lines,
                    before: v[0] / 2.4,
                    after: v[1] / 2.4,
                    widow_control,
                    keep_lines,
                    keep_next,
                    page_break,
                }
            })
            .collect();
        let empty = [line_box(f[1]).0];
        paragraphs.push(Paragraph {
            lines: &empty,
            ..Default::default()
        });
        let mut placed = paginate(&paragraphs, p[3] / 2.4, p[4] == 15.0);
        placed.pop();
        let word: Vec<(usize, &str)> = f[3]
            .split(' ')
            .map(|w| w.split_once(',').unwrap())
            .map(|(n, y)| (n.parse().unwrap(), y))
            .collect();
        assert_eq!(placed.len(), word.len());
        let top = snap(p[2] / 2.4);
        score[0] += placed.len();
        score[1] += placed
            .iter()
            .zip(&word)
            .filter(|(l, w)| l.page == w.0 && page.y(l.line.baseline(top + l.top, l.after)) == w.1)
            .count();
        score[2] += 1;
        score[3] += placed.iter().zip(&word).all(|(l, w)| l.page == w.0) as usize;
    }
    score
}

/// Underlines, strikethrough, highlights (`export_marks.py`) and letter-spaced lines
/// (`export_spaced.py`) that Word printed as the model said.
/// Returns how many rows there were.
fn check_marks(data: &str) -> usize {
    let bars = |b: &[Bar]| b.iter().flat_map(|b| [b.top, b.height]).collect::<Vec<_>>();
    for row in data.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        let (got, want) = match f[0] {
            "H" | "Y" => {
                let (rule, rest) = f[1].split_once(' ').unwrap();
                let v = numbers::<f64>(rest);
                let shape = LineBox::new(v[1], v[2], v[3], spacing(rule, v[0]), v[4]);
                let at = numbers::<f64>(f[2]);
                let y = shape.baseline(at[0], at[1]);
                let (top, bottom) = shape.highlight(at[0], y, at[1]);
                let want = numbers::<i32>(f[3]);
                ([y, top, bottom][..want.len()].to_vec(), want)
            }
            "U" | "D" => {
                let runs: Vec<Underlined> = f[1]
                    .split(';')
                    .map(numbers::<f64>)
                    .map(|v| Underlined {
                        position: v[0],
                        thickness: v[1],
                        em: v[2] as i32,
                        descent: v[3] as i32,
                        width: v[4] as i32,
                    })
                    .collect();
                let got = match f[0] {
                    "U" => bars(&[underline(&runs)]),
                    _ => bars(&double_underline(&runs)),
                };
                (got, numbers(f[2]))
            }
            "S" | "T" => {
                let v = numbers::<f64>(f[1]);
                let got = match f[0] {
                    "S" => bars(&[strikethrough(v[0], v[1], v[2] as i32)]),
                    _ => bars(&double_strikethrough(v[0], v[1], v[2] as i32)),
                };
                (got, numbers(f[2]))
            }
            "X" => {
                let glyphs: Vec<Glyph> = f[2]
                    .split(' ')
                    .map(numbers::<f64>)
                    .map(|v| Glyph {
                        exact: v[0],
                        native: v[1] as i32,
                        space: v[2] == 1.0,
                    })
                    .collect();
                let mut out = Vec::new();
                let shift = place(&glyphs, &line(f[1]), &mut out);
                out.insert(0, shift);
                (out, numbers(f[3]))
            }
            "W" => {
                let glyphs: Vec<Glyph> = f[2]
                    .split(' ')
                    .map(numbers::<f64>)
                    .map(|v| (v[0], v[1] as i32, v[2] == 1.0, letter_spacing(v[3])))
                    .map(|(exact, native, space, more)| Glyph {
                        exact: exact + more.0,
                        native: native + more.1,
                        space,
                    })
                    .collect();
                let mut out = Vec::new();
                let shift = place(&glyphs, &line(f[1]), &mut out);
                out.insert(0, shift);
                (out, numbers(f[3]))
            }
            other => panic!("record {other}"),
        };
        assert_eq!(got, want, "{row}");
    }
    data.lines().count()
}

#[test]
fn stored_marks_match_word() {
    assert!(check_marks(include_str!("data/marks.tsv")) > 80);
}

#[test]
fn stored_spaced_lines_match_word() {
    assert!(check_marks(include_str!("data/spaced.tsv")) > 10);
}

#[test]
fn stored_pages_match_word() {
    let [lines, baselines, documents, right] = check_pages(include_str!("data/pages.tsv"));
    assert!(documents >= 10);
    assert_eq!((baselines, right), (lines, documents));
}

#[test]
fn dashes_and_no_break_spaces_start_new_pdf_operations() {
    // Arial 11 pt, Word's TJ starts. A dash changes the operation even in a single run;
    // accented letters and curly quotes don't.
    for (text, starts) in [
        ("Important—way", &[0, 9, 10][..]),
        ("whole–life", &[0, 5, 6]),
        ("think\u{a0}many.", &[0, 5, 6]),
        ("ab–—cd", &[0, 2, 3, 4]),
        ("abc——de", &[0, 3, 5]),
        ("ab—  cd", &[0, 2, 3, 5]),
        ("abc\u{a0}\u{a0}de", &[0, 3, 5]),
        ("abécd", &[0]),
        ("ab’cd", &[0]),
    ] {
        let chars: Vec<_> = text.chars().collect();
        assert_eq!(pdf::operations(&chars, 0..chars.len(), &[0], true, |_| false), starts);
    }
}

#[test]
fn leading_spaces_print_in_their_own_pdf_operation() {
    // Word's leading-space probes, including the same blanks after a tab and inside a run.
    for mode15 in [false, true] {
        for (text, runs, starts) in [
            (" start00 word text continued.", &[0][..], &[0, 1][..]),
            ("     start01 word text continued.", &[0], &[0, 5]),
            ("Before\t     tab07 word", &[0, 6], &[0, 6, 12]),
            ("Before     inner13 word", &[0], &[0]),
        ] {
            let chars: Vec<_> = text.chars().collect();
            assert_eq!(
                pdf::operations(&chars, 0..chars.len(), runs, mode15, |_| false),
                starts
            );
        }
    }
}

#[test]
fn stored_lines_match_word() {
    let score = check_lines(include_str!("data/lines.tsv"));
    assert!(score.lines > 40);
    assert_eq!((score.baselines, score.exact), (score.lines, score.lines));
}

#[test]
fn every_lab_case_matches_the_model() {
    let Ok(dir) = std::env::var("QUIRE_PLACE_DATA") else {
        return;
    };
    let read = |name| std::fs::read_to_string(Path::new(&dir).join(name)).unwrap();
    println!("against Word: {:?}", check_lines(&read("lines.tsv")));
    println!(
        "lines, right baselines, documents, right page breaks: {:?}",
        check_pages(&read("pages.tsv"))
    );
    println!(
        "calls equal to the model: {}",
        check_calls(&read("calls.tsv"))
    );
    println!("marks equal to Word's: {}", check_marks(&read("marks.tsv")));
    println!(
        "spaced lines equal to Word's: {}",
        check_marks(&read("spaced.tsv"))
    );
    println!(
        "widths equal to Windows': {} and {}",
        check_widths(&read("dw3.tsv"), false),
        check_widths(&read("dw4.tsv"), true)
    );
    println!(
        "lines cut like Word's: {:?}",
        check_operations(&read("operations.tsv"))
    );
    println!(
        "tabbed pieces equal to Word: {}",
        check_calls(&(read("tabs90.tsv") + &read("tabs91.tsv")))
    );
}

#[test]
fn font_em_uses_the_printer_forms_vertical_scale() {
    // Word's A6 landscape direct end formatting sample: 48 pt prints at 48.024 pt.
    let a6 = pdf::Page::new_oriented(8391.0, 5953.0, true);
    assert_eq!(pdf::number(a6.text_size(400).into(), 5), "48.024");
    assert_eq!(pdf::number(a6.text_size(92).into(), 5), "11.04");

    // Word's A5 landscape whitespace sample: the underscore still advances 24 pt.
    let a5 = pdf::Page::new_oriented(11906.0, 8391.0, true);
    let mut adjust = Vec::new();
    let tc = pdf::text_op(&[500; 11], &[200; 11], a5.text_size(400), &mut adjust);
    assert_eq!(pdf::number(tc.into(), 3), "-0.012");
    assert_eq!(adjust, [0; 11]);

    let a4 = pdf::Page::new(11906.0, 16838.0);
    assert_eq!(pdf::number(a4.text_size(4167).into(), 5), "500.11");
}

#[test]
fn text_with_effects_is_sized_from_its_baseline() {
    // Word's 11 and 10 pt lines under a `w14:textOutline` that draws nothing, on A4 (`bf9486024955`).
    let a4 = pdf::Page::new(11906.0, 16838.0);
    assert_eq!(pdf::number(a4.effect_size(92, 687).into(), 5), "11.064");
    assert_eq!(pdf::number(a4.effect_size(92, 874).into(), 5), "11.04");
    assert_eq!(pdf::number(a4.effect_size(83, 3579).into(), 5), "9.984");
    // A group's text box on a landscape page (`FDO74774`), where whole units alone would give 12 pt.
    let landscape = pdf::Page::new_oriented(16838.0, 11906.0, true);
    assert_eq!(pdf::number(landscape.effect_size(100, 373).into(), 5), "12.024");
    assert_eq!(pdf::number(landscape.text_size(100).into(), 5), "12");
}
