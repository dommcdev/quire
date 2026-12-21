//! Fields of a .doc that Word shows from their instruction or form settings, having no result: a
//! MACROBUTTON's text in its own font (Word draws Wingdings `o` as a 14.2pt wide empty box at 16pt,
//! before the text after the field), and form checkboxes and drop-downs.

use std::io::Write as _;

use quire_model::{Field, Inline, Paragraph};

const TEXT_AT: usize = 2048;
const FKP_PAGE: usize = 5;

/// A field's settings in the Data stream: a header the size of a picture's, then `FFData`.
fn form_data(bits: u16, default: u16, list: &[&str]) -> Vec<u8> {
    let string = |s: &str| -> Vec<u8> { std::iter::once(s.len() as u16).chain(s.encode_utf16()).flat_map(u16::to_le_bytes).collect() };
    let mut b = vec![0xFF; 4];
    b.extend([bits, 0, 20].iter().flat_map(|v| v.to_le_bytes()));
    b.extend(string("Name"));
    b.extend([0, 0]);
    b.extend(default.to_le_bytes());
    b.extend([0; 5 * 4]);
    if !list.is_empty() {
        b.extend([0xFFFF, list.len() as u16, 0].iter().flat_map(|v| v.to_le_bytes()));
        b.extend(list.iter().flat_map(|s| string(s)));
    }
    let mut out = ((0x44 + b.len()) as u32).to_le_bytes().to_vec();
    out.extend(0x44u16.to_le_bytes());
    out.resize(0x44, 0);
    out.extend(b);
    out
}

/// A one-paragraph .doc of 8-bit `text`; the character at `special.0` has the properties `special.1`.
fn open(text: &str, special: (usize, &[u8]), data: &[u8]) -> Paragraph {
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
    let doc = quire_formats::open(&cfb.into_inner().into_inner(), "fields.doc").unwrap();
    doc.body[0].as_para().unwrap().clone()
}

fn field(p: &Paragraph) -> &Field {
    let [Inline::Field(f)] = &p.objects[..] else { panic!("one field, not {:?}", p.objects) };
    f
}

#[test]
fn macro_button_shows_its_text_as_the_symbol_it_is() {
    // sprmCRgFtc0: Wingdings.
    let p = open("\x13 MACROBUTTON Toggle o\x15after", (21, &[0x4F, 0x4A, 1, 0]), &[]);
    assert_eq!(&*field(&p).instr, "MACROBUTTON Toggle \u{25A1}");
    assert!(p.plain_text().ends_with("after"));
}

#[test]
fn form_checkbox_and_drop_down_keep_their_settings() {
    // sprmCPicLocation 0, sprmCFSpec.
    let at_0: &[u8] = &[0x03, 0x6A, 0, 0, 0, 0, 0x55, 0x08, 1];
    let p = open("\x13 FORMCHECKBOX \x01\x15after", (15, at_0), &form_data(1 | 1 << 2, 0, &[]));
    assert_eq!(&*field(&p).instr, "FORMCHECKBOX");
    assert!(field(&p).form.as_deref().unwrap().contains(r#"<w:checkBox><w:sizeAuto/><w:default w:val="0"/><w:checked w:val="1"/></w:checkBox>"#));

    // (A result of 25 is none: it shows the default.)
    let p = open("\x13 FORMDROPDOWN \x01\x15after", (15, at_0), &form_data(2 | 25 << 2, 1, &["One", "Two"]));
    assert!(field(&p).form.as_deref().unwrap().contains(r#"<w:ddList><w:default w:val="1"/><w:listEntry w:val="One"/><w:listEntry w:val="Two"/></w:ddList>"#));
}
