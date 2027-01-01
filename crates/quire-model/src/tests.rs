use std::sync::Arc;

use crate::*;

fn doc_with(paras: &[&str]) -> Document {
    let mut d = Document::default();
    d.body = paras
        .iter()
        .map(|t| Block::para(Paragraph::new(t, Arc::default())))
        .collect();
    d
}

fn texts(d: &Document) -> Vec<String> {
    d.body
        .iter()
        .filter_map(|b| b.as_para())
        .map(|p| p.text.clone())
        .collect()
}

#[test]
fn typing_and_undo() {
    let mut e = Editor::new(Document::default());
    e.type_text("Hello");
    e.now = 5.0;
    e.type_text(" world");
    assert_eq!(texts(&e.doc), ["Hello world"]);
    e.undo();
    assert_eq!(texts(&e.doc), ["Hello"]);
    e.redo();
    assert_eq!(texts(&e.doc), ["Hello world"]);
}

#[test]
fn enter_backspace_join() {
    let mut e = Editor::new(doc_with(&["abcdef"]));
    e.move_to(Pos::body(&[0], 3), false);
    e.enter();
    assert_eq!(texts(&e.doc), ["abc", "def"]);
    assert_eq!(e.sel.focus, Pos::body(&[1], 0));
    e.backspace(false);
    assert_eq!(texts(&e.doc), ["abcdef"]);
    assert_eq!(e.sel.focus, Pos::body(&[0], 3));
}

#[test]
fn bold_range_splits_runs() {
    let mut e = Editor::new(doc_with(&["one two three"]));
    e.sel = Selection {
        anchor: Pos::body(&[0], 4),
        focus: Pos::body(&[0], 7),
    };
    e.toggle_bold();
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.runs.len(), 3);
    assert_eq!(p.run_range(1), 4..7);
    assert_eq!(p.runs[1].props.bold, Some(true));
    // Typing inside the bold run stays bold.
    e.move_to(Pos::body(&[0], 5), false);
    e.type_text("X");
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.text, "one tXwo three");
    assert_eq!(p.run_range(1), 4..8);
}

#[test]
fn pending_format_on_caret() {
    let mut e = Editor::new(doc_with(&["ab"]));
    e.move_to(Pos::body(&[0], 1), false);
    e.toggle_bold();
    e.type_text("X");
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.text, "aXb");
    assert_eq!(p.runs.len(), 3);
    assert_eq!(p.runs[1].props.bold, Some(true));
}

#[test]
fn delete_across_paragraphs() {
    let mut e = Editor::new(doc_with(&["first", "middle", "last"]));
    e.sel = Selection {
        anchor: Pos::body(&[0], 2),
        focus: Pos::body(&[2], 2),
    };
    e.type_text("X");
    assert_eq!(texts(&e.doc), ["fiXst"]);
}

#[test]
fn tables_insert_and_navigate() {
    let mut e = Editor::new(doc_with(&["before"]));
    e.move_to(Pos::body(&[0], 6), false);
    e.insert_table(2, 3);
    assert!(matches!(e.doc.body[1], Block::Table(_)));
    assert_eq!(e.sel.focus.path.as_slice(), &[1, 0, 0, 0]);
    e.type_text("a1");
    // Every cell is reachable in order.
    let paths = e.doc.para_paths(Story::Body);
    assert_eq!(paths.len(), 1 + 6 + 1);
    let next = e.doc.next_para(Story::Body, &[1, 0, 0, 0]).unwrap();
    assert_eq!(next.as_slice(), &[1, 0, 1, 0]);
    let after = e.doc.next_para(Story::Body, &[1, 1, 2, 0]).unwrap();
    assert_eq!(after.as_slice(), &[2]);
    let before = e.doc.prev_para(Story::Body, &[2]).unwrap();
    assert_eq!(before.as_slice(), &[1, 1, 2, 0]);
    e.doc.insert_row(Story::Body, &[1], 0, true);
    e.doc.insert_column(Story::Body, &[1], 2, true);
    let t = e.doc.table(Story::Body, &[1]).unwrap();
    assert_eq!(t.rows.len(), 3);
    assert_eq!(t.grid.len(), 4);
    assert!(t.rows.iter().all(|r| r.cells.len() == 4));
}

#[test]
fn lists_toggle_and_continue() {
    let mut e = Editor::new(doc_with(&["a", "b", "c"]));
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[1], 0),
    };
    e.toggle_list(ListKind::Numbered);
    let nr = |e: &Editor, i: u32| e.doc.para(Story::Body, &[i]).unwrap().props.numbering;
    let first = nr(&e, 0).unwrap().unwrap();
    assert_eq!(nr(&e, 1), Some(Some(first)));
    e.move_to(Pos::body(&[2], 0), false);
    e.toggle_list(ListKind::Numbered);
    assert_eq!(nr(&e, 2), Some(Some(first)), "continues the list above");
    // Enter on an empty item leaves the list.
    e.move_to(Pos::body(&[2], 1), false);
    e.enter();
    e.enter();
    assert!(matches!(nr(&e, 3), None | Some(None)));
}

/// Restarting a list starts a new count from the caret's item; continuing joins it back.
#[test]
fn lists_restart_and_continue_numbering() {
    let mut e = Editor::new(doc_with(&["a", "b", "c"]));
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[2], 0),
    };
    e.toggle_list(ListKind::Numbered);
    let labels = |e: &Editor| -> Vec<String> {
        let mut c = crate::numbering::Counter::default();
        (0..3u32)
            .map(|i| {
                let p = e.doc.para(Story::Body, &[i]).unwrap();
                let nr = e
                    .doc
                    .styles
                    .resolve_para(&p.props, &e.doc.numbering)
                    .numbering
                    .flatten()
                    .unwrap();
                c.next(&e.doc.numbering, nr).unwrap()
            })
            .collect()
    };
    assert_eq!(labels(&e), ["1.", "2.", "3."]);
    e.move_to(Pos::body(&[1], 0), false);
    assert!(e.restart_numbering(1));
    assert_eq!(labels(&e), ["1.", "1.", "2."]);
    assert!(e.continue_numbering());
    assert_eq!(labels(&e), ["1.", "2.", "3."]);
    e.move_to(Pos::body(&[2], 0), false);
    assert!(e.restart_numbering(5));
    assert_eq!(labels(&e), ["1.", "2.", "5."]);
}

#[test]
fn style_resolution() {
    let d = Document::default();
    let p = Paragraph::new("x", Arc::default()).with_style("Heading1");
    let pp = d.styles.resolve_para(&p.props, &d.numbering);
    assert_eq!(pp.space_before, Some(400));
    assert_eq!(pp.keep_next, Some(true));
    let c = d
        .styles
        .resolve_char(Some("Heading1"), &CharProps::default());
    assert_eq!(c.size, Some(40));
    assert_eq!(c.fonts.ascii, Some(FontRef::Name("Arial".into())));
}

#[test]
fn last_default_style_wins() {
    // Two paragraph styles marked `w:default="1"`: Word uses the last one.
    let mut d = Document::default();
    let st = Arc::make_mut(&mut d.styles);
    let normal = st.styles.iter().position(|s| &*s.id == "Normal").unwrap();
    let title = st.styles.iter().position(|s| &*s.id == "Title").unwrap();
    assert!(normal < title);
    st.styles[normal].is_default = true;
    st.styles[title].is_default = true;
    assert_eq!(d.styles.para_style_id(&ParaProps::default()), Some("Title"));
}

#[test]
fn heading_enter_makes_normal() {
    let mut d = doc_with(&["Title"]);
    if let Block::Para(p) = &mut d.body[0] {
        Arc::make_mut(p).props.style = Some("Heading1".into());
    }
    let mut e = Editor::new(d);
    e.move_to(Pos::body(&[0], 5), false);
    e.enter();
    let p = e.doc.para(Story::Body, &[1]).unwrap();
    assert_eq!(p.props.style, None);
}

#[test]
fn objects_follow_text() {
    let mut e = Editor::new(doc_with(&["ab"]));
    e.move_to(Pos::body(&[0], 1), false);
    e.insert_image("image1.png".into(), 10.0, 10.0);
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.objects.len(), 1);
    p.check();
    e.move_to(Pos::body(&[0], 1), false);
    e.enter();
    let p1 = e.doc.para(Story::Body, &[1]).unwrap();
    assert_eq!(p1.objects.len(), 1);
    e.backspace(false);
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.objects.len(), 1);
    p.check();
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[0], p.len()),
    };
    e.backspace(false);
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert!(p.objects.is_empty() && p.text.is_empty());
}

#[test]
fn merge_and_unmerge_cells() {
    let mut d = Document::default();
    let mark: Arc<CharProps> = Arc::default();
    d.body = vec![Block::Table(Arc::new(Table::new(3, 3, 9000, mark.clone())))];
    // Put text in each cell of the first two rows.
    for r in 0..2u32 {
        for c in 0..3u32 {
            let p = Pos::body(&[0, r, c, 0], 0);
            d.insert_text(&p, &format!("{r}{c}"), &mark);
        }
    }
    // Rows 0–1, columns 0–1.
    let at = d.merge_cells(Story::Body, &[0], (0, 0), (1, 1)).unwrap();
    assert_eq!(at.path.as_slice(), &[0, 0, 0, 0]);
    let t = d.table(Story::Body, &[0]).unwrap();
    assert_eq!(t.rows[0].cells.len(), 2);
    assert_eq!(t.rows[0].cells[0].props.grid_span, 2);
    assert_eq!(t.rows[0].cells[0].props.v_merge, VMerge::Restart);
    assert_eq!(t.rows[1].cells[0].props.v_merge, VMerge::Continue);
    let text: Vec<String> = t.rows[0].cells[0]
        .blocks
        .iter()
        .filter_map(|b| b.as_para())
        .map(|p| p.text.clone())
        .collect();
    assert_eq!(text, ["00", "01", "10", "11"]);
    assert_eq!(t.rows[2].cells.len(), 3);
    d.unmerge_cell(Story::Body, &[0], 0, 0);
    let t = d.table(Story::Body, &[0]).unwrap();
    assert_eq!(t.rows[0].cells.len(), 3);
    assert_eq!(t.rows[1].cells.len(), 3);
    assert!(t.rows.iter().all(|r| r
        .cells
        .iter()
        .all(|c| c.props.v_merge == VMerge::None && c.span() == 1)));
}

#[test]
fn comments_add_reply_resolve_delete() {
    let mut e = Editor::new(doc_with(&["Hello world"]));
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[0], 5),
    };
    let id = e
        .add_comment("Ann", "A", "2026-01-01T00:00:00Z", "Check this")
        .unwrap();
    let r = e.reply_comment(id, "Bob", "B", "2026-01-02T00:00:00Z", "Done");
    assert_eq!(e.doc.comments.len(), 2);
    assert_eq!(e.doc.comments[1].parent, Some(id));
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert!(p
        .markers
        .iter()
        .any(|m| m.kind == MarkerKind::CommentStart(id) && m.at == 0));
    assert!(p
        .markers
        .iter()
        .any(|m| m.kind == MarkerKind::CommentEnd(id) && m.at == 5));
    e.resolve_comment(id, true);
    assert!(e.doc.comments.iter().all(|c| c.done));
    e.delete_comment(id);
    assert!(e.doc.comments.is_empty());
    assert!(e.doc.para(Story::Body, &[0]).unwrap().markers.is_empty());
    let _ = r;
}

#[test]
fn suggesting_insert_delete_accept_reject() {
    let mut e = Editor::new(doc_with(&["Hello world"]));
    e.suggesting = Some(("Ann".into(), "2026-01-01T00:00:00Z".into()));
    // Type " big" before "world".
    e.move_to(Pos::body(&[0], 5), false);
    e.type_text(" big");
    // Strike "world" (a suggested deletion), then backspace over our own insertion's last char.
    e.sel = Selection {
        anchor: Pos::body(&[0], 10),
        focus: Pos::body(&[0], 15),
    };
    e.backspace(false);
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.text, "Hello big world");
    let ch = e.doc.changes();
    assert_eq!(ch.len(), 2);
    assert_eq!((ch[0].kind, ch[0].text.as_str()), (RevKind::Insert, " big"));
    assert_eq!(
        (ch[1].kind, ch[1].text.as_str()),
        (RevKind::Delete, "world")
    );
    // Deleting inside our own insertion really deletes.
    e.move_to(Pos::body(&[0], 9), false);
    e.backspace(false);
    assert_eq!(
        e.doc.para(Story::Body, &[0]).unwrap().text,
        "Hello bi world"
    );
    // Accept the insertion, reject the deletion.
    let (ins, del) = (ch[0].id, ch[1].id);
    e.resolve_changes(Some(ins), true);
    e.resolve_changes(Some(del), false);
    let p = e.doc.para(Story::Body, &[0]).unwrap();
    assert_eq!(p.text, "Hello bi world");
    assert!(p.runs.iter().all(|r| r.props.rev.is_none()));
    // A suggested paragraph break, rejected, joins the paragraphs again.
    e.move_to(Pos::body(&[0], 5), false);
    e.enter();
    assert_eq!(e.doc.body.len(), 2);
    e.resolve_changes(None, false);
    assert_eq!(e.doc.body.len(), 1);
    assert_eq!(
        e.doc.para(Story::Body, &[0]).unwrap().text,
        "Hello bi world"
    );
    // Accepting a deletion removes the text.
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[0], 6),
    };
    e.delete_forward(false);
    e.resolve_changes(None, true);
    assert_eq!(e.doc.para(Story::Body, &[0]).unwrap().text, "bi world");
}

#[test]
fn printing_without_markup_keeps_revision_cuts() {
    let mut d = doc_with(&["VAVAVAVA", "Hello AV world", "Hello", " world"]);
    let revision = |kind, id| {
        Arc::new(Revision {
            kind,
            id,
            author: "Reviewer".into(),
            date: Some("2026-01-01T00:00:00Z".into()),
        })
    };
    let p = d.para_mut(Story::Body, &[0]).unwrap();
    p.format_range(2, 4, &|c| c.rev = Some(revision(RevKind::Insert, 1)));
    p.format_range(4, 6, &|c| c.rev = Some(revision(RevKind::Insert, 2)));
    d.para_mut(Story::Body, &[1])
        .unwrap()
        .format_range(5, 8, &|c| c.rev = Some(revision(RevKind::Delete, 3)));
    Arc::make_mut(&mut d.para_mut(Story::Body, &[2]).unwrap().mark).rev =
        Some(revision(RevKind::Delete, 4));

    // Word's TJs start again after the two adjacent same-author insertions as a unit, at
    // the hidden deletion, and at the hidden paragraph mark.
    d.hide_markup_for_printing();
    assert_eq!(texts(&d), ["VAVAVAVA", "Hello world", "Hello world"]);
    let ends = |i| {
        d.para(Story::Body, &[i])
            .unwrap()
            .runs
            .iter()
            .map(|r| r.end)
            .collect::<Vec<_>>()
    };
    assert_eq!(ends(0), [2, 6, 8]);
    assert_eq!(ends(1), [5, 11]);
    assert_eq!(ends(2), [5, 11]);
}

#[test]
fn adjacent_suggested_deletions_merge() {
    let mut e = Editor::new(doc_with(&["one two three"]));
    e.suggesting = Some(("Ann".into(), "2026-01-01T00:00:00Z".into()));
    e.move_to(Pos::body(&[0], 13), false);
    for _ in 0..6 {
        e.backspace(false);
    }
    let ch = e.doc.changes();
    assert_eq!(ch.len(), 1, "{ch:?}");
    assert_eq!(ch[0].text, " three");
}

#[test]
fn drag_drop_move_selection_and_undo() {
    let mut e = Editor::new(doc_with(&["alpha beta gamma"]));
    // Drag "alpha " forward to the end.
    e.sel = Selection {
        anchor: Pos::body(&[0], 0),
        focus: Pos::body(&[0], 6),
    };
    assert!(e.move_selection(Pos::body(&[0], 16)));
    assert_eq!(
        e.doc.para(Story::Body, &[0]).unwrap().text,
        "beta gammaalpha "
    );
    // Single undo restores the original text.
    assert!(e.undo());
    assert_eq!(
        e.doc.para(Story::Body, &[0]).unwrap().text,
        "alpha beta gamma"
    );
    // Drag "gamma" backward to the start.
    e.sel = Selection {
        anchor: Pos::body(&[0], 11),
        focus: Pos::body(&[0], 16),
    };
    assert!(e.move_selection(Pos::body(&[0], 0)));
    assert_eq!(
        e.doc.para(Story::Body, &[0]).unwrap().text,
        "gammaalpha beta "
    );
}

/// The other toggle properties (outline, shadow, emboss, imprint, vanish) flip the same way, so a
/// character style identical to its paragraph style shows plain text (Word, tdf154370).
#[test]
fn toggle_property_xor_covers_effects_and_vanish() {
    let mut para = Style::para("PS", "PS");
    para.chars.emboss = Some(true);
    para.chars.hidden = Some(true);
    let mut ch = Style::para("CS", "CS");
    ch.kind = StyleKind::Character;
    ch.chars.emboss = Some(true);
    ch.chars.hidden = Some(true);
    let mut shadow = Style::para("CSShadow", "CSShadow");
    shadow.kind = StyleKind::Character;
    shadow.chars.shadow = Some(true);
    let ss = StyleSheet::new(CharProps::default(), ParaProps::default(), vec![para, ch, shadow]);
    let r = ss.resolve_char(Some("PS"), &CharProps { style: Some("CS".into()), ..Default::default() });
    assert_eq!((r.emboss, r.hidden), (Some(false), Some(false)));
    // A character style that adds an effect the paragraph lacks keeps it.
    let r = ss.resolve_char(None, &CharProps { style: Some("CSShadow".into()), ..Default::default() });
    assert_eq!(r.shadow, Some(true));
}

#[test]
fn toggle_property_xor_in_char_style() {
    let mut quote = Style::para("Quote", "Quote");
    quote.chars.italic = Some(true);
    let mut emph = Style::para("Emphasis", "Emphasis");
    emph.kind = StyleKind::Character;
    emph.chars.italic = Some(true);
    let ss = StyleSheet::new(
        CharProps::default(),
        ParaProps::default(),
        vec![quote, emph],
    );
    // Italic character style inside italic paragraph style toggles off (upright).
    let r = ss.resolve_char(
        Some("Quote"),
        &CharProps {
            style: Some("Emphasis".into()),
            ..Default::default()
        },
    );
    assert_eq!(r.italic, Some(false));
    // Direct formatting still overrides explicitly.
    let r2 = ss.resolve_char(
        Some("Quote"),
        &CharProps {
            style: Some("Emphasis".into()),
            italic: Some(true),
            ..Default::default()
        },
    );
    assert_eq!(r2.italic, Some(true));
}

/// Measured in Word (modes 11, 12, 14, 15): a character style's highlight does not print and
/// does not override a paragraph style's, though its shading does; direct highlight still wins.
#[test]
fn character_style_highlight_is_not_shown() {
    let mut para = Style::para("PS", "PS");
    para.chars.highlight = Some(Highlight::from_name("cyan"));
    let mut ch = Style::para("CS", "CS");
    ch.kind = StyleKind::Character;
    ch.chars.highlight = Some(Highlight::from_name("yellow"));
    ch.chars.shading = Some(Rgb(0xFFFF00));
    let ss = StyleSheet::new(CharProps::default(), ParaProps::default(), vec![para, ch]);
    let direct = CharProps { style: Some("CS".into()), ..Default::default() };
    let r = ss.resolve_char(None, &direct);
    assert_eq!((r.highlight, r.shading), (None, Some(Rgb(0xFFFF00))));
    assert_eq!(ss.resolve_char(Some("PS"), &direct).highlight, Some(Highlight::from_name("cyan")));
    let direct = CharProps { highlight: Some(Highlight::from_name("green")), ..direct };
    assert_eq!(ss.resolve_char(None, &direct).highlight, Some(Highlight::from_name("green")));
}

/// Measured in Word, which prints modes 11, 12, 14 and 15 like this.
#[test]
fn highlights_have_the_webs_colours_from_word_2010_on() {
    let shown = |mode, name| Highlight::from_name(name).shown(&Settings { compat_mode: mode, ..Default::default() }).unwrap().0;
    for (name, old, new) in [("lightGray", 0xC0C0C0, 0xD3D3D3), ("darkGreen", 0x008000, 0x006400), ("darkMagenta", 0x800080, 0x800080)] {
        assert_eq!([11, 12, 14, 15].map(|m| shown(m, name)), [old, old, new, new], "{name}");
    }
}
