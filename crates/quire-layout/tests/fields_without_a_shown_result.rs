//! Fields whose saved result Word doesn't print (measured in Word: each field between `a` and `z`,
//! with the saved result `RES`).
use std::sync::Arc;

use quire_layout::*;
use quire_model::*;

/// The text drawn for a field with the saved result `RES`.
fn shown(instr: &str) -> String {
    let mut p = Paragraph::new("az", Arc::default());
    let field = Field { kind: FieldKind::Other, instr: instr.into(), result: "RES".into(), form: None };
    p.insert_object(1, Inline::Field(field), &Arc::default());
    let d = Document { body: vec![Block::para(p)], ..Default::default() };
    let l = Engine::new().layout(&d);
    let Some(Item::Para(pp)) = l.pages[0].items.iter().find(|i| matches!(i, Item::Para(_))) else { panic!("no paragraph") };
    let Some(ObjBox::Text { text, .. }) = pp.layout.shaped.objects.first() else { panic!("no field") };
    text.to_string()
}

#[test]
fn ask_and_marking_fields_show_nothing() {
    for instr in [r#" ASK bm "Prompt?" "#, r#" SET bm "Value" "#, r#" TC "Entry" "#, r#" XE "Entry" "#, r#" TA \l "Entry" "#, r#" RD "file.doc" "#, " PRIVATE ", r#" PRINT "x" "#] {
        assert_eq!(shown(instr), "", "{instr}");
    }
    // FILLIN, which also prompts, does show its answer.
    for instr in [r#" FILLIN "Prompt?" "#, " NEXT ", " MERGEREC "] {
        assert_eq!(shown(instr), "RES", "{instr}");
    }
}

#[test]
fn buttons_show_their_display_text() {
    assert_eq!(shown(" MACROBUTTON Foo Click "), "Click ");
    assert_eq!(shown(" GOTOBUTTON bm Click "), "Click ");
}
