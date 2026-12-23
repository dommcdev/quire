//! Where a chart's plot, axis titles, legend and category names go. Measured in Word, in points.
use std::io::{Cursor, Write};

use quire_model::{Block, Geom, Inline, ShapePart, Story};

const C: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const W: u32 = 432;
const H: u32 = 252;

struct Chart {
    value_title: String,
    category_title: String,
    cats: String,
    legend: &'static str,
    app: &'static str,
    dir: &'static str,
}

impl Default for Chart {
    fn default() -> Self {
        Chart { value_title: String::new(), category_title: String::new(), cats: names(&["Alpha", "Beta", "Gamma"]), legend: "", app: "16.0000", dir: "col" }
    }
}

fn names(n: &[&str]) -> String {
    let points: String = n.iter().enumerate().map(|(i, n)| format!(r#"<c:pt idx="{i}"><c:v>{n}</c:v></c:pt>"#)).collect();
    format!(r#"<c:strLit><c:ptCount val="{}"/>{points}</c:strLit>"#, n.len())
}

fn title(text: &str, body: &str, overlay: &str) -> String {
    format!(r#"<c:title><c:tx><c:rich><a:bodyPr {body}/><a:p><a:pPr><a:defRPr sz="1000"/></a:pPr><a:r><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx>{overlay}</c:title>"#)
}

const NO_OVERLAY: &str = r#"<c:overlay val="0"/>"#;

fn parts(c: Chart) -> Vec<ShapePart> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default();
    let mut add = |name: &str, xml: String| {
        zip.start_file(name, opt).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    };
    let Chart { value_title, category_title, cats, legend, app, dir } = c;
    let sizes = r#"<c:txPr><a:p><a:pPr><a:defRPr sz="900"/></a:pPr></a:p></c:txPr>"#;
    let vals: String = [4.3, 2.5, 3.5].iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    let ser = |i: u32, name: &str| format!(r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>{name}</c:v></c:tx><c:cat>{cats}</c:cat><c:val><c:numLit><c:ptCount val="3"/>{vals}</c:numLit></c:val></c:ser>"#);
    let none = r#"<c:majorTickMark val="none"/><c:minorTickMark val="none"/>"#;
    add("word/theme/theme1.xml", r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:fmtScheme><a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst></a:fmtScheme></a:themeElements></a:theme>"#.into());
    add("docProps/app.xml", format!("<Properties><AppVersion>{app}</AppVersion></Properties>"));
    add("word/document.xml", format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" {C}><w:body><w:p><w:r><w:drawing><wp:inline><wp:extent cx="{}" cy="{}"/><wp:docPr id="1" name="c"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart r:id="c"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#, W * 12700, H * 12700));
    add("word/_rels/document.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="c" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart" Target="charts/chart1.xml"/><Relationship Id="t" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="theme/theme1.xml"/></Relationships>"#.into());
    add(
        "word/charts/chart1.xml",
        format!(
            r#"<c:chartSpace {C}><c:chart><c:plotArea><c:barChart><c:barDir val="{dir}"/><c:grouping val="clustered"/>{}{}<c:axId val="9"/><c:axId val="1"/></c:barChart><c:catAx><c:axId val="9"/>{category_title}{none}</c:catAx><c:valAx><c:axId val="1"/><c:majorGridlines/>{value_title}{none}</c:valAx></c:plotArea>{legend}</c:chart>{sizes}</c:chartSpace>"#,
            ser(0, "One"),
            ser(1, "Two")
        ),
    );
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap();
    let Inline::Shape(sh) = &doc.para(Story::Body, &[0]).unwrap().objects[0] else { panic!("expected a chart") };
    sh.parts.clone()
}

fn text(p: &ShapePart) -> String {
    p.text.iter().filter_map(Block::as_para).map(|p| p.text.to_string()).collect()
}

/// A part's centre.
fn centre(p: &ShapePart) -> [f32; 2] {
    [(p.rect[0] + p.rect[2] / 2.0) * W as f32, (p.rect[1] + p.rect[3] / 2.0) * H as f32]
}

fn named<'a>(parts: &'a [ShapePart], name: &str) -> &'a ShapePart {
    parts.iter().find(|p| text(p) == name).unwrap_or_else(|| panic!("no {name:?} in {:?}", parts.iter().map(text).filter(|t| !t.is_empty()).collect::<Vec<_>>()))
}

/// The ends of the lines drawn, with their colours and widths.
fn lines(parts: &[ShapePart]) -> Vec<([f32; 4], u32, f32)> {
    let line = |p: &ShapePart| {
        let Geom::Paths(paths) = &p.geom else { return None };
        let n: Vec<f32> = paths[0].2.split([' ', 'M', 'L']).filter_map(|n| n.parse().ok()).collect();
        Some((n.try_into().ok()?, p.line?, p.line_w))
    };
    parts.iter().filter_map(line).collect()
}

/// The plot's left, top, right and bottom, by the gridlines of a chart of columns.
fn plot(parts: &[ShapePart]) -> [f32; 4] {
    lines(parts).iter().filter(|(l, ..)| l[1] == l[3]).fold([f32::MAX, f32::MAX, 0.0, 0.0], |a, (l, ..)| [a[0].min(l[0]), a[1].min(l[1]), a[2].max(l[2]), a[3].max(l[3])])
}

#[track_caller]
fn near(a: &[f32], b: &[f32]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.8), "{a:?} is not {b:?}");
}

#[test]
fn a_plot_keeps_to_word_s_margins() {
    near(&plot(&parts(Chart::default())), &[26.2, 11.0, 421.0, 228.8]);
}

#[test]
fn axis_titles_are_drawn_and_take_room() {
    // A line of 10 pt and 9 pt more, at the left and below.
    let all = parts(Chart { value_title: title("Units", r#"rot="-5400000" vert="horz""#, NO_OVERLAY), category_title: title("Things", "", NO_OVERLAY), ..Default::default() });
    let p = plot(&all);
    near(&p, &[26.2 + 21.2, 11.0, 421.0, 228.8 - 21.2]);
    let units = named(&all, "Units");
    assert_eq!(units.rot, 270.0);
    near(&centre(units), &[12.5 + 6.1, (p[1] + p[3]) / 2.0]);
    near(&centre(named(&all, "Things")), &[(p[0] + p[2]) / 2.0, 252.0 - 12.5 - 6.1]);
    // A horizontal one beside the axis takes its width; a long one wraps at a fifth of the chart.
    let side = |t: &str| plot(&parts(Chart { value_title: title(t, r#"rot="0""#, NO_OVERLAY), ..Default::default() }))[0];
    assert!(side("Units") > 50.0 && side("Units") < 65.0, "{}", side("Units"));
    assert!(side("A long title of some words that goes on") < 26.2 + 12.0 + 432.0 * 0.2);
}

#[test]
fn a_title_that_does_not_say_takes_no_room_except_in_word_2007() {
    let bottom = |app| plot(&parts(Chart { category_title: title("Things", "", ""), app, ..Default::default() }))[3];
    near(&[bottom("16.0000"), bottom("12.0000")], &[228.8, 228.8 - 21.2]);
}

#[test]
fn lines_and_text_without_a_look_are_black() {
    let all = lines(&parts(Chart::default()));
    assert!(!all.is_empty() && all.iter().all(|(_, c, w)| (*c, *w) == (0x000000FF, 0.5)), "{all:?}");
}

#[test]
fn a_bar_chart_s_legend_goes_up_like_its_bars() {
    let legend = r#"<c:legend><c:legendPos val="r"/><c:overlay val="0"/></c:legend>"#;
    let y = |dir, name| centre(named(&parts(Chart { legend, dir, ..Default::default() }), name))[1];
    assert!(y("bar", "Two") < y("bar", "One"));
    assert!(y("col", "One") < y("col", "Two"));
}

#[test]
fn categories_of_two_levels_are_named_by_the_first_and_grouped_by_the_second() {
    let lvl = |p: &[(u32, &str)]| format!("<c:lvl>{}</c:lvl>", p.iter().map(|(i, n)| format!(r#"<c:pt idx="{i}"><c:v>{n}</c:v></c:pt>"#)).collect::<String>());
    let cats = format!(r#"<c:multiLvlStrRef><c:multiLvlStrCache><c:ptCount val="3"/>{}{}</c:multiLvlStrCache></c:multiLvlStrRef>"#, lvl(&[(0, "Alpha"), (1, "Beta"), (2, "Gamma")]), lvl(&[(0, "2011"), (2, "2012")]));
    let all = parts(Chart { cats, ..Default::default() });
    let p = plot(&all);
    near(&[p[3]], &[212.1]);
    let slot = (p[2] - p[0]) / 3.0;
    near(&centre(named(&all, "Alpha")), &[p[0] + slot / 2.0, p[3] + 11.3]);
    near(&centre(named(&all, "2011")), &[p[0] + slot, p[3] + 28.7]);
    near(&centre(named(&all, "2012")), &[p[0] + slot * 2.5, p[3] + 28.7]);
}

#[test]
fn slanted_names_are_cut_half_way_up_the_chart() {
    let long = "Unbreakable".repeat(6);
    let all = parts(Chart { cats: names(&[&long, "Beta", "Gamma"]), ..Default::default() });
    let name = all.iter().find(|p| p.rot == 315.0).unwrap();
    assert!(text(name).ends_with("...") && text(name).len() < long.len(), "{}", text(name));
    let p = plot(&all);
    assert!(p[3] > 252.0 / 2.0 - 8.0, "{p:?}");
}
