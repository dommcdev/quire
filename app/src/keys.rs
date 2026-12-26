//! Keyboard: editing keys and Google Docs' shortcuts.


use quire_model::numbering::ListKind;
use quire_model::*;
use rune::{Ime, Key, KeyEvent, Tx};

use crate::cmd::{self, Cmd};
use crate::state::App;

/// Whether `c` is the character key `ch` (Command keys arrive lowercased; shifted digits may
/// arrive as their symbol).
fn is(c: char, ch: char) -> bool {
    c.eq_ignore_ascii_case(&ch)
}

/// Keys while no text field has focus. Returns true when handled.
pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.dialog == Some(crate::state::Dialog::VersionHistory) {
        match ev.key {
            Key::Escape => {
                if let Some(p) = &mut s.version_preview && p.confirming {
                    p.confirming = false;
                } else {
                    s.dialog = None;
                }
            }
            Key::PageDown => crate::history::step(s, 1),
            Key::PageUp => crate::history::step(s, -1),
            _ => {}
        }
        return true;
    }
    if tx.focused().is_some() {
        // A dialog or title field has the keyboard; Escape still closes dialogs or inline editors.
        if ev.key == Key::Escape && s.inline_shape_edit {
            cmd::cancel_shape_edit(s, tx);
            return true;
        }
        if ev.key == Key::Escape && s.dialog.is_some() {
            s.dialog = None;
            tx.blur();
            return true;
        }
        if ev.key == Key::Escape && s.find_bar {
            s.find_bar = false;
            s.find.matches.clear();
            tx.blur();
            return true;
        }
        return false;
    }
    s.ed.now = s.now;
    cmd::refresh_suggest_date(s);
    let m = ev.mods;
    // Cropping: Enter or Escape finishes; the rest of the keys leave crop mode as they act.
    if s.crop_mode.is_some() {
        if matches!(ev.key, Key::Enter | Key::Escape) {
            s.crop_mode = None;
            return true;
        }
        s.crop_mode = None;
    }
    if let Key::Command(c) = ev.key {
        let cmd = match c {
            c if is(c, 'x') && m.alt && m.shift => Some(Cmd::Suggesting(true)),
            c if is(c, 'z') && m.alt && m.shift => Some(Cmd::Suggesting(false)),
            c if is(c, 'x') && m.alt => Some(Cmd::SpellingCheck),
            c if is(c, 'c') && m.alt => Some(Cmd::CopyFormat),
            c if is(c, 'v') && m.alt => Some(Cmd::PasteFormat),
            c if is(c, 'b') => Some(Cmd::Bold),
            c if is(c, 'i') => Some(Cmd::Italic),
            c if is(c, 'u') => Some(Cmd::Underline),
            c if is(c, 'z') && m.shift => Some(Cmd::Redo),
            c if is(c, 'z') => Some(Cmd::Undo),
            c if is(c, 'y') => Some(Cmd::Redo),
            c if is(c, 'a') => Some(Cmd::SelectAll),
            c if is(c, 'c') && m.shift => Some(Cmd::WordCount),
            c if is(c, 'c') => Some(Cmd::Copy),
            c if is(c, 'x') && m.shift => Some(Cmd::Strike),
            c if is(c, 'x') => Some(Cmd::Cut),
            c if is(c, 'v') && m.shift => Some(Cmd::PastePlain),
            c if is(c, 'v') => Some(Cmd::Paste),
            c if is(c, 'k') => Some(Cmd::Link),
            c if is(c, 'f') && m.alt => Some(Cmd::Footnote),
            c if is(c, 'd') && m.alt => Some(Cmd::Endnote),
            c if is(c, 'f') && m.shift => Some(Cmd::ToggleChrome),
            c if is(c, 'p') && m.shift => Some(Cmd::ToggleNonPrinting),
            c if is(c, 'a') && m.alt => Some(Cmd::ToggleOutline),
            c if is(c, 'm') && m.alt => Some(Cmd::AddComment),
            c if is(c, 'f') => Some(Cmd::Find),
            c if is(c, 'h') && m.alt && m.shift => Some(Cmd::VersionHistory),
            c if is(c, 'h') => Some(Cmd::FindReplace),
            c if is(c, 's') && m.shift => Some(Cmd::SaveAs),
            c if is(c, 's') => Some(Cmd::Save),
            c if is(c, 'o') => Some(Cmd::Open),
            c if is(c, 'p') => Some(Cmd::Print),
            c if is(c, 'n') && m.shift => Some(Cmd::NewWindow),
            c if is(c, 'n') => Some(Cmd::New),
            c if is(c, 'q') => Some(Cmd::Quit),
            c if is(c, 'l') && m.shift => Some(Cmd::Align(Align::Left)),
            c if is(c, 'e') && m.shift => Some(Cmd::Align(Align::Center)),
            c if is(c, 'r') && m.shift => Some(Cmd::Align(Align::Right)),
            c if is(c, 'j') && m.shift => Some(Cmd::Align(Align::Justify)),
            '7' | '&' if m.shift => Some(Cmd::List(ListKind::Numbered)),
            '8' | '*' if m.shift => Some(Cmd::List(ListKind::Bullet)),
            '9' | '(' if m.shift => Some(Cmd::List(ListKind::Check)),
            '.' | '>' if m.shift => Some(Cmd::SizeUp),
            ',' | '<' if m.shift => Some(Cmd::SizeDown),
            '.' => Some(Cmd::Superscript),
            ',' => Some(Cmd::Subscript),
            ']' => Some(Cmd::Indent(true)),
            '[' => Some(Cmd::Indent(false)),
            '\\' => Some(Cmd::ClearFormatting),
            '0' if m.alt => Some(Cmd::Style("Normal")),
            d @ '1'..='6' if m.alt => Some(Cmd::Style(
                [
                    "Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "Heading6",
                ][d as usize - '1' as usize],
            )),
            '=' | '+' => Some(Cmd::ZoomIn),
            '-' => Some(Cmd::ZoomOut),
            '/' => Some(Cmd::Shortcuts),
            _ => None,
        };
        if let Some(c) = cmd {
            cmd::run(s, c, tx);
            return true;
        }
        return false;
    }
    // Docs' Alt+Shift chords (no Ctrl) arrive as typed text with Alt held.
    if m.alt && m.shift && !m.cmd && !m.ctrl
        && let Key::Text(t) = &ev.key
    {
        let cmd = match tx.key_base().or_else(|| t.chars().next()).map(|c| c.to_ascii_lowercase()) {
            Some('5' | '%') => Some(Cmd::Strike),
            Some('k') => Some(Cmd::SmallCaps),
            _ => None,
        };
        if let Some(c) = cmd {
            cmd::run(s, c, tx);
            return true;
        }
    }
    let word = m.cmd || m.ctrl;
    let before = s.ed.version;
    let mut moved = false;
    match &ev.key {
        Key::Text(t) if !m.cmd => {
            if t.chars().all(|c| !c.is_control()) {
                type_with_autoformat(s, t);
            }
        }
        Key::Enter if word && m.shift => cmd::run(s, Cmd::ColumnBreak, tx),
        Key::Enter if word => cmd::run(s, Cmd::PageBreak, tx),
        Key::Enter if m.shift => s.ed.line_break(),
        Key::Enter => s.ed.enter(),
        Key::Backspace => s.ed.backspace(word),
        Key::Delete => s.ed.delete_forward(word),
        Key::Tab => tab(s, m.shift),
        Key::Left | Key::Right => {
            s.ed.move_horizontal(ev.key == Key::Right, word, m.shift);
            s.goal_x = None;
            moved = true;
        }
        Key::Up | Key::Down => {
            let goal = s.goal_x;
            if let Some(p) = s.vertical_target(ev.key == Key::Down, false) {
                s.ed.move_to(p, m.shift);
            }
            if goal.is_some() {
                s.goal_x = goal;
            }
            moved = true;
        }
        Key::PageUp | Key::PageDown => {
            if let Some(p) = s.vertical_target(ev.key == Key::PageDown, true) {
                s.ed.move_to(p, m.shift);
            }
            moved = true;
        }
        Key::Home | Key::End => {
            let end = ev.key == Key::End;
            let p = if word {
                let story = s.ed.sel.focus.story;
                Some(if end {
                    s.ed.doc.story_end(story)
                } else {
                    s.ed.doc.story_start(story)
                })
            } else {
                s.line_edge(end)
            };
            if let Some(p) = p {
                s.ed.move_to(p, m.shift);
            }
            s.goal_x = None;
            moved = true;
        }
        Key::Escape => cmd::run(s, Cmd::Escape, tx),
        Key::Function(11) => cmd::run(s, Cmd::ToggleFullScreen, tx),
        _ => return false,
    }
    if s.ed.version != before {
        s.after_edit(tx);
    } else if moved {
        s.after_move(tx);
    }
    true
}

/// Tab: next cell in a table, indent a list item at its start, else a tab character.
fn tab(s: &mut App, back: bool) {
    let pos = s.ed.sel.focus.clone();
    if let Some((tpath, _, _)) = Document::enclosing_table(&pos.path) {
        let next = if back {
            s.ed.doc.prev_para(pos.story, &pos.path)
        } else {
            s.ed.doc.next_para(pos.story, &pos.path)
        };
        match next {
            Some(p) if p.starts_with(&tpath) && p.len() > tpath.len() => {
                let len = s.ed.doc.para(pos.story, &p).map_or(0, |q| q.len());
                s.ed.sel = Selection {
                    anchor: Pos {
                        story: pos.story,
                        path: p.clone(),
                        offset: 0,
                    },
                    focus: Pos {
                        story: pos.story,
                        path: p,
                        offset: len as u32,
                    },
                };
            }
            _ if !back => {
                // Tab in the last cell adds a row.
                if let Some(t) = s.ed.doc.table(pos.story, &tpath) {
                    let last = t.rows.len() - 1;
                    s.ed.checkpoint(EditKind::Other);
                    s.ed.doc.insert_row(pos.story, &tpath, last, true);
                    let mut p = tpath.clone();
                    p.extend([last as u32 + 1, 0, 0]);
                    s.ed.sel = Selection::caret(Pos {
                        story: pos.story,
                        path: p,
                        offset: 0,
                    });
                }
            }
            _ => {}
        }
        return;
    }
    let in_list = s.ed.doc.para_at(&pos).is_some_and(|p| {
        matches!(
            s.ed.doc
                .styles
                .resolve_para(&p.props, &s.ed.doc.numbering)
                .numbering,
            Some(Some(_))
        )
    });
    if in_list && (s.ed.sel.start().off() == 0 || !s.ed.sel.is_collapsed()) {
        s.ed.indent(!back);
    } else if !back {
        s.ed.type_text("\t");
    }
}

/// Typing with smart quotes, auto-capitalization, automatic substitutions, Google Docs' automatic
/// lists ("* ", "1. ") and Markdown headings ("# ").
pub fn type_with_autoformat(s: &mut App, t: &str) {
    let mut t = t.to_owned();
    if s.prefs.smart_quotes && (t == "\"" || t == "'") {
        // Opening after a space, an opening bracket or at the paragraph start; closing otherwise.
        let at = s.ed.sel.start().clone();
        let before = s.ed.doc.para_at(&at).and_then(|p| p.text[..at.off().min(p.len())].chars().last());
        let opening = before.is_none_or(|c| c.is_whitespace() || "([{<“‘—–-/".contains(c));
        t = match (t.as_str(), opening) {
            ("\"", true) => "“",
            ("\"", false) => "”",
            (_, true) => "‘",
            _ => "’",
        }
        .to_owned();
    } else if s.prefs.auto_capitalize && t.chars().count() == 1 {
        let ch = t.chars().next().unwrap();
        if ch.is_lowercase() {
            let at = s.ed.sel.start().clone();
            let sentence_start = s.ed.doc.para_at(&at).is_some_and(|p| {
                let before = &p.text[..at.off().min(p.len())];
                if before.is_empty() {
                    true
                } else if before.ends_with(' ') {
                    let trimmed = before.trim_end_matches(' ');
                    trimmed.is_empty() || trimmed.ends_with(['.', '!', '?'])
                } else {
                    false
                }
            });
            if sentence_start {
                t = ch.to_uppercase().collect();
            }
        }
    }
    s.ed.type_text(&t);
    if t != " " || !s.ed.sel.is_collapsed() {
        return;
    }
    // Automatic substitutions on space: replace the token immediately preceding the space.
    if s.prefs.auto_substitute && !s.prefs.substitutions.is_empty() {
        let pos = s.ed.sel.focus.clone();
        if let Some(p) = s.ed.doc.para_at(&pos)
            && pos.off() >= 2
            && p.text[..pos.off()].ends_with(' ')
        {
            let before_space = &p.text[..pos.off() - 1];
            let token_start = before_space.rfind(|c: char| c.is_whitespace()).map_or(0, |i| i + 1);
            let token = &before_space[token_start..];
            if let Some((_, rep)) = s.prefs.substitutions.iter().find(|(from, _)| from == token) {
                let rep = rep.clone();
                let props = p.props_at(token_start);
                s.ed.break_group();
                let start = pos.at(token_start);
                let end = pos.at(pos.off() - 1);
                s.ed.checkpoint(EditKind::Other);
                let p0 = s.ed.doc.delete_range(&start, &end);
                let p1 = s.ed.doc.insert_text(&p0, &rep, &props);
                // Keep the caret right after the space that triggered the substitution.
                s.ed.sel = Selection::caret(p1.at(p1.off() + 1));
                return;
            }
        }
    }
    if !s.prefs.auto_lists {
        return;
    }
    let pos = s.ed.sel.focus.clone();
    let Some(p) = s.ed.doc.para_at(&pos) else {
        return;
    };
    if pos.off() != p.len() && !p.text[pos.off()..].is_empty() && pos.off() > 4 {
        return;
    }
    let prefix = p.text[..pos.off()].to_owned();
    let already_list = matches!(p.props.numbering, Some(Some(_)));
    let action: Option<(usize, Box<dyn Fn(&mut App)>)> = match prefix.as_str() {
        "* " | "- " if !already_list => Some((
            2,
            Box::new(|s: &mut App| s.ed.toggle_list(ListKind::Bullet)),
        )),
        "1. " | "1) " if !already_list => Some((
            3,
            Box::new(|s: &mut App| s.ed.toggle_list(ListKind::Numbered)),
        )),
        "[] " if !already_list => {
            Some((3, Box::new(|s: &mut App| s.ed.toggle_list(ListKind::Check))))
        }
        "# " | "## " | "### " | "#### " => {
            let n = prefix.len() - 1;
            let id: &'static str = ["Heading1", "Heading2", "Heading3", "Heading4"][n - 1];
            Some((
                prefix.len(),
                Box::new(move |s: &mut App| s.ed.set_style(id)),
            ))
        }
        _ => None,
    };
    if let Some((n, f)) = action {
        s.ed.break_group();
        let start = pos.at(0);
        let end = pos.at(n);
        s.ed.checkpoint(EditKind::Other);
        let p = s.ed.doc.delete_range(&start, &end);
        s.ed.sel = Selection::caret(p);
        f(s);
    }
}

/// Input method events for the drawn caret.
pub fn on_ime(s: &mut App, ime: &Ime, tx: &mut Tx) -> bool {
    if s.dialog == Some(crate::state::Dialog::VersionHistory) { return true; }
    match ime {
        Ime::Preedit(text, cursor, _) => {
            s.preedit = text.clone();
            s.preedit_cursor = *cursor;
            true
        }
        Ime::Commit(text) => {
            s.preedit.clear();
            s.preedit_cursor = None;
            s.ed.now = s.now;
            s.ed.type_text(text);
            s.after_edit(tx);
            true
        }
        _ => false,
    }
}

