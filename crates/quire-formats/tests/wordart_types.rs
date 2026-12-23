//! WordArt without a shape type of its own: a .doc's, whose text is among the shape's options, and
//! VML's by the number in its type's name. Unfilled it's an outline, and by default it's white
//! (measured in Word).

use std::io::Write as _;

use quire_model::{Align, Document, Drawing, Geom, Inline, Story};

const TEXT_AT: usize = 2048;
const FKP_PAGE: usize = 5;

fn record(ver: u16, ty: u16, body: &[u8]) -> Vec<u8> {
    [&ver.to_le_bytes()[..], &ty.to_le_bytes(), &(body.len() as u32).to_le_bytes(), body].concat()
}

/// WordArt of type `kind`, 200 by 60pt, saying `text`, with the options `list`, as an inline picture.
fn picture(kind: u16, text: &str, list: &[(u16, u32)]) -> Vec<u8> {
    let [text, font] = [text, "Verdana"].map(|t| t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>());
    let mut options: Vec<u8> = [(0xC0C0, text.len() as u32), (0xC0C5, font.len() as u32)].iter().chain(list).flat_map(|(id, v): &(u16, u32)| [&id.to_le_bytes()[..], &v.to_le_bytes()].concat()).collect();
    options.extend([text, font].concat());
    let shape = [record(kind << 4 | 2, 0xF00A, &[1, 4, 0, 0, 0, 0xA, 0, 0]), record((list.len() as u16 + 2) << 4 | 3, 0xF00B, &options)].concat();
    let shape = record(0xF, 0xF004, &shape);
    let mut out = ((0x44 + shape.len()) as u32).to_le_bytes().to_vec();
    for v in [0x44u16, 0x64] {
        out.extend(v.to_le_bytes());
    }
    out.resize(28, 0);
    // The size it had, and how many thousandths of that it has.
    for v in [2000u16, 1200, 2000, 1000] {
        out.extend(v.to_le_bytes());
    }
    out.resize(0x44, 0);
    out.extend(shape);
    out
}

/// A one-paragraph .doc of 8-bit `text`; the character at `special.0` has the properties `special.1`.
fn open(text: &str, special: (usize, &[u8]), data: &[u8]) -> Document {
    let mut word = vec![0u8; (FKP_PAGE + 1) * 512];
    let mut put = |at: usize, b: &[u8]| word[at..at + b.len()].copy_from_slice(b);
    put(0, &0xA5ECu16.to_le_bytes());
    put(2, &193u16.to_le_bytes());
    put(0x18, &(TEXT_AT as u32).to_le_bytes());
    put(0x20, &14u16.to_le_bytes());
    put(0x3E, &22u16.to_le_bytes());
    put(0x4C, &(text.len() as u32 + 1).to_le_bytes());
    put(TEXT_AT, text.as_bytes());
    put(TEXT_AT + text.len(), b"\r");
    // Character properties: one run before, the special one, and one after.
    let page = FKP_PAGE * 512;
    let ends = [0, special.0, special.0 + 1, text.len() + 1].map(|c| ((TEXT_AT + c) as u32).to_le_bytes()).concat();
    put(page, &ends);
    put(page + 17, &[100]);
    put(page + 200, &[special.1.len() as u8]);
    put(page + 201, special.1);
    put(page + 511, &[3]);
    // The table stream: where the properties are, then two fonts.
    let mut table = [TEXT_AT as u32, (TEXT_AT + text.len() + 1) as u32, FKP_PAGE as u32].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>();
    let fonts_at = table.len();
    table.extend([2, 0, 0, 0]);
    for f in ["Arial", "Wingdings"] {
        let name: Vec<u8> = f.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        table.push((39 + name.len()) as u8);
        table.extend([0; 39]);
        table.extend(name);
    }
    for (i, at, len) in [(12, 0, fonts_at), (15, fonts_at, table.len() - fonts_at)] {
        put(0x9A + i * 8, &[at as u32, len as u32].map(u32::to_le_bytes).concat());
    }
    let mut cfb = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
    for (name, b) in [("/WordDocument", &word[..]), ("/0Table", &table), ("/Data", data)] {
        cfb.create_stream(name).unwrap().write_all(b).unwrap();
    }
    cfb.flush().unwrap();
    quire_formats::open(&cfb.into_inner().into_inner(), "art.doc").unwrap()
}

fn drawing(d: &Document) -> &Drawing {
    let [Inline::Shape(s)] = &d.para(Story::Body, &[0]).unwrap().objects[..] else { panic!("one drawing") };
    s
}

#[test]
fn wordart_of_a_doc_is_drawn_and_saved() {
    // Trimmed, kerned and fitted; red, without an outline; its text at the right.
    let art = picture(147, "One\r\nTwo & \"three\"", &[(0xC2, 3), (0xFF, 0x5700_5700), (0x181, 0xFF), (0x1FF, 0x80000)]);
    // sprmCPicLocation 0, sprmCFSpec.
    let d = open("a\x01b", (1, &[0x03, 0x6A, 0, 0, 0, 0, 0x55, 0x08, 1]), &art);
    let saved = quire_formats::open(&quire_formats::save(&d, quire_formats::SaveFormat::Docx).unwrap(), "art.docx").unwrap();
    for d in [&d, &saved] {
        let s = drawing(d);
        assert_eq!((s.cx, s.cy), (200 * 12_700, 60 * 12_700));
        let part = &s.parts[0];
        assert_eq!((part.fill, part.line), (Some(0xFF00_00FF), None));
        let text = part.text[0].as_para().unwrap();
        assert_eq!(text.text.to_string(), "One\nTwo & \"three\"");
        assert_eq!(text.runs[0].props.fonts, quire_model::Fonts::all("Verdana"));
        let path = part.effects.text_path.as_ref().unwrap();
        // An arch, a line and another arch.
        assert!(path.fit && path.trim && path.runs_along() && path.align == Align::Right);
    }
}

#[test]
fn a_picture_filling_wordart_isnt_drawn() {
    let d = open("a\x01b", (1, &[0x03, 0x6A, 0, 0, 0, 0, 0x55, 0x08, 1]), &picture(136, "DRAFT", &[(0x186, 1)]));
    let part = &drawing(&d).parts[0];
    assert_eq!((part.fill, part.line, part.line_w), (None, Some(0xFF), 0.75));
}

fn vml(kind: u16, attrs: &str, style: &str) -> Drawing {
    let xml = format!(
        r##"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"><w:body><w:p><w:r><w:pict><v:shape type="#_x0000_t{kind}" style="width:200pt;height:60pt;{style}" {attrs}><v:textpath style="v-text-spacing:2" string="HOH"/></v:shape></w:pict></w:r></w:p></w:body></w:document>"##
    );
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    drawing(&quire_formats::open(&zip.finish().unwrap().into_inner(), "a.docx").unwrap()).clone()
}

#[test]
fn every_built_in_type_has_its_lines() {
    let lines = |kind| {
        let d = vml(kind, "", "");
        let path = d.parts[0].effects.text_path.clone().unwrap();
        let Geom::Paths(p) = &path.lines else { panic!() };
        (p.iter().map(|p| p.2.matches('M').count()).sum::<usize>(), path.fit)
    };
    for kind in 136..=175 {
        let want = match kind {
            144..=146 => (1, true),
            147 => (3, true),
            151 | 166 => (if kind == 151 { 6 } else { 4 }, false),
            167 => (6, false),
            _ => (2, false),
        };
        assert_eq!(lines(kind), want, "{kind}");
    }
}

#[test]
fn fill_flip_and_spacing() {
    let d = vml(136, "", "flip:x");
    assert_eq!((d.parts[0].fill, d.parts[0].flip_h, d.parts[0].flip_v), (Some(0xFFFF_FFFF), true, false));
    assert_eq!(d.parts[0].effects.text_path.as_ref().unwrap().spacing, 2.0);
    let d = vml(136, r#"filled="f""#, "");
    assert_eq!((d.parts[0].fill, d.parts[0].line), (None, Some(0xFF)));
}
