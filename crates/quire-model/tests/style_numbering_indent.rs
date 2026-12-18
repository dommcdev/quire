use quire_model::numbering::*;
use quire_model::style::*;
use quire_model::*;

/// A list a paragraph style brings puts its level's indents over the styles it's based on; the
/// style itself and styles based on it keep their own indents (Word, LibreOffice tdf#174337).
#[test]
fn style_list_indents_yield_to_the_style() {
    let mut n = Numbering::default();
    let id = n.add_levels(vec![Level::new(0, NumFormat::Decimal, "%1.", 720, 360)]);
    let num = Some(Some(NumRef { num_id: id, level: 0 }));
    let mut base = Style::para("Base", "Base");
    base.para.indent_left = Some(4800);
    let mut listed = Style::para("Listed", "Listed");
    listed.based_on = Some("Base".into());
    listed.para.numbering = num;
    let mut own = Style::para("Own", "Own");
    own.based_on = Some("Base".into());
    own.para.numbering = num;
    own.para.indent_left = Some(2400);
    let ss = StyleSheet::new(CharProps::default(), ParaProps::default(), vec![base, listed, own]);
    let with = |s: &str| ParaProps { style: Some(s.into()), ..Default::default() };
    assert_eq!(ss.resolve_para(&with("Listed"), &n).indent_left, Some(720), "the level beats the base style");
    assert_eq!(ss.resolve_para(&with("Own"), &n).indent_left, Some(2400), "the listing style's own indent wins");
    let direct = ParaProps { numbering: num, ..with("Own") };
    assert_eq!(ss.resolve_para(&direct, &n).indent_left, Some(720), "a list set on the paragraph beats the style");
}

/// Taking the list off a paragraph (`w:numId` 0) takes the styles' left and first-line indents
/// with it; the paragraph's own indent still applies (measured in Word).
#[test]
fn num_id_zero_drops_style_indents() {
    let n = Numbering::default();
    let mut hang = Style::para("Hang", "Hang");
    hang.para.indent_left = Some(567);
    hang.para.indent_first = Some(-567);
    let ss = StyleSheet::new(CharProps::default(), ParaProps::default(), vec![hang]);
    let off = ParaProps { style: Some("Hang".into()), numbering: Some(None), ..Default::default() };
    let r = ss.resolve_para(&off, &n);
    assert_eq!((r.indent_left, r.indent_first), (Some(0), Some(0)));
    let r = ss.resolve_para(&ParaProps { indent_left: Some(1136), ..off.clone() }, &n);
    assert_eq!((r.indent_left, r.indent_first), (Some(1136), Some(0)));
    let kept = ss.resolve_para(&ParaProps { style: Some("Hang".into()), ..Default::default() }, &n);
    assert_eq!((kept.indent_left, kept.indent_first), (Some(567), Some(-567)));
}
