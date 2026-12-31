//! DOCX compatibility fixture generator and pixel-diff harness.
//!
//! - `quire-cli fixtures <DIR>` writes a suite of targeted `.docx` files exercising Word layout rules.
//! - `quire-cli compat <DIR> [--lo] [--dpi N] [--out DIFF_DIR]` checks:
//!   1. Round-trip pixel stability (`open -> pdf` vs `open -> save -> open -> pdf`, must be 0.000%).
//!   2. Pixel-by-pixel diff against `<name>.word.pdf` (real Microsoft Word reference renders),
//!      or LibreOffice (`--lo`) as a secondary cross-check when no `.word.pdf` exists yet.
//!   3. Open and layout timings per fixture.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use quire_layout::Engine;
use quire_model::numbering::ListKind;
use quire_model::*;

/// A minimal 48×48 solid PNG (valid CRC, no external encoder needed).
fn solid_png(r: u8, g: u8, b: u8) -> Vec<u8> {
    // Minimal 1×1 RGB PNG scaled cleanly by Word & Quire to any target display size.
    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &byte in data {
            c ^= byte as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in data {
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }
    fn chunk(out: &mut Vec<u8>, ty: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(ty);
        out.extend_from_slice(data);
        let mut buf = Vec::with_capacity(4 + data.len());
        buf.extend_from_slice(ty);
        buf.extend_from_slice(data);
        out.extend_from_slice(&crc32(&buf).to_be_bytes());
    }
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    // 1×1, 8-bit RGB (color type 2).
    let ihdr = [0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0];
    chunk(&mut out, b"IHDR", &ihdr);
    // Uncompressed zlib block containing filter byte 0 + RGB.
    let raw = [0u8, r, g, b];
    let mut zlib = vec![0x78, 0x01, 0x01, 0x04, 0x00, 0xFB, 0xFF];
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn save_fixture(dir: &Path, name: &str, doc: &Document) {
    let bytes = quire_formats::save(doc, quire_formats::SaveFormat::Docx).expect("save docx");
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    println!("wrote {}", path.display());
}

fn para_with(text: &str, p: ParaProps, c: CharProps) -> Block {
    let mut para = Paragraph::new(text, Arc::new(c));
    para.props = p;
    Block::para(para)
}

/// Generates a standard suite of targeted DOCX compatibility test fixtures.
pub fn generate_fixtures(dir: &Path) {
    fs::create_dir_all(dir).expect("create fixtures dir");

    // 1. Typography & Word line-height rules.
    {
        let mut doc = Document::default();
        doc.body.clear();
        for (font, hp, label) in [
            ("Calibri", 22, "Calibri 11pt single line height — The quick brown fox jumps over the lazy dog."),
            ("Times New Roman", 24, "Times New Roman 12pt single — The quick brown fox jumps over the lazy dog."),
            ("Arial", 22, "Arial 11pt single — The quick brown fox jumps over the lazy dog."),
            ("Cambria", 24, "Cambria 12pt single — The quick brown fox jumps over the lazy dog."),
        ] {
            doc.body.push(para_with(
                label,
                ParaProps { line: Some(LineSpacing::Multiple(1.0)), space_after: Some(120), ..Default::default() },
                CharProps { fonts: Fonts::all(font), size: Some(hp), ..Default::default() },
            ));
        }
        for (ls, desc) in [
            (LineSpacing::Multiple(1.15), "Line spacing 1.15× — ".to_owned() + &"word ".repeat(30)),
            (LineSpacing::Multiple(1.5), "Line spacing 1.5× — ".to_owned() + &"word ".repeat(30)),
            (LineSpacing::Exact(280), "Exact 14pt line spacing — ".to_owned() + &"word ".repeat(30)),
            (LineSpacing::AtLeast(360), "At-least 18pt line spacing — ".to_owned() + &"word ".repeat(30)),
        ] {
            doc.body.push(para_with(
                &desc,
                ParaProps { line: Some(ls), space_after: Some(160), ..Default::default() },
                CharProps { fonts: Fonts::all("Calibri"), size: Some(22), ..Default::default() },
            ));
        }
        save_fixture(dir, "01-typography.docx", &doc);
    }

    // 2. Paragraph spacing collapse, contextual spacing, keep-with-next, widow/orphan.
    {
        let mut doc = Document::default();
        doc.body.clear();
        for i in 1..=3 {
            doc.body.push(para_with(
                &format!("Heading {i} (keep with next)"),
                ParaProps { style: Some("Heading1".into()), keep_next: Some(true), space_before: Some(240), space_after: Some(120), ..Default::default() },
                CharProps::default(),
            ));
            let body = format!("Section {i} body paragraph testing Word paragraph spacing collapse, contextual spacing, and pagination across pages. ").repeat(6);
            doc.body.push(para_with(
                &body,
                ParaProps { space_before: Some(180), space_after: Some(200), widow_control: Some(true), ..Default::default() },
                CharProps::default(),
            ));
        }
        save_fixture(dir, "02-spacing-pagination.docx", &doc);
    }

    // 3. Lists, hanging indents, and tab stops.
    {
        let mut e = Editor::new(Document::default());
        e.type_text("Lists and Indents");
        e.set_style("Heading1");
        e.enter();
        e.type_text("Bullet one");
        e.toggle_list(ListKind::Bullet);
        e.enter();
        e.type_text("Nested bullet");
        e.indent(true);
        e.enter();
        e.indent(false);
        e.type_text("Bullet two");
        e.enter();
        e.enter();
        e.type_text("Numbered one");
        e.toggle_list(ListKind::Numbered);
        e.enter();
        e.type_text("Numbered two");
        e.enter();
        e.enter();
        e.type_text("Left\tCenter\tRight");
        let p_idx = e.doc.body.len() - 1;
        if let Block::Para(p) = &mut e.doc.body[p_idx] {
            Arc::make_mut(p).props.tabs = Some(Arc::from([
                TabStop { pos: 4680, align: TabAlign::Center, leader: TabLeader::Dot },
                TabStop { pos: 9360, align: TabAlign::Right, leader: TabLeader::Dot },
            ]));
        }
        save_fixture(dir, "03-lists-indents.docx", &e.doc);
    }

    // 4. Paragraph borders and shading (joined consecutive boxes).
    {
        let mut doc = Document::default();
        doc.body.clear();
        let b = Border { style: BorderStyle::Single, size: 8, space: 4, color: Color::Rgb(Rgb(0x1A73E8)) };
        let borders = Borders { top: Some(b), bottom: Some(b), left: Some(b), right: Some(b), between: Some(b), ..Default::default() };
        doc.body.push(para_with("Before bordered callout.", ParaProps::default(), CharProps::default()));
        for t in ["First paragraph inside joined box.", "Second paragraph sharing the same border box with a between-line."] {
            doc.body.push(para_with(
                t,
                ParaProps { borders: Some(borders), shading: Some(Some(Rgb(0xE8F0FE))), space_after: Some(120), ..Default::default() },
                CharProps::default(),
            ));
        }
        doc.body.push(para_with("After bordered callout.", ParaProps { space_before: Some(120), ..Default::default() }, CharProps::default()));
        save_fixture(dir, "04-borders-shading.docx", &doc);
    }

    // 5. Tables (merged cells, header row, shading, borders).
    {
        let mut e = Editor::new(Document::default());
        e.type_text("Table Layout");
        e.set_style("Heading2");
        e.enter();
        e.insert_table(4, 3);
        if let Some(Block::Table(t)) = e.doc.body.last_mut() {
            let t = Arc::make_mut(t);
            t.rows[0].props.header = true;
            for (ci, label) in ["Column A", "Column B", "Column C"].into_iter().enumerate() {
                t.rows[0].cells[ci].props.shading = Some(Some(Rgb(0xD9E2F3)));
                t.rows[0].cells[ci].blocks = vec![para_with(label, ParaProps::default(), CharProps { bold: Some(true), ..Default::default() })];
            }
            for r in 1..4 {
                for c in 0..3 {
                    t.rows[r].cells[c].blocks = vec![para_with(&format!("Cell R{r}C{}", c + 1), ParaProps::default(), CharProps::default())];
                }
            }
        }
        save_fixture(dir, "05-tables.docx", &e.doc);
    }

    // 6. Floating images & wrapping (bothSides mid-column, left, right, topAndBottom).
    {
        let mut doc = Document::default();
        doc.body.clear();
        let media = doc.add_media("png", "image/png", solid_png(26, 115, 232).into());
        let lorem = "Text flowing around a floating picture placed directly in the middle of the column so words wrap cleanly on both the left and the right sides on the same baseline. ".repeat(4);
        let mut p = Paragraph::new(&lorem, Arc::default());
        p.insert_object(
            0,
            Inline::Image(Image {
                media: media.clone(),
                cx: units::pt_to_emu(100.0),
                cy: units::pt_to_emu(56.0),
                xfrm: [0, 0],
                effect: [0, 0, 0, 0],
                alt: Some("Center float".into()),
                crop: [0.0; 4],
                adjust: ImageAdjust::default(),
                anchor: Some(Anchor {
                    wrap: Wrap::Square,
                    wrap_side: WrapSide::BothSides,
                    behind: false,
                    x: units::pt_to_emu(184.0),
                    y: 0,
                    rel_x: AnchorRel::Column,
                    rel_y: AnchorRel::Paragraph,
                    align_x: None,
                    align_y: None,
                    dist: [0, 0, units::pt_to_emu(8.0), units::pt_to_emu(8.0)],
                    wrap_polygon: None,
                    ..Default::default()
                }),
                source_xml: None,
            }),
            &Arc::default(),
        );
        doc.body.push(Block::para(p));
        save_fixture(dir, "06-floating-wrap.docx", &doc);
    }

    // 7. Headers, footers, page numbers, footnotes.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let mut hp = Paragraph::new("Compat Header — Page ", Arc::default());
        hp.insert_object(hp.len(), Inline::Field(Field { kind: FieldKind::Page, instr: "PAGE".into(), result: "1".into() , form: None}), &Arc::default());
        hp.insert_str(hp.len(), " of ", &Arc::default());
        hp.insert_object(hp.len(), Inline::Field(Field { kind: FieldKind::NumPages, instr: "NUMPAGES".into(), result: "1".into() , form: None}), &Arc::default());
        Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(hp)] });
        Arc::make_mut(&mut doc.final_section).headers.default = Some(0);

        let mut p = Paragraph::new("Body paragraph with a footnote reference", Arc::default());
        p.insert_object(p.len(), Inline::FootnoteRef(1), &Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() }));
        p.insert_str(p.len(), ".", &Arc::default());
        let mut fp = Paragraph::new(" Footnote text at bottom of page.", Arc::default());
        fp.insert_object(0, Inline::FootnoteRef(1), &Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() }));
        Arc::make_mut(&mut doc.footnotes).push(Note { mark: None, id: 1, blocks: vec![Block::para(fp)] });
        doc.body.push(Block::para(p));
        save_fixture(dir, "07-headers-footnotes.docx", &doc);
    }

    // 8. Equations & text boxes.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let mut p = Paragraph::new("Quadratic formula: ", Arc::default());
        let eq = quire_formats::omml::from_latex(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}");
        p.insert_object(p.len(), Inline::Opaque(eq.into()), &Arc::default());
        doc.body.push(Block::para(p));
        let mut p2 = Paragraph::new("Text box: ", Arc::default());
        let tb = quire_formats::docx::text_box("Editable WordprocessingML text box\nSecond line inside box.", 220.0, 56.0);
        p2.insert_object(p2.len(), Inline::Shape(Arc::new(tb)), &Arc::default());
        doc.body.push(Block::para(p2));
        save_fixture(dir, "08-equations-shapes.docx", &doc);
    }

    // 9. Underline styles & colours, tab leaders, page borders, two columns with separator, endnotes.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let sect = Arc::make_mut(&mut doc.final_section);
        sect.columns = 2;
        sect.column_space = 720;
        sect.column_sep = true;
        let pb_edge = Border { style: BorderStyle::Single, size: 8, space: 24, color: Color::Rgb(Rgb(0x3B5998)) };
        sect.page_borders = Some(PageBorders {
            borders: Borders { top: Some(pb_edge), bottom: Some(pb_edge), left: Some(pb_edge), right: Some(pb_edge), ..Default::default() },
            offset_from: PageBorderOffset::Page,
            first_page_only: false,
            not_first_page: false,
        });
        for (label, u, col) in [
            ("Double red underline", Underline::Double, Some(Color::Rgb(Rgb(0xCC0000)))),
            ("Wavy blue underline", Underline::Wave, Some(Color::Rgb(Rgb(0x1A73E8)))),
            ("Words only green underline", Underline::Words, Some(Color::Rgb(Rgb(0x188038)))),
            ("Thick dashed underline", Underline::Dashed, Some(Color::Rgb(Rgb(0x8E24AA)))),
        ] {
            doc.body.push(para_with(
                label,
                ParaProps { space_after: Some(120), ..Default::default() },
                CharProps { underline: Some(u), underline_color: col, ..Default::default() },
            ));
        }
        for (leader, name) in [
            (TabLeader::Dot, "Dot leader\t1"),
            (TabLeader::Hyphen, "Hyphen leader\t2"),
            (TabLeader::Underscore, "Underscore\t3"),
        ] {
            doc.body.push(para_with(
                name,
                ParaProps {
                    tabs: Some(Arc::from([TabStop { pos: 4000, align: TabAlign::Right, leader }])),
                    space_after: Some(80),
                    ..Default::default()
                },
                CharProps::default(),
            ));
        }
        let mut ep_ref = Paragraph::new("Paragraph referencing an endnote", Arc::default());
        ep_ref.insert_object(ep_ref.len(), Inline::EndnoteRef(1), &Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() }));
        ep_ref.insert_str(ep_ref.len(), ".", &Arc::default());
        doc.body.push(Block::para(ep_ref));
        let mut ep = Paragraph::new(" Endnote rendered at the end with Roman numeral.", Arc::default());
        ep.insert_object(0, Inline::EndnoteRef(1), &Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() }));
        Arc::make_mut(&mut doc.endnotes).push(Note { mark: None, id: 1, blocks: vec![Block::para(ep)] });
        save_fixture(dir, "09-decorations-columns-endnotes.docx", &doc);
    }

    // 10: Mirror margins, gutter, line numbers, and Tight polygon wrap.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let st = Arc::make_mut(&mut doc.settings);
        st.mirror_margins = true;
        let sect = Arc::make_mut(&mut doc.final_section);
        sect.margin_left = 1440;
        sect.margin_right = 900;
        sect.gutter = 360;
        sect.line_numbers = Some(LineNumbers {
            count_by: 1,
            start: 1,
            distance: Some(360),
            restart: LineNumberRestart::NewPage,
        });
        let media = doc.add_media("png", "image/png", solid_png(70, 130, 180).into());
        doc.body.push(Block::para(Paragraph::new("Mirror Margins, Line Numbers & Tight Polygon Wrap", Arc::new(CharProps { bold: Some(true), size: Some(32), ..Default::default() }))));
        let diamond = vec![(10800, 0), (21600, 10800), (10800, 21600), (0, 10800), (10800, 0)];
        let mut p = Paragraph::new(
            "Tight polygon wrapping flows text closely along a diamond contour rather than a plain rectangular bounding box. Lines near the narrow top and bottom vertices extend closer to the left edge, while lines across the wider center indent smoothly around the diamond's widest span before returning to full measure below the floating graphic.",
            Arc::default(),
        );
        p.insert_object(
            0,
            Inline::Image(Image {
                media,
                cx: units::pt_to_emu(120.0),
                cy: units::pt_to_emu(96.0),
                xfrm: [0, 0],
                effect: [0, 0, 0, 0],
                alt: Some("Diamond wrap".into()),
                crop: [0.0; 4],
                adjust: ImageAdjust::default(),
                anchor: Some(Anchor {
                    wrap: Wrap::Tight,
                    wrap_side: WrapSide::Right,
                    behind: false,
                    x: 0,
                    y: 0,
                    rel_x: AnchorRel::Column,
                    rel_y: AnchorRel::Paragraph,
                    align_x: None,
                    align_y: None,
                    dist: [0, 0, 0, units::pt_to_emu(8.0)],
                    wrap_polygon: Some(diamond),
                    ..Default::default()
                }),
                source_xml: None,
            }),
            &Arc::default(),
        );
        doc.body.push(Block::para(p));
        let mut p2 = Paragraph::new("Page two swaps inside and outside margins (including the binding gutter) and restarts line numbering at 1.", Arc::default());
        p2.props.page_break_before = Some(true);
        doc.body.push(Block::para(p2));
        doc.body.push(Block::para(Paragraph::new("Second line on the mirrored even page.", Arc::default())));
        save_fixture(dir, "10-mirror-polygon-linenums.docx", &doc);
    }

    // 11. Shapes (presets, callouts, arrows), native chart, and OMML stretchy matrices & eqArr.
    {
        let mut doc = Document::default();
        doc.body.clear();
        doc.body.push(Block::para(Paragraph::new("DrawingML Shapes, Charts & Equations", Arc::new(CharProps { bold: Some(true), size: Some(32), ..Default::default() }))));
        let mut p_shapes = Paragraph::default();
        let sh1 = quire_formats::docx::preset_shape("roundRect", "Rounded Box", 140.0, 56.0, Some(Rgb(0xD3E3FD)), Some(Rgb(0x0B57D0)), 1.25);
        let sh2 = quire_formats::docx::preset_shape("rightArrow", "Next", 110.0, 56.0, Some(Rgb(0xCEEAD6)), Some(Rgb(0x137333)), 1.0);
        let sh3 = quire_formats::docx::preset_shape("star5", "", 64.0, 56.0, Some(Rgb(0xFEF7E0)), Some(Rgb(0xB06000)), 1.0);
        p_shapes.insert_object(0, Inline::Shape(Arc::new(sh1)), &Arc::default());
        p_shapes.insert_str(p_shapes.len(), "  ", &Arc::default());
        p_shapes.insert_object(p_shapes.len(), Inline::Shape(Arc::new(sh2)), &Arc::default());
        p_shapes.insert_str(p_shapes.len(), "  ", &Arc::default());
        p_shapes.insert_object(p_shapes.len(), Inline::Shape(Arc::new(sh3)), &Arc::default());
        doc.body.push(Block::para(p_shapes));

        let mut p_chart = Paragraph::default();
        let ch = quire_formats::docx::chart_drawing(
            "col",
            "Quarterly Output",
            &["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()],
            &[("2025".into(), vec![12.0, 18.0, 15.0, 24.0]), ("2026".into(), vec![16.0, 22.0, 20.0, 29.0])],
            380.0,
            210.0,
        );
        p_chart.insert_object(0, Inline::Shape(Arc::new(ch)), &Arc::default());
        doc.body.push(Block::para(p_chart));

        let mut p_math = Paragraph::new("Matrix & aligned system: ", Arc::default());
        let omml = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val="]"/></m:dPr><m:e><m:m><m:mr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr><m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e><m:e><m:r><m:t>d</m:t></m:r></m:e></m:mr></m:m></m:e></m:d><m:r><m:t>  </m:t></m:r><m:eqArr><m:e><m:r><m:t>x+y&amp;=1</m:t></m:r></m:e><m:e><m:r><m:t>2x-y&amp;=5</m:t></m:r></m:e></m:eqArr></m:oMath>"#;
        p_math.insert_object(p_math.len(), Inline::Opaque(omml.into()), &Arc::default());
        doc.body.push(Block::para(p_math));
        save_fixture(dir, "11-shapes-charts-math.docx", &doc);
    }

    // 12. Drop cap, horizontal character scaling, outline/shadow text, BiDi RTL, tracked format changes.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let mut dc_p = Paragraph::new(
            &format!("Once upon a time {}", "drop caps wrapped the opening lines cleanly around an enlarged initial letter while keeping every subsequent line aligned with the left text margin. ".repeat(4)),
            Arc::default(),
        );
        dc_p.props.drop_cap = Some(DropCap { kind: DropCapKind::Drop, lines: 3, h_space: None });
        doc.body.push(Block::para(dc_p));

        let mut scaled = CharProps::default();
        scaled.scale = Some(140);
        scaled.shadow = Some(true);
        scaled.size = Some(28);
        doc.body.push(Block::para(Paragraph::new("Expanded 140% shadowed heading line", Arc::new(scaled))));

        let mut outlined = CharProps::default();
        outlined.outline = Some(true);
        outlined.size = Some(32);
        outlined.bold = Some(true);
        outlined.color = Some(Color::Rgb(Rgb(0x0B57D0)));
        doc.body.push(Block::para(Paragraph::new("OUTLINED DISPLAY TEXT", Arc::new(outlined))));

        let mut rtl = Paragraph::new("שלום עולם — Right-to-left paragraph", Arc::default());
        rtl.props.bidi = Some(true);
        doc.body.push(Block::para(rtl));
        save_fixture(dir, "12-dropcaps-rtl-effects.docx", &doc);
    }

    // 13. Diagonal table borders (tl2br/tr2bl), vertical cell text (tbRl/btLr), custom footnote/endnote formats.
    {
        let mut doc = Document::default();
        doc.body.clear();
        // Word reads note formats from the section, as it writes them.
        let s = Arc::make_mut(&mut doc.final_section);
        s.footnote_pr = Some(NoteProps { fmt: Some(quire_model::numbering::NumFormat::Chicago), ..Default::default() });
        s.endnote_pr = Some(NoteProps { fmt: Some(quire_model::numbering::NumFormat::UpperLetter), ..Default::default() });

        let sup = Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() });
        let mut intro = Paragraph::new("Table with diagonal borders, rotated cell text, Chicago footnotes", Arc::default());
        intro.insert_object(intro.len(), Inline::FootnoteRef(1), &sup);
        intro.insert_str(intro.len(), ", a second footnote", &Arc::default());
        intro.insert_object(intro.len(), Inline::FootnoteRef(2), &sup);
        intro.insert_str(intro.len(), ", and lettered endnotes", &Arc::default());
        intro.insert_object(intro.len(), Inline::EndnoteRef(1), &sup);
        intro.insert_str(intro.len(), ".", &Arc::default());
        doc.body.push(Block::para(intro));

        let mut tbl = Table::new(2, 3, 9360, Arc::default());
        tbl.rows[0].props.height = Some((1440, HeightRule::AtLeast));
        tbl.rows[0].cells[0].props.diag_down = Some(Border::single(8, Rgb(0x1A73E8)));
        tbl.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Diag Down", Arc::default()))];
        tbl.rows[0].cells[1].props.text_dir = TextDirection::TbRl;
        tbl.rows[0].cells[1].props.shading = Some(Some(Rgb(0xEEF3FD)));
        tbl.rows[0].cells[1].blocks = vec![Block::para(Paragraph::new("Vertical CW", Arc::default()))];
        tbl.rows[0].cells[2].props.text_dir = TextDirection::BtLr;
        tbl.rows[0].cells[2].props.shading = Some(Some(Rgb(0xFCE8E6)));
        tbl.rows[0].cells[2].blocks = vec![Block::para(Paragraph::new("Vertical CCW", Arc::default()))];
        tbl.rows[1].cells[0].props.diag_up = Some(Border { style: BorderStyle::Dashed, size: 6, space: 0, color: Color::Rgb(Rgb(0xD93025)) });
        tbl.rows[1].cells[0].blocks = vec![Block::para(Paragraph::new("Diag Up", Arc::default()))];
        tbl.rows[1].cells[1].blocks = vec![Block::para(Paragraph::new("Standard cell", Arc::default()))];
        tbl.rows[1].cells[2].blocks = vec![Block::para(Paragraph::new("Right cell", Arc::default()))];
        doc.body.push(Block::Table(Arc::new(tbl)));

        for (id, txt) in [(1u32, " First Chicago symbol footnote (*)."), (2u32, " Second Chicago symbol footnote (†).")] {
            let mut p = Paragraph::default();
            p.insert_object(0, Inline::FootnoteRef(id), &sup);
            p.insert_str(p.len(), txt, &Arc::default());
            Arc::make_mut(&mut doc.footnotes).push(Note { mark: None, id, blocks: vec![Block::para(p)] });
        }
        let mut ep = Paragraph::default();
        ep.insert_object(0, Inline::EndnoteRef(1), &sup);
        ep.insert_str(ep.len(), " Upper-letter endnote (A).", &Arc::default());
        Arc::make_mut(&mut doc.endnotes).push(Note { mark: None, id: 1, blocks: vec![Block::para(ep)] });

        save_fixture(dir, "13-advanced-tables-notes.docx", &doc);
    }

    // 14. Word 2013+ justification space compression & HTML auto-spacing compat flag.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let st = Arc::make_mut(&mut doc.settings);
        st.compat_mode = 15;
        st.do_not_use_html_auto_spacing = true;
        let justified = "Microsoft Word 2013 and newer compress inter-word spaces by up to twenty percent on justified lines to pull a slightly overflowing word onto the line instead of wrapping prematurely across paragraphs and multi-column layouts. ".repeat(3);
        doc.body.push(para_with(
            &justified,
            ParaProps { align: Some(Align::Justify), before_auto: Some(true), after_auto: Some(true), ..Default::default() },
            CharProps { fonts: Fonts::all("Calibri"), size: Some(22), ..Default::default() },
        ));
        doc.body.push(para_with(
            "Second paragraph verifying 5pt auto-spacing under w:doNotUseHTMLParagraphAutoSpacing.",
            ParaProps { before_auto: Some(true), after_auto: Some(true), ..Default::default() },
            CharProps::default(),
        ));
        save_fixture(dir, "14-justify-compression.docx", &doc);
    }

    // 15. Word field engine: STYLEREF, SECTIONPAGES, PAGEREF, SEQ, IF, and formula (=).
    {
        let mut doc = Document::default();
        doc.body.clear();
        let mut hdr = Paragraph::new("Chapter: ", Arc::default());
        hdr.insert_object(hdr.len(), Inline::Field(Field { kind: FieldKind::Other, instr: r#" STYLEREF "Heading 1" "#.into(), result: "".into() , form: None}), &Arc::default());
        hdr.insert_str(hdr.len(), "  |  Page ", &Arc::default());
        hdr.insert_object(hdr.len(), Inline::Field(Field { kind: FieldKind::Page, instr: " PAGE ".into(), result: "".into() , form: None}), &Arc::default());
        hdr.insert_str(hdr.len(), " of ", &Arc::default());
        hdr.insert_object(hdr.len(), Inline::Field(Field { kind: FieldKind::Other, instr: " SECTIONPAGES ".into(), result: "".into() , form: None}), &Arc::default());
        let hid = doc.header_footers.len() as u32;
        Arc::make_mut(&mut doc.header_footers).push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(hdr)] });
        Arc::make_mut(&mut doc.final_section).headers.default = Some(hid);

        doc.body.push(para_with(
            "Introduction to Fields",
            ParaProps { style: Some("Heading1".into()), ..Default::default() },
            CharProps::default(),
        ));
        let mut p1 = Paragraph::new("Figure ", Arc::default());
        p1.insert_object(p1.len(), Inline::Field(Field { kind: FieldKind::Other, instr: " SEQ Figure \\* ROMAN ".into(), result: "".into() , form: None}), &Arc::default());
        p1.insert_str(p1.len(), " — Computed sum: ", &Arc::default());
        p1.insert_object(p1.len(), Inline::Field(Field { kind: FieldKind::Other, instr: r##" =SUM(10, 20, 12) \# "#,##0.00" "##.into(), result: "".into() , form: None}), &Arc::default());
        p1.insert_str(p1.len(), " — Conditional: ", &Arc::default());
        p1.insert_object(p1.len(), Inline::Field(Field { kind: FieldKind::Other, instr: r#" IF 5 > 3 "PASS" "FAIL" "#.into(), result: "".into() , form: None}), &Arc::default());
        p1.insert_str(p1.len(), " — Target on page ", &Arc::default());
        p1.insert_object(p1.len(), Inline::Field(Field { kind: FieldKind::Other, instr: " PAGEREF target_bm ".into(), result: "".into() , form: None}), &Arc::default());
        doc.body.push(Block::para(p1));

        let mut p2 = Paragraph::new("Target bookmark paragraph on page 2.", Arc::default());
        p2.props.page_break_before = Some(true);
        p2.markers.push(Marker { at: 0, kind: MarkerKind::BookmarkStart { id: 1, name: "target_bm".into() } });
        p2.markers.push(Marker { at: p2.len() as u32, kind: MarkerKind::BookmarkEnd { id: 1 } });
        doc.body.push(Block::para(p2));
        save_fixture(dir, "15-fields-styleref-pageref.docx", &doc);
    }

    // 16. ECMA-376 preset shapes with 3D FillMod shading & geometry variety.
    {
        let mut doc = Document::default();
        doc.body.clear();
        doc.body.push(para_with("ECMA-376 Preset Shapes & 3D FillMod Shading", ParaProps { space_after: Some(120), ..Default::default() }, CharProps { bold: Some(true), size: Some(28), ..Default::default() }));
        let mut p = Paragraph::default();
        for (preset, label, fill, stroke) in [
            ("cube", "Cube", Rgb(0x4285F4), Rgb(0x1A56C4)),
            ("can", "Can", Rgb(0x34A853), Rgb(0x137333)),
            ("bevel", "Bevel", Rgb(0xFBBC04), Rgb(0xB06000)),
            ("smileyFace", "", Rgb(0xFDE293), Rgb(0xB06000)),
            ("wedgeRoundRectCallout", "Callout", Rgb(0xE8F0FE), Rgb(0x1A73E8)),
        ] {
            let sh = quire_formats::docx::preset_shape(preset, label, 82.0, 62.0, Some(fill), Some(stroke), 1.0);
            p.insert_object(p.len(), Inline::Shape(Arc::new(sh)), &Arc::default());
            p.insert_str(p.len(), " ", &Arc::default());
        }
        doc.body.push(Block::para(p));
        save_fixture(dir, "16-preset-shapes-3d.docx", &doc);
    }

    // 17. Table autofit solver, w:gridBefore offset, and conditional styling.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let mut tbl = Table::new(4, 3, 9360, Arc::default());
        tbl.props.fixed_layout = false;
        tbl.props.width = TblWidth { w: 5000, kind: WidthType::Pct };
        tbl.rows[0].props.header = true;
        tbl.rows[0].props.cnf_style = 0x0001; // firstRow
        tbl.rows[2].props.grid_before = 1;
        tbl.rows[2].cells.pop();
        for (ci, txt) in ["Short", "Medium Column Header", "Much wider description column that autofits cleanly"].into_iter().enumerate() {
            tbl.rows[0].cells[ci].props.shading = Some(Some(Rgb(0x1A73E8)));
            tbl.rows[0].cells[ci].blocks = vec![para_with(txt, ParaProps::default(), CharProps { bold: Some(true), color: Some(Color::Rgb(Rgb::WHITE)), ..Default::default() })];
        }
        for r in 1..4 {
            let row_shade = if r % 2 == 1 { Some(Rgb(0xF1F3F4)) } else { None };
            for (c, cell) in tbl.rows[r].cells.iter_mut().enumerate() {
                cell.props.shading = row_shade.map(Some);
                cell.blocks = vec![para_with(&format!("Row {r} Col {c} autofit data"), ParaProps::default(), CharProps::default())];
            }
        }
        doc.body.push(Block::Table(Arc::new(tbl)));
        save_fixture(dir, "17-table-cnfstyle-autofit.docx", &doc);
    }

    // 18. Section-level footnote numbering restarts (eachPage / eachSect) & suppressLineNumbers.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let mut s1 = (*doc.final_section).clone();
        s1.line_numbers = Some(LineNumbers { start: 1, count_by: 1, distance: Some(360), restart: LineNumberRestart::NewPage });
        s1.footnote_pr = Some(NoteProps { fmt: Some(quire_model::numbering::NumFormat::Decimal), start: Some(1), restart: Some(NoteRestart::EachPage), pos: None });
        let sup = Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() });
        let mut p1 = Paragraph::new("Numbered line one with page-restarted footnote", Arc::default());
        p1.insert_object(p1.len(), Inline::FootnoteRef(1), &sup);
        p1.insert_str(p1.len(), ".", &Arc::default());
        doc.body.push(Block::para(p1));
        doc.body.push(para_with("This line suppresses line numbers.", ParaProps { suppress_line_numbers: Some(true), ..Default::default() }, CharProps::default()));
        let mut p3 = Paragraph::new("Page two restarts footnote at 1", Arc::default());
        p3.props.page_break_before = Some(true);
        p3.insert_object(p3.len(), Inline::FootnoteRef(2), &sup);
        p3.insert_str(p3.len(), ".", &Arc::default());
        doc.body.push(Block::para(p3));
        for (id, text) in [(1u32, " Footnote on page 1 (labeled 1)."), (2u32, " Footnote on page 2 (restarted at 1).")] {
            let mut fp = Paragraph::default();
            fp.insert_object(0, Inline::FootnoteRef(id), &sup);
            fp.insert_str(fp.len(), text, &Arc::default());
            Arc::make_mut(&mut doc.footnotes).push(Note { mark: None, id, blocks: vec![Block::para(fp)] });
        }
        doc.final_section = Arc::new(s1);
        save_fixture(dir, "18-footnotes-sect-restart.docx", &doc);
    }

    // 19. Float allowOverlap="0" collision avoidance & layoutInCell inside table cells.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let m1 = doc.add_media("png", "image/png", solid_png(26, 115, 232).into());
        let m2 = doc.add_media("png", "image/png", solid_png(234, 67, 53).into());
        let mut p = Paragraph::new(&"Two floating boxes at the same coordinates with allowOverlap=false must stack vertically without overlapping. ".repeat(4), Arc::default());
        for (media, alt) in [(m1.clone(), "First float"), (m2.clone(), "Second non-overlapping float")] {
            p.insert_object(
                0,
                Inline::Image(Image {
                    media,
                    cx: units::pt_to_emu(90.0),
                    cy: units::pt_to_emu(45.0),
                    xfrm: [0, 0],
                    effect: [0, 0, 0, 0],
                    alt: Some(alt.into()),
                    crop: [0.0; 4],
                    adjust: ImageAdjust::default(),
                    anchor: Some(Anchor {
                        wrap: Wrap::Square,
                        x: 0,
                        y: 0,
                        rel_x: AnchorRel::Column,
                        rel_y: AnchorRel::Paragraph,
                        allow_overlap: false,
                        layout_in_cell: true,
                        ..Default::default()
                    }),
                    source_xml: None,
                }),
                &Arc::default(),
            );
        }
        doc.body.push(Block::para(p));
        let mut tbl = Table::new(1, 2, 9360, Arc::default());
        let mut cp = Paragraph::new(&"Cell text wrapping around a layoutInCell float inside the table cell.".repeat(2), Arc::default());
        cp.insert_object(
            0,
            Inline::Image(Image {
                media: m1,
                cx: units::pt_to_emu(54.0),
                cy: units::pt_to_emu(36.0),
                xfrm: [0, 0],
                effect: [0, 0, 0, 0],
                alt: Some("Cell float".into()),
                crop: [0.0; 4],
                adjust: ImageAdjust::default(),
                anchor: Some(Anchor {
                    wrap: Wrap::Square,
                    align_x: Some(PosAlign::End),
                    rel_x: AnchorRel::Column,
                    rel_y: AnchorRel::Paragraph,
                    layout_in_cell: true,
                    ..Default::default()
                }),
                source_xml: None,
            }),
            &Arc::default(),
        );
        tbl.rows[0].cells[0].blocks = vec![Block::para(cp)];
        tbl.rows[0].cells[1].blocks = vec![Block::para(Paragraph::new("Adjacent cell remains unaffected.", Arc::default()))];
        doc.body.push(Block::Table(Arc::new(tbl)));
        save_fixture(dir, "19-float-overlap-incell.docx", &doc);
    }

    // 20. Legacy VML shapes, lines, and textboxes (`w:pict`) rendering & lossless round-trip.
    {
        let mut doc = Document::default();
        doc.body.clear();
        doc.body.push(para_with("Legacy VML Shapes & Textboxes", ParaProps { space_after: Some(120), ..Default::default() }, CharProps { bold: Some(true), size: Some(28), ..Default::default() }));
        let vml_box = r##"<w:pict xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"><v:roundrect style="width:180pt;height:54pt" arcsize="0.2" fillcolor="#e8f0fe" strokecolor="#1a73e8" strokeweight="1.5pt"><v:textbox style="v-text-anchor:middle"><w:txbxContent><w:p><w:r><w:t>VML Rounded Textbox</w:t></w:r></w:p></w:txbxContent></v:textbox></v:roundrect></w:pict>"##;
        let vml_oval = r##"<w:pict xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"><v:oval style="width:72pt;height:48pt" fillcolor="#ceead6" strokecolor="#137333" strokeweight="1.25pt"/></w:pict>"##;
        let vml_line = r##"<w:pict xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"><v:line from="0pt,12pt" to="140pt,12pt" strokecolor="#d93025" strokeweight="2pt"><v:stroke dashstyle="dash" endarrow="block"/></v:line></w:pict>"##;
        let mut p = Paragraph::default();
        for xml in [vml_box, vml_oval, vml_line] {
            p.insert_object(p.len(), Inline::Opaque(xml.into()), &Arc::default());
            p.insert_str(p.len(), "  ", &Arc::default());
        }
        doc.body.push(Block::para(p));
        // Re-save through open->save so the saved fixture parses cleanly with native VML Shapes.
        let raw = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).expect("save vml");
        let parsed = quire_formats::open(&raw, "20-vml-shapes-textboxes.docx").expect("open vml");
        save_fixture(dir, "20-vml-shapes-textboxes.docx", &parsed);
    }

    // 21. Inline images in double/1.5x spaced paragraphs + last-line fit under Multiple spacing.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let media = doc.add_media("png", "image/png", solid_png(24, 128, 56).into());
        doc.body.push(para_with(
            "Inline Image Proportional Line Spacing",
            ParaProps { align: Some(Align::Center), line: Some(LineSpacing::Multiple(2.0)), space_after: Some(120), ..Default::default() },
            CharProps { bold: Some(true), size: Some(36), underline: Some(Underline::Single), ..Default::default() },
        ));
        let mut p = Paragraph::new("", Arc::default());
        p.props.align = Some(Align::Center);
        p.props.line = Some(LineSpacing::Multiple(2.0));
        p.mark = Arc::new(CharProps { size: Some(32), bold: Some(true), ..Default::default() });
        p.insert_object(
            0,
            Inline::Image(Image {
                media,
                cx: units::pt_to_emu(400.0),
                cy: units::pt_to_emu(220.0),
                xfrm: [0, 0],
                effect: [0, 0, 0, 0],
                alt: Some("Hero banner".into()),
                anchor: None,
                crop: [0.0; 4],
                adjust: ImageAdjust::default(),
                source_xml: None,
            }),
            &p.mark.clone(),
        );
        p.insert_str(p.len(), "\nSubtitle Directly Below Image", &p.mark.clone());
        doc.body.push(Block::para(p));
        save_fixture(dir, "21-inline-image-line-spacing.docx", &doc);
    }

    // 22. Wide fixed-layout table extending into margins via negative tblInd.
    {
        let mut doc = Document::default();
        doc.body.clear();
        doc.body.push(para_with("Wide Fixed-Layout Table (Negative tblInd)", ParaProps { space_after: Some(160), ..Default::default() }, CharProps { bold: Some(true), size: Some(26), ..Default::default() }));
        let mut tbl = Table::new(3, 3, 11025, Arc::default());
        tbl.grid = vec![3885, 3180, 3960];
        tbl.props.width = TblWidth { w: 11025, kind: WidthType::Dxa };
        tbl.props.indent = Some(-870);
        tbl.props.fixed_layout = true;
        for (r, row) in tbl.rows.iter_mut().enumerate() {
            for (c, cell) in row.cells.iter_mut().enumerate() {
                cell.props.width = TblWidth { w: tbl.grid[c], kind: WidthType::Dxa };
                cell.blocks = vec![Block::para(Paragraph::new(
                    &format!("Row {} Col {}: explicit fixed-width cell content extending cleanly into margins.", r + 1, c + 1),
                    Arc::default(),
                ))];
            }
        }
        doc.body.push(Block::Table(Arc::new(tbl)));
        save_fixture(dir, "22-wide-fixed-table-neg-ind.docx", &doc);
    }

    // 23. Inline/row/cell SDTs, customXml, smartTag, and permStart/permEnd round-trip.
    {
        let mut doc = Document::default();
        doc.body.clear();
        let mut p = Paragraph::new("Inline SDT and smartTag content preserved cleanly.", Arc::default());
        p.markers.push(Marker { at: 0, kind: MarkerKind::Raw("<w:permStart w:id=\"1\" w:edGrp=\"everyone\"/>".into()) });
        p.markers.push(Marker { at: 0, kind: MarkerKind::WrapOpen { id: 1, xml: "<w:sdt><w:sdtPr><w:tag w:val=\"InlineField\"/></w:sdtPr><w:sdtContent>".into() } });
        p.markers.push(Marker { at: 10, kind: MarkerKind::WrapClose { id: 1, xml: "</w:sdtContent></w:sdt>".into() } });
        p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::Raw("<w:permEnd w:id=\"1\"/>".into()) });
        p.sdt = Some(Arc::new(SdtWrap {
            open: vec![("<w:customXml w:uri=\"urn:test\" w:element=\"sec\">".into(), "</w:customXml>".into())],
            close: 1,
        }));
        doc.body.push(Block::para(p));
        let mut tbl = Table::new(1, 1, 5000, Arc::default());
        tbl.rows[0].props.sdt = Some(Arc::new(SdtWrap {
            open: vec![("<w:sdt><w:sdtPr><w:tag w:val=\"RowTag\"/></w:sdtPr><w:sdtContent>".into(), "</w:sdtContent></w:sdt>".into())],
            close: 1,
        }));
        tbl.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Wrapped row cell", Arc::default()))];
        doc.body.push(Block::Table(Arc::new(tbl)));
        save_fixture(dir, "23-sdt-customxml-smarttag-perm.docx", &doc);
    }

    // 24. Smooth line chart + c:dTable + explicit min/max/majorUnit.
    {
        let mut doc = Document::default();
        doc.body.clear();
        doc.body.push(para_with("Chart Smooth Curves, Data Table & Explicit Axis", ParaProps { space_after: Some(120), ..Default::default() }, CharProps { bold: Some(true), size: Some(26), ..Default::default() }));
        let cats: Vec<String> = ["Q1", "Q2", "Q3", "Q4"].into_iter().map(String::from).collect();
        let series: Vec<(String, Vec<f64>)> = vec![
            ("Actual".into(), vec![22.0, 58.0, 44.0, 86.0]),
            ("Budget".into(), vec![30.0, 45.0, 60.0, 75.0]),
        ];
        let sh = quire_formats::docx::chart_drawing("line", "Quarterly Trend", &cats, &series, 420.0, 220.0);
        let mut p = Paragraph::default();
        p.insert_object(0, Inline::Shape(Arc::new(sh)), &Arc::default());
        doc.body.push(Block::para(p));
        save_fixture(dir, "24-charts-smooth-dtable.docx", &doc);
    }

    // 25. Compat flags: trailing-space underline suppression & multi-column footnotes.
    {
        let mut doc = Document::default();
        doc.body.clear();
        Arc::make_mut(&mut doc.final_section).columns = 2;
        doc.body.push(para_with("Underlined Heading:   ", ParaProps { space_after: Some(120), ..Default::default() }, CharProps { bold: Some(true), underline: Some(Underline::Single), size: Some(24), ..Default::default() }));
        let sup = Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() });
        let mut p = Paragraph::new("Multi-column body text with footnote reference", Arc::default());
        p.insert_object(p.len(), Inline::FootnoteRef(1), &sup);
        p.insert_str(p.len(), ".", &Arc::default());
        doc.body.push(Block::para(p));
        let mut fp = Paragraph::default();
        fp.insert_object(0, Inline::FootnoteRef(1), &sup);
        fp.insert_str(fp.len(), " Footnote under two-column body.", &Arc::default());
        Arc::make_mut(&mut doc.footnotes).push(Note { mark: None, id: 1, blocks: vec![Block::para(fp)] });
        save_fixture(dir, "25-compat-ul-multicolumn-fn.docx", &doc);
    }

    // 26. Automatic hyphenation (`w:autoHyphenation`, `w:hyphenationZone`, `w:consecutiveHyphenLimit`),
    // a `w:suppressAutoHyphens` paragraph, and soft hyphens, in narrow justified columns.
    {
        let mut doc = Document::default();
        doc.body.clear();
        {
            let s = Arc::make_mut(&mut doc.settings);
            s.auto_hyphenation = true;
            s.consecutive_hyphen_limit = 2;
        }
        Arc::make_mut(&mut doc.final_section).columns = 3;
        let text = "Internationalization considerations notwithstanding, extraordinarily comprehensive documentation characteristically accompanies institutionalized telecommunications infrastructure and interdisciplinary collaboration.";
        let just = ParaProps { align: Some(Align::Justify), space_after: Some(160), ..Default::default() };
        doc.body.push(para_with(text, just.clone(), CharProps::default()));
        doc.body.push(para_with(text, ParaProps { suppress_auto_hyphens: Some(true), ..just.clone() }, CharProps::default()));
        doc.body.push(para_with("Manual soft hyphens: super\u{AD}cali\u{AD}fragi\u{AD}listic\u{AD}expi\u{AD}ali\u{AD}docious and anti\u{AD}dis\u{AD}establish\u{AD}ment\u{AD}arian\u{AD}ism.", ParaProps { align: Some(Align::Left), ..Default::default() }, CharProps::default()));
        save_fixture(dir, "26-auto-hyphenation.docx", &doc);
    }

    // 27. Line grid (`w:docGrid w:type="lines" w:linePitch="312"`): single, 1.5x, large-font,
    // exact-spaced and `w:snapToGrid="0"` paragraphs, plus a table (cells ignore the grid).
    {
        let mut doc = Document::default();
        doc.body.clear();
        Arc::make_mut(&mut doc.final_section).extra = Some(r#"<w:docGrid w:type="lines" w:linePitch="312"/>"#.into());
        let body = "Lines on a document grid take whole multiples of the line pitch, with the text centred vertically in the grid cell. ".repeat(2);
        doc.body.push(para_with(&body, ParaProps::default(), CharProps::default()));
        doc.body.push(para_with(&body, ParaProps { line: Some(LineSpacing::Multiple(1.5)), ..Default::default() }, CharProps::default()));
        doc.body.push(para_with("Large 20pt heading on the grid", ParaProps::default(), CharProps { size: Some(40), ..Default::default() }));
        doc.body.push(para_with(&body, ParaProps { line: Some(LineSpacing::Exact(300)), ..Default::default() }, CharProps::default()));
        doc.body.push(para_with(&body, ParaProps { snap_to_grid: Some(false), ..Default::default() }, CharProps::default()));
        let mut t = Table::new(1, 2, 9360, Arc::default());
        t.rows[0].cells[0].blocks = vec![Block::para(Paragraph::new("Cell text ignores", Arc::default()))];
        t.rows[0].cells[1].blocks = vec![Block::para(Paragraph::new("the line grid", Arc::default()))];
        doc.body.push(Block::Table(Arc::new(t)));
        doc.body.push(para_with("After the table.", ParaProps::default(), CharProps::default()));
        save_fixture(dir, "27-doc-grid-lines.docx", &doc);
    }
}

/// Minimal binary PPM (`P6`) image.
struct Ppm {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}

fn read_ppm(path: &Path) -> Result<Ppm, String> {
    let data = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut i = 0usize;
    let next_tok = |i: &mut usize| -> Option<String> {
        while *i < data.len() {
            if data[*i] == b'#' {
                while *i < data.len() && data[*i] != b'\n' {
                    *i += 1;
                }
            } else if data[*i].is_ascii_whitespace() {
                *i += 1;
            } else {
                break;
            }
        }
        let start = *i;
        while *i < data.len() && !data[*i].is_ascii_whitespace() {
            *i += 1;
        }
        (start < *i).then(|| String::from_utf8_lossy(&data[start..*i]).into_owned())
    };
    let magic = next_tok(&mut i).ok_or("empty ppm")?;
    if magic != "P6" {
        return Err(format!("expected P6 ppm, got {magic}"));
    }
    let w: usize = next_tok(&mut i).and_then(|s| s.parse().ok()).ok_or("ppm width")?;
    let h: usize = next_tok(&mut i).and_then(|s| s.parse().ok()).ok_or("ppm height")?;
    let maxv: usize = next_tok(&mut i).and_then(|s| s.parse().ok()).ok_or("ppm maxv")?;
    if maxv != 255 {
        return Err(format!("unsupported ppm maxval {maxv}"));
    }
    if i < data.len() && data[i].is_ascii_whitespace() {
        i += 1;
    }
    let need = w * h * 3;
    if data.len() < i + need {
        return Err(format!("truncated ppm: {} < {}", data.len() - i, need));
    }
    Ok(Ppm { w, h, rgb: data[i..i + need].to_vec() })
}

fn write_ppm(path: &Path, img: &Ppm) -> Result<(), String> {
    let mut out = format!("P6\n{} {}\n255\n", img.w, img.h).into_bytes();
    out.extend_from_slice(&img.rgb);
    fs::write(path, out).map_err(|e| format!("write {}: {e}", path.display()))
}

fn rasterize_pdf(pdf: &Path, prefix: &Path, dpi: u32) -> Result<Vec<PathBuf>, String> {
    let status = Command::new("pdftoppm")
        .arg("-r")
        .arg(dpi.to_string())
        .arg(pdf)
        .arg(prefix)
        .status()
        .map_err(|e| format!("pdftoppm failed (install poppler): {e}"))?;
    if !status.success() {
        return Err(format!("pdftoppm exited with {status}"));
    }
    let parent = prefix.parent().unwrap_or(Path::new("."));
    let stem = prefix.file_name().unwrap().to_string_lossy();
    let needle = format!("{stem}-");
    let mut pages: Vec<PathBuf> = fs::read_dir(parent)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|e| e == "ppm")
                && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&needle))
        })
        .collect();
    pages.sort();
    Ok(pages)
}

/// Compares two PPM pages pixel-by-pixel: returns `(diff_pct, rmse, optional diff image)`.
fn diff_pages(a: &Ppm, b: &Ppm, make_diff: bool) -> (f64, f64, Option<Ppm>) {
    let w = a.w.max(b.w);
    let h = a.h.max(b.h);
    let total = (w * h).max(1);
    let mut diff_px = 0usize;
    let mut sq_err = 0.0f64;
    let mut vis = if make_diff { vec![255u8; w * h * 3] } else { Vec::new() };
    let px = |img: &Ppm, x: usize, y: usize| -> [u8; 3] {
        if x < img.w && y < img.h {
            let k = (y * img.w + x) * 3;
            [img.rgb[k], img.rgb[k + 1], img.rgb[k + 2]]
        } else {
            [255, 255, 255]
        }
    };
    for y in 0..h {
        for x in 0..w {
            let ca = px(a, x, y);
            let cb = px(b, x, y);
            let dr = (ca[0] as i32 - cb[0] as i32).abs();
            let dg = (ca[1] as i32 - cb[1] as i32).abs();
            let db = (ca[2] as i32 - cb[2] as i32).abs();
            let max_d = dr.max(dg).max(db);
            sq_err += (dr * dr + dg * dg + db * db) as f64 / 3.0;
            // Tolerance of 4/255 ignores minor subpixel antialiasing differences between rasterizers.
            let changed = max_d > 4;
            if changed {
                diff_px += 1;
            }
            if make_diff {
                let k = (y * w + x) * 3;
                if changed {
                    vis[k] = 235;
                    vis[k + 1] = 35;
                    vis[k + 2] = 35;
                } else {
                    // Dim matching pixels so differences stand out immediately.
                    vis[k] = 255 - (255 - ca[0]) / 3;
                    vis[k + 1] = 255 - (255 - ca[1]) / 3;
                    vis[k + 2] = 255 - (255 - ca[2]) / 3;
                }
            }
        }
    }
    let pct = diff_px as f64 * 100.0 / total as f64;
    let rmse = (sq_err / total as f64).sqrt();
    (pct, rmse, make_diff.then_some(Ppm { w, h, rgb: vis }))
}

struct PdfDiff {
    pages_a: usize,
    pages_b: usize,
    max_diff_pct: f64,
    avg_rmse: f64,
    structural: Option<StructuralDiff>,
}

struct PdfLineBox {
    text: String,
    x_min: f64,
    x_max: f64,
    y_max: f64,
}

struct StructuralDiff {
    line_match_pct: f64,
    med_dy_pt: f64,
    max_dy_pt: f64,
    med_dw_pt: f64,
    total_lines: usize,
}

fn attr_f64(tag: &str, name: &str) -> Option<f64> {
    let needle = format!("{name}=\"");
    let i = tag.find(&needle)? + needle.len();
    let rest = &tag[i..];
    let end = rest.find('"')?;
    rest[..end].parse::<f64>().ok()
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// Tab leader runs (4+ dots, hyphens, underscores or middle dots) as three of the character: how
/// many fit is a matter of fractions of a glyph, not layout.
fn collapse_leaders(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let mut j = i;
        while j < chars.len() && chars[j] == c {
            j += 1;
        }
        if matches!(c, '.' | '-' | '_' | '\u{00B7}') && j - i >= 4 {
            out.extend(std::iter::repeat_n(c, 3));
        } else {
            out.extend(&chars[i..j]);
        }
        i = j;
    }
    out
}

/// Extracts per-page text lines and bounding boxes using `pdftotext -bbox-layout`.
fn extract_pdf_lines(pdf: &Path) -> Option<Vec<Vec<PdfLineBox>>> {
    let out = Command::new("pdftotext").args(["-bbox-layout"]).arg(pdf).arg("-").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let html = String::from_utf8_lossy(&out.stdout);
    let mut pages: Vec<Vec<PdfLineBox>> = Vec::new();
    let mut cur_page: Option<Vec<PdfLineBox>> = None;
    let mut cur_line: Option<(f64, f64, f64, Vec<String>)> = None;
    for raw in html.lines() {
        let l = raw.trim();
        if l.starts_with("<page ") {
            cur_page = Some(Vec::new());
        } else if l.starts_with("</page>") {
            if let Some(p) = cur_page.take() {
                pages.push(p);
            }
        } else if l.starts_with("<line ") {
            let x0 = attr_f64(l, "xMin").unwrap_or(0.0);
            let x1 = attr_f64(l, "xMax").unwrap_or(0.0);
            let y1 = attr_f64(l, "yMax").unwrap_or(0.0);
            cur_line = Some((x0, x1, y1, Vec::new()));
        } else if l.starts_with("</line>") {
            if let (Some(pg), Some((x_min, x_max, y_max, words))) = (cur_page.as_mut(), cur_line.take()) {
                // Lines compare by their characters: where text extraction splits words (glyphs
                // narrower than their advances, labels against text) is not layout.
                // (Word's PDFs give a non-breaking hyphen as a plain one.)
                let text = collapse_leaders(&words.concat().replace('\u{2011}', "-"));
                if !text.is_empty() {
                    pg.push(PdfLineBox { text, x_min, x_max, y_max });
                }
            }
        } else if l.starts_with("<word ")
            && let Some((_, _, _, words)) = cur_line.as_mut()
            && let Some(gt) = l.find('>')
            && let Some(lt) = l[gt + 1..].find("</word>")
        {
            // Bullets compare equal whatever glyph draws them: Word's PDFs keep symbol fonts'
            // private-use code points where Quire shows a Unicode stand-in.
            let w: String = decode_xml_entities(&l[gt + 1..gt + 1 + lt])
                .chars()
                .filter(|c| !('\u{E000}'..='\u{F8FF}').contains(c) && !"•◦▪▫●○■□◆◇❖❑❒➢✓✔⬧⧫⬥◻·⦁".contains(*c))
                .collect();
            if !w.trim().is_empty() {
                words.push(w);
            }
        }
    }
    Some(pages)
}

fn diff_pdf_structure(pdf_a: &Path, pdf_b: &Path) -> Option<StructuralDiff> {
    let pa = extract_pdf_lines(pdf_a)?;
    let pb = extract_pdf_lines(pdf_b)?;
    let pages = pa.len().max(pb.len());
    let mut total = 0usize;
    let mut matched = 0usize;
    let mut dys: Vec<f64> = Vec::new();
    let mut dws: Vec<f64> = Vec::new();
    for pi in 0..pages {
        let la = pa.get(pi).map(Vec::as_slice).unwrap_or(&[]);
        let lb = pb.get(pi).map(Vec::as_slice).unwrap_or(&[]);
        let n = la.len().max(lb.len());
        total += n;
        // Pair each line with the closest unused line of identical text: text extraction order
        // differs between PDF producers (line numbers, floats, headers), positions don't.
        let mut used = vec![false; lb.len()];
        for a in la {
            let best = lb
                .iter()
                .enumerate()
                .filter(|(j, b)| !used[*j] && b.text == a.text)
                .min_by(|(_, x), (_, y)| {
                    let dx = (x.y_max - a.y_max).abs() + (x.x_min - a.x_min).abs();
                    let dy = (y.y_max - a.y_max).abs() + (y.x_min - a.x_min).abs();
                    dx.total_cmp(&dy)
                });
            if let Some((j, b)) = best {
                used[j] = true;
                matched += 1;
                dys.push((a.y_max - b.y_max).abs());
                dws.push(((a.x_max - a.x_min) - (b.x_max - b.x_min)).abs());
            }
        }
    }
    dys.sort_by(|a, b| a.total_cmp(b));
    dws.sort_by(|a, b| a.total_cmp(b));
    let med = |v: &[f64]| if v.is_empty() { 0.0 } else { v[v.len() / 2] };
    let max_dy = dys.last().copied().unwrap_or(0.0);
    let pct = if total == 0 { 100.0 } else { matched as f64 * 100.0 / total as f64 };
    Some(StructuralDiff { line_match_pct: pct, med_dy_pt: med(&dys), max_dy_pt: max_dy, med_dw_pt: med(&dws), total_lines: total })
}

fn format_structural(s: Option<&StructuralDiff>) -> String {
    match s {
        Some(st) if st.total_lines > 0 => format!(" | lines {:.1}%, dy med/max {:.2}/{:.2}pt, dw {:.2}pt", st.line_match_pct, st.med_dy_pt, st.max_dy_pt, st.med_dw_pt),
        _ => String::new(),
    }
}

fn compare_pdfs(pdf_a: &Path, pdf_b: &Path, work: &Path, tag: &str, dpi: u32, diff_out: Option<&Path>) -> Result<PdfDiff, String> {
    let pa = rasterize_pdf(pdf_a, &work.join(format!("{tag}_a")), dpi)?;
    let pb = rasterize_pdf(pdf_b, &work.join(format!("{tag}_b")), dpi)?;
    let n = pa.len().max(pb.len());
    let mut max_diff = 0.0f64;
    let mut rmse_sum = 0.0f64;
    for i in 0..n {
        if i >= pa.len() || i >= pb.len() {
            max_diff = 100.0;
            rmse_sum += 255.0;
            continue;
        }
        let ia = read_ppm(&pa[i])?;
        let ib = read_ppm(&pb[i])?;
        let (pct, rmse, vis) = diff_pages(&ia, &ib, diff_out.is_some());
        max_diff = max_diff.max(pct);
        rmse_sum += rmse;
        if let (Some(dir), Some(img)) = (diff_out, vis)
            && pct > 0.0
        {
            fs::create_dir_all(dir).ok();
            let ppm = dir.join(format!("{tag}.p{}.diff.ppm", i + 1));
            write_ppm(&ppm, &img)?;
            // Convert to PNG when ImageMagick is available so diffs open anywhere.
            let png = dir.join(format!("{tag}.p{}.diff.png", i + 1));
            if Command::new("magick").arg(&ppm).arg(&png).status().is_ok_and(|s| s.success()) {
                fs::remove_file(&ppm).ok();
            }
        }
    }
    let structural = diff_pdf_structure(pdf_a, pdf_b);
    Ok(PdfDiff { pages_a: pa.len(), pages_b: pb.len(), max_diff_pct: max_diff, avg_rmse: rmse_sum / n.max(1) as f64, structural })
}

/// Documents the harness checks: Word formats Quire opens natively (not macOS `._` resource forks).
fn is_doc(p: &Path) -> bool {
    p.extension().is_some_and(|e| ["docx", "doc", "odt"].iter().any(|x| e.eq_ignore_ascii_case(x)))
        && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"))
}

/// Runs compatibility checks on every `.docx`/`.doc`/`.odt` in the given files or directories.
pub fn run_compat(args: &[String]) {
    let mut use_lo = false;
    let mut dpi: u32 = 150;
    let mut diff_out: Option<PathBuf> = None;
    let mut tsv: Option<PathBuf> = None;
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--lo" => use_lo = true,
            "--dpi" if i + 1 < args.len() => {
                dpi = args[i + 1].parse().unwrap_or(150);
                i += 1;
            }
            "--out" if i + 1 < args.len() => {
                diff_out = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--tsv" if i + 1 < args.len() => {
                tsv = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            p => paths.push(PathBuf::from(p)),
        }
        i += 1;
    }
    if paths.is_empty() {
        eprintln!("usage: quire-cli compat <DIR|FILE>... [--lo] [--dpi 150] [--out DIFF_DIR] [--tsv RESULTS.tsv]");
        std::process::exit(2);
    }

    let mut files: Vec<PathBuf> = Vec::new();
    for p in &paths {
        if p.is_file() {
            files.push(p.clone());
        } else {
            files.extend(
                fs::read_dir(p)
                    .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| is_doc(p)),
            );
        }
    }
    files.sort();
    if files.is_empty() {
        eprintln!("No documents in {}. Run `quire-cli fixtures DIR` to create standard fixtures.", paths[0].display());
        std::process::exit(1);
    }

    let work = std::env::temp_dir().join(format!("quire-compat-{}", std::process::id()));
    fs::create_dir_all(&work).expect("temp dir");
    let mut rows = String::from("file\topen_ms\tlayout_ms\trt\tquire_pages\tref_pages\tmax_px_pct\trmse\tline_match_pct\tmed_dy_pt\tmax_dy_pt\tmed_dw_pt\n");

    let mut eng = Engine::new();
    let mut rt_failures = 0usize;
    println!("{:<32} {:>7} {:>8} {:>9}  {}", "Fixture", "Open", "Layout", "RT diff", "Reference diff");
    println!("{}", "-".repeat(86));

    for path in &files {
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        // A panic in one document must not end a corpus run: report it and move on.
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check_one(path, &stem, &work, dpi, use_lo, diff_out.as_deref(), &mut eng)));
        match res {
            Ok(Ok(r)) => {
                if r.rt_failed {
                    rt_failures += 1;
                }
                println!("{:<32} {:>5.1}ms {:>6.1}ms {:>9}  {}", stem, r.open_ms, r.layout_ms, r.rt_str, r.ref_str);
                let (rp, px, rmse, st) = match &r.reference {
                    Some(d) => (d.pages_b.to_string(), format!("{:.3}", d.max_diff_pct), format!("{:.2}", d.avg_rmse), d.structural.as_ref()),
                    None => (String::new(), String::new(), String::new(), None),
                };
                let st = st.map_or("\t\t\t".to_string(), |s| format!("{:.1}\t{:.2}\t{:.2}\t{:.2}", s.line_match_pct, s.med_dy_pt, s.max_dy_pt, s.med_dw_pt));
                rows += &format!("{name}\t{:.1}\t{:.1}\t{}\t{}\t{rp}\t{px}\t{rmse}\t{st}\n", r.open_ms, r.layout_ms, r.rt_str, r.pages);
            }
            Ok(Err(e)) => {
                println!("{stem:<32} ERROR: {e}");
                rows += &format!("{name}\t\t\tERROR: {e}\n");
            }
            Err(p) => {
                let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                println!("{stem:<32} PANIC: {msg}");
                rows += &format!("{name}\t\t\tPANIC: {}\n", msg.replace(['\t', '\n'], " "));
                eng = Engine::new();
            }
        }
        if let Some(t) = &tsv {
            fs::write(t, &rows).ok();
        }
    }

    fs::remove_dir_all(&work).ok();
    if rt_failures > 0 {
        eprintln!("\n{rt_failures} fixture(s) had round-trip pixel differences.");
        std::process::exit(1);
    }
}

struct CheckResult {
    open_ms: f64,
    layout_ms: f64,
    pages: usize,
    rt_str: String,
    rt_failed: bool,
    ref_str: String,
    reference: Option<PdfDiff>,
}

fn check_one(path: &Path, stem: &str, work: &Path, dpi: u32, use_lo: bool, diff_out: Option<&Path>, eng: &mut Engine) -> Result<CheckResult, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let t0 = Instant::now();
    let doc = quire_formats::open(&bytes, &path.to_string_lossy()).map_err(|e| format!("OPEN ERROR: {e}"))?;
    let open_ms = t0.elapsed().as_secs_f64() * 1e3;

    eng.clear_cache();
    let t1 = Instant::now();
    let layout = eng.layout(&doc);
    let layout_ms = t1.elapsed().as_secs_f64() * 1e3;

    let pdf_orig = work.join(format!("{stem}.quire.pdf"));
    let pdf_bytes = quire_pdf::export(&doc, &layout, eng).map_err(|e| format!("pdf: {e}"))?;
    fs::write(&pdf_orig, pdf_bytes).map_err(|e| e.to_string())?;

    // Round-trip stability check: open -> save -> open -> pdf must match pixel-for-pixel.
    let rt_bytes = quire_formats::save(&doc, quire_formats::SaveFormat::Docx).map_err(|e| format!("save rt: {e}"))?;
    let rt_doc = quire_formats::open(&rt_bytes, &format!("{stem}.rt.docx")).map_err(|e| format!("open rt: {e}"))?;
    eng.clear_cache();
    let rt_layout = eng.layout(&rt_doc);
    let pdf_rt = work.join(format!("{stem}.rt.pdf"));
    fs::write(&pdf_rt, quire_pdf::export(&rt_doc, &rt_layout, eng).map_err(|e| format!("pdf rt: {e}"))?).map_err(|e| e.to_string())?;

    let rt_diff = compare_pdfs(&pdf_orig, &pdf_rt, work, &format!("{stem}.rt"), dpi, diff_out)?;

    // Word's PDF export leaves markup out by default (`wdExportDocumentContent`): references show
    // the document with its tracked changes accepted.
    let (pdf_orig, layout) = if doc.changes().is_empty() {
        (pdf_orig, layout)
    } else {
        let mut fin = doc.clone();
        fin.resolve_changes(None, true);
        eng.clear_cache();
        let fin_layout = eng.layout(&fin);
        let pdf_fin = work.join(format!("{stem}.final.pdf"));
        fs::write(&pdf_fin, quire_pdf::export(&fin, &fin_layout, eng).map_err(|e| format!("pdf final: {e}"))?).map_err(|e| e.to_string())?;
        (pdf_fin, fin_layout)
    };
    let mut rt_failed = true;
    let rt_str = if rt_diff.pages_a != rt_diff.pages_b {
        format!("FAIL {}p/{}p", rt_diff.pages_a, rt_diff.pages_b)
    } else if rt_diff.max_diff_pct > 0.001 {
        format!("{:.3}%", rt_diff.max_diff_pct)
    } else {
        rt_failed = false;
        "0.000%".into()
    };

    // Reference comparison: real Word PDF first, optional LibreOffice fallback.
    let word_ref = path.with_extension("word.pdf");
    let mut reference = None;
    let ref_str = if word_ref.exists() {
        let d = compare_pdfs(&pdf_orig, &word_ref, work, &format!("{stem}.word"), dpi, diff_out)?;
        let s = format!("Word: {}p/{}p, {:.3}% px (RMSE {:.2}){}", d.pages_a, d.pages_b, d.max_diff_pct, d.avg_rmse, format_structural(d.structural.as_ref()));
        reference = Some(d);
        s
    } else if use_lo {
        let lo_ok = Command::new("libreoffice")
            .args(["--headless", "--convert-to", "pdf", "--outdir"])
            .arg(work)
            .arg(path)
            .output()
            .is_ok_and(|o| o.status.success());
        let lo_pdf = work.join(format!("{stem}.pdf"));
        if lo_ok && lo_pdf.exists() {
            let d = compare_pdfs(&pdf_orig, &lo_pdf, work, &format!("{stem}.lo"), dpi, diff_out)?;
            let s = format!("LO:   {}p/{}p, {:.3}% px (RMSE {:.2}){}", d.pages_a, d.pages_b, d.max_diff_pct, d.avg_rmse, format_structural(d.structural.as_ref()));
            reference = Some(d);
            s
        } else {
            "LO convert failed".into()
        }
    } else {
        "no .word.pdf (run tools/word-render.ps1 or pass --lo)".into()
    };
    // Rasterized pages are large; drop them as we go so corpus runs don't fill the temp dir.
    for e in fs::read_dir(work).into_iter().flatten().flatten() {
        fs::remove_file(e.path()).ok();
    }
    Ok(CheckResult { open_ms, layout_ms, pages: layout.pages.len(), rt_str, rt_failed, ref_str, reference })
}
