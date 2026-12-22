use quire_model::{Geom, Inline, Story};
use std::io::{Cursor, Write};

fn open_pict(pict_inner: &str) -> quire_model::Drawing {
    let xml = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
        xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">
        <w:body><w:p><w:r><w:pict>{pict_inner}</w:pict></w:r></w:p></w:body></w:document>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "shape.docx").unwrap();
    let p = doc.para(Story::Body, &[0]).unwrap();
    let Inline::Shape(sh) = &p.objects[0] else {
        panic!("expected shape");
    };
    (**sh).clone()
}

#[test]
fn vml_shapetype_path_formulas_and_adj_match_word() {
    // Word probe p1: 200x100pt triangle (o:spt=5) with shape adj=17639 overriding shapetype adj=10800.
    // Word places the apex at x = 144 + 163.32 = 307.32pt (17639 / 21600 * 200 = 163.324pt).
    let tri = open_pict(
        r##"<v:shapetype id="_x0000_t5" coordsize="21600,21600" o:spt="5" adj="10800" path="m@0,l,21600r21600,xe">
            <v:formulas><v:f eqn="val #0"/></v:formulas>
        </v:shapetype>
        <v:shape id="s1" type="#_x0000_t5" style="width:200pt;height:100pt" adj="17639"/>"##,
    );
    let Geom::Paths(paths) = &tri.parts[0].geom else { panic!("expected VML path") };
    assert_eq!(paths[0].0, 21600.0);
    assert_eq!(&*paths[0].2, "M17639 0 L0 21600 L21600 21600 Z ");

    // Word probe p4: 200x100pt hexagon (o:spt=9) with shapetype adj=5400 and `sum width 0 #0`.
    // Word places top corners at 50pt and 150pt (5400 and 16200 in 21600ths of width).
    let hex = open_pict(
        r##"<v:shapetype id="_x0000_t9" coordsize="21600,21600" o:spt="9" adj="5400" path="m@0,l,10800@0,21600@1,21600,21600,10800@1,xe">
            <v:formulas><v:f eqn="val #0"/><v:f eqn="sum width 0 #0"/></v:formulas>
        </v:shapetype>
        <v:shape id="s1" type="#_x0000_t9" style="width:200pt;height:100pt"/>"##,
    );
    let Geom::Paths(paths) = &hex.parts[0].geom else { panic!("expected VML path") };
    assert_eq!(&*paths[0].2, "M5400 0 L0 10800 L5400 21600 L16200 21600 L21600 10800 L16200 0 Z ");

    // Word probe p7: omitted leading adj entry (`,7200`) inherits #0=16200 from shapetype.
    let arrow = open_pict(
        r##"<v:shapetype id="_x0000_t13" coordsize="21600,21600" o:spt="13" adj="16200,5400" path="m@0,l@0@1,0@1,0@2@0@2@0,21600,21600,10800xe">
            <v:formulas><v:f eqn="val #0"/><v:f eqn="val #1"/><v:f eqn="sum height 0 #1"/></v:formulas>
        </v:shapetype>
        <v:shape id="s1" type="#_x0000_t13" style="width:200pt;height:100pt" adj=",7200"/>"##,
    );
    let Geom::Paths(paths) = &arrow.parts[0].geom else { panic!("expected VML path") };
    assert_eq!(&*paths[0].2, "M16200 0 L16200 7200 L0 7200 L0 14400 L16200 14400 L16200 21600 L21600 10800 Z ");

    // Word probes q1/q2: `if a b c` takes `b` only when `a > 0`, else `c` (so a=0 takes else).
    let if_zero = open_pict(
        r##"<v:shapetype id="_x0000_t98" coordsize="21600,21600" adj="0" path="m@0,l,21600r21600,xe">
            <v:formulas><v:f eqn="if #0 5400 16200"/></v:formulas>
        </v:shapetype>
        <v:shape id="s1" type="#_x0000_t98" style="width:200pt;height:100pt"/>"##,
    );
    let Geom::Paths(paths) = &if_zero.parts[0].geom else { panic!("expected VML path") };
    assert_eq!(&*paths[0].2, "M16200 0 L0 21600 L21600 21600 Z ");

    // Word probe p5: v:shape without v:shapetype still applies adj to the preset geometry.
    let hex_bare = open_pict(
        r##"<v:shape id="s1" type="#_x0000_t9" style="width:200pt;height:100pt" adj="5400"/>"##,
    );
    let Geom::Preset(name, avs) = &hex_bare.parts[0].geom else { panic!("expected preset") };
    assert_eq!(name.as_ref(), "hexagon");
    assert_eq!(avs, &[("adj".into(), 50000)]);

    // Group child with width:1 keeps its true fractional width instead of inflating to 0.002.
    let grp = open_pict(
        r##"<v:group style="width:200pt;height:100pt" coordorigin="0,0" coordsize="6000,3000">
            <v:shapetype id="_x0000_t34" coordsize="21600,21600" o:spt="34" adj="10800" path="m,l@0,0@0,21600,21600,21600e">
                <v:formulas><v:f eqn="val #0"/></v:formulas>
            </v:shapetype>
            <v:shape id="c1" type="#_x0000_t34" style="position:absolute;left:1000;top:100;width:1;height:500" adj="-7776000"/>
        </v:group>"##,
    );
    assert!((grp.parts[0].rect[2] - 1.0 / 6000.0).abs() < 1e-6);
}
