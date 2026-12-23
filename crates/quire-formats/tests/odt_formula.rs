//! An ODF formula object is an equation, not the picture that comes with it, and stands as its
//! paragraph is aligned (measured in Word).

use std::io::{Cursor, Write};

use quire_model::Inline;

fn omml(align: &str, math: &str) -> String {
    let ns = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut part = |name: &str, data: &[u8]| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    };
    part("mimetype", b"application/vnd.oasis.opendocument.text");
    part("Object 1/content.xml", format!(r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><semantics><mrow>{math}</mrow><annotation encoding="StarMath 5.0">x</annotation></semantics></math>"#).as_bytes());
    part("ObjectReplacements/Object 1", b"a picture of it");
    let frame = r#"<draw:frame text:anchor-type="as-char" svg:width="1in" svg:height="0.4in"><draw:object xlink:href="./Object 1"/><draw:image xlink:href="./ObjectReplacements/Object 1"/></draw:frame>"#;
    part(
        "content.xml",
        format!(r#"<office:document-content {ns}><office:automatic-styles><style:style style:name="P1" style:family="paragraph"><style:paragraph-properties fo:text-align="{align}"/></style:style></office:automatic-styles><office:body><office:text><text:p text:style-name="P1">{frame}</text:p></office:text></office:body></office:document-content>"#).as_bytes(),
    );
    let doc = quire_formats::open(&zip.finish().unwrap().into_inner(), "a.odt").unwrap();
    let x = equation(&doc);
    // Saving keeps it.
    let again = quire_formats::save(&doc, quire_formats::SaveFormat::Odt).unwrap();
    assert_eq!(equation(&quire_formats::open(&again, "a.odt").unwrap()), x);
    x
}

fn equation(doc: &quire_model::Document) -> String {
    let p = doc.body[0].as_para().unwrap();
    p.objects
        .iter()
        .find_map(|o| match o {
            Inline::Opaque(x) => Some(x.to_string()),
            _ => None,
        })
        .expect("an equation")
}

#[test]
fn set_as_its_paragraph_is() {
    for (align, jc) in [("start", "left"), ("center", "center"), ("end", "right"), ("justify", "left")] {
        assert!(omml(align, "<mi>x</mi>").contains(&format!("<m:jc m:val=\"{jc}\"/>")), "{align}");
    }
}

#[test]
fn sums_and_names() {
    let x = omml("start", "<munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover><mi>sin</mi><msup><mi>c</mi><mn>2</mn></msup>");
    assert!(x.contains("<m:chr m:val=\"∑\"/><m:limLoc m:val=\"undOvr\"/>"), "{x}");
    // What follows is the sum's operand; a name is upright.
    assert!(x.contains("<m:e><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>sin</m:t></m:r></m:e></m:nary><m:sSup>"), "{x}");
    assert!(x.contains("<m:r><m:t>c</m:t></m:r>"), "{x}");
}

#[test]
fn all_kinds_are_kept() {
    let x = omml(
        "start",
        "<mfrac><mi>a</mi><mn>2.5</mn></mfrac><msqrt><mi>b</mi><mo>+</mo><mn>1</mn></msqrt><mroot><mi>x</mi><mn>3</mn></mroot><msubsup><mo>∫</mo><mi>a</mi><mi>b</mi></msubsup><mrow><mi>y</mi></mrow><mfenced open=\"[\" close=\"]\"><mi>z</mi></mfenced><mover><mi>v</mi><mo>→</mo></mover><munder><mi>lim</mi><mi>n</mi></munder><msub><mi>k</mi><mn>0</mn></msub><mtext>a &lt; b</mtext><mtable><mtr><mtd><mi>p</mi></mtd><mtd><mi>q</mi></mtd></mtr></mtable>",
    );
    for tag in ["m:f", "m:rad", "m:nary", "m:d", "m:acc", "m:limLow", "m:sSub", "m:nor", "m:mr"] {
        assert!(x.contains(&format!("<{tag}>")) || x.contains(&format!("<{tag}/>")), "{tag}: {x}");
    }
}
