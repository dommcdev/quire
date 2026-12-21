//! VML `v:group` rotation and flips (measured in Word):
//! - A group's `rotation` and `flip` transform all child shapes and nested groups about the
//!   group's physical centre (after mapping `coordorigin`/`coordsize` into `width`/`height`).
//! - VML applies rotation before flip (`F * R(rot)`), so an odd flip (`x` or `y` alone) negates
//!   the rotation when converted into `ShapePart`'s flip-then-rotate form (`R(rot) * F`).

use std::io::Write as _;

use quire_model::{Block, Drawing, Inline, units};

fn first_shape(pict: &str) -> Drawing {
    let files = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "word/document.xml",
            &format!(
                r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><w:body><w:p><w:r><w:pict>{pict}</w:pict></w:r></w:p><w:sectPr/></w:body></w:document>"#
            ),
        ),
    ];
    let mut bytes = Vec::new();
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
    for (name, body) in files {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    let doc = quire_formats::docx::read(&bytes).unwrap();
    let Block::Para(p) = &doc.body[0] else { panic!("paragraph") };
    p.objects
        .iter()
        .find_map(|o| match o {
            Inline::Shape(d) => Some((**d).clone()),
            _ => None,
        })
        .expect("shape drawing")
}

/// Center `(cx, cy)` and size `(w, h)` of `part` in points relative to the group's unrotated origin.
fn part_box_pt(d: &Drawing, idx: usize) -> (f32, f32, f32, f32) {
    let (gw, gh) = (units::emu_to_pt(d.cx), units::emu_to_pt(d.cy));
    let [rx, ry, rw, rh] = d.parts[idx].rect;
    ((rx + rw / 2.0) * gw, (ry + rh / 2.0) * gh, rw * gw, rh * gh)
}

#[test]
fn group_rotation_transforms_child_positions_and_orientations() {
    // 120×40pt group rotated 45° CW about its centre (60, 20):
    // - child 0 at (0, 0, 40, 40) -> centre (20, 20), offset (-40, 0) -> (31.72, -8.28)
    // - child 1 at (80, 0, 40, 20) with own rot 30° -> offset (+40, -10) -> (95.36, 41.21), rot 75°
    // - child 2 line (80, 0)->(120, 40) -> midpoint offset (+40, 0) -> (88.28, 48.28), rot 45°
    let d = first_shape(
        r#"<v:group style="position:absolute;margin-left:100pt;margin-top:100pt;width:120pt;height:40pt;rotation:45" coordorigin="0,0" coordsize="1200,400">
            <v:rect style="position:absolute;left:0;top:0;width:400;height:400"/>
            <v:rect style="position:absolute;left:800;top:0;width:400;height:200;rotation:30"/>
            <v:line from="800,0" to="1200,400"/>
        </v:group>"#,
    );
    assert_eq!(d.parts.len(), 3);

    let (cx0, cy0, w0, h0) = part_box_pt(&d, 0);
    assert!((cx0 - 31.72).abs() < 0.05 && (cy0 - -8.28).abs() < 0.05, "({cx0}, {cy0})");
    assert!((w0 - 40.0).abs() < 0.05 && (h0 - 40.0).abs() < 0.05);
    assert!((d.parts[0].rot - 45.0).abs() < 0.01);

    let (cx1, cy1, w1, h1) = part_box_pt(&d, 1);
    assert!((cx1 - 95.36).abs() < 0.05 && (cy1 - 41.21).abs() < 0.05, "({cx1}, {cy1})");
    assert!((w1 - 40.0).abs() < 0.05 && (h1 - 20.0).abs() < 0.05);
    assert!((d.parts[1].rot - 75.0).abs() < 0.01);

    let (cx2, cy2, w2, h2) = part_box_pt(&d, 2);
    assert!((cx2 - 88.28).abs() < 0.05 && (cy2 - 48.28).abs() < 0.05, "({cx2}, {cy2})");
    assert!((w2 - 40.0).abs() < 0.05 && (h2 - 40.0).abs() < 0.05);
    assert!((d.parts[2].rot - 45.0).abs() < 0.01);
}

#[test]
fn group_flip_and_rotation_follow_vml_rotate_then_flip_order() {
    // Group: rotation:45; flip:x. Child at (0,0,40,20) with rotation:30.
    // Word applies F_x * R(45) to group: offset (-40, -10) -> R(45) -> (-21.21, -35.36) -> F_x -> (+21.21, -35.36),
    // so centre is (81.21, -15.36). Combined orientation: F_x * R(45) * R(30) = R(-75) * F_x.
    let d = first_shape(
        r#"<v:group style="position:absolute;margin-left:100pt;margin-top:100pt;width:120pt;height:40pt;rotation:45;flip:x" coordorigin="0,0" coordsize="1200,400">
            <v:rect style="position:absolute;left:0;top:0;width:400;height:200;rotation:30"/>
        </v:group>"#,
    );
    let (cx, cy, w, h) = part_box_pt(&d, 0);
    assert!((cx - 81.21).abs() < 0.05 && (cy - -15.36).abs() < 0.05, "({cx}, {cy})");
    assert!((w - 40.0).abs() < 0.05 && (h - 20.0).abs() < 0.05);
    assert!((d.parts[0].rot - -75.0).abs() < 0.01, "rot={}", d.parts[0].rot);
    assert!(d.parts[0].flip_h && !d.parts[0].flip_v);

    // Double flip cancels: outer flip:x, child flip:x + rotation:30 -> F_x * (F_x * R(30)) = R(+30).
    let d2 = first_shape(
        r#"<v:group style="position:absolute;margin-left:100pt;margin-top:100pt;width:120pt;height:40pt;flip:x" coordorigin="0,0" coordsize="1200,400">
            <v:rect style="position:absolute;left:0;top:0;width:400;height:200;flip:x;rotation:30"/>
        </v:group>"#,
    );
    let (cx, cy, _, _) = part_box_pt(&d2, 0);
    assert!((cx - 100.0).abs() < 0.05 && (cy - 10.0).abs() < 0.05, "({cx}, {cy})");
    assert!((d2.parts[0].rot - 30.0).abs() < 0.01, "rot={}", d2.parts[0].rot);
    assert!(!d2.parts[0].flip_h && !d2.parts[0].flip_v);
}

#[test]
fn nested_group_rotation_and_nonuniform_coordsize() {
    // Nested: outer 120×60pt rot 30°, inner 60×60pt at (0,0) rot 45°, child 30×20pt at (0,0).
    // Word renders the child centred at (49.46, -4.67) relative to group origin, rotated 75°.
    let d = first_shape(
        r#"<v:group style="position:absolute;margin-left:100pt;margin-top:100pt;width:120pt;height:60pt;rotation:30" coordorigin="0,0" coordsize="1200,600">
            <v:group style="position:absolute;left:0;top:0;width:600;height:600;rotation:45" coordorigin="0,0" coordsize="600,600">
                <v:rect style="position:absolute;left:0;top:0;width:300;height:200"/>
            </v:group>
        </v:group>"#,
    );
    let (cx, cy, w, h) = part_box_pt(&d, 0);
    assert!((cx - 49.46).abs() < 0.05 && (cy - -4.67).abs() < 0.05, "({cx}, {cy})");
    assert!((w - 30.0).abs() < 0.05 && (h - 20.0).abs() < 0.05);
    assert!((d.parts[0].rot - 75.0).abs() < 0.01);

    // Non-uniform coordsize (1000×1000 mapped to 120×40pt, rotated 45°):
    // child 500×500 is 60×20pt, offset (-30, -10) -> rotated (-14.14, -28.28) -> centre (45.86, -8.28).
    let d2 = first_shape(
        r#"<v:group style="position:absolute;margin-left:100pt;margin-top:100pt;width:120pt;height:40pt;rotation:45" coordorigin="0,0" coordsize="1000,1000">
            <v:rect style="position:absolute;left:0;top:0;width:500;height:500"/>
        </v:group>"#,
    );
    let (cx2, cy2, w2, h2) = part_box_pt(&d2, 0);
    assert!((cx2 - 45.86).abs() < 0.05 && (cy2 - -8.28).abs() < 0.05, "({cx2}, {cy2})");
    assert!((w2 - 60.0).abs() < 0.05 && (h2 - 20.0).abs() < 0.05);
    assert!((d2.parts[0].rot - 45.0).abs() < 0.01);
}
