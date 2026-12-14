//! Comments: highlighted ranges in the text and a rail of cards beside each page, Google Docs
//! style — add, reply, edit, resolve and delete.

use quire_model::*;
use rune::tok::TextStyle;
use rune::{Color, El, TextEdit, Tx, col, el, icon, row, spacer, text, text_input};

use crate::icons as ic;
use crate::state::App;
use crate::theme;

/// Width of a comment card, and the gap between page and rail.
pub const CARD_W: f32 = 264.0;
pub const RAIL_GAP: f32 = 20.0;

/// What the comment box being typed in will do.
#[derive(Clone, Debug, PartialEq)]
pub enum DraftKind {
    /// A new comment on this range.
    New(Pos, Pos),
    Reply(u32),
    Edit(u32),
}

#[derive(Clone, Debug)]
pub struct Draft {
    pub kind: DraftKind,
    pub edit: TextEdit,
}

/// The ranges comments mark, as (comment id, start, end) for open (unresolved) threads.
pub fn ranges(doc: &Document) -> Vec<(u32, Pos, Pos)> {
    let open: Vec<u32> = doc.comments.iter().filter(|c| !c.done && c.parent.is_none()).map(|c| c.id).collect();
    if open.is_empty() {
        return Vec::new();
    }
    let mut starts: Vec<(u32, Pos)> = Vec::new();
    let mut out = Vec::new();
    for story in doc.stories() {
        for path in doc.para_paths(story) {
            let Some(p) = doc.para(story, &path) else { continue };
            for m in &p.markers {
                match m.kind {
                    MarkerKind::CommentStart(id) if open.contains(&id) => starts.push((id, Pos { story, path: path.clone(), offset: m.at })),
                    MarkerKind::CommentEnd(id) if open.contains(&id) => {
                        if let Some(i) = starts.iter().position(|(s, _)| *s == id) {
                            let (_, a) = starts.remove(i);
                            out.push((id, a, Pos { story, path: path.clone(), offset: m.at }));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// The comment thread whose range holds the caret (the innermost).
pub fn at_caret(s: &App) -> Option<u32> {
    let c = &s.ed.sel.focus;
    s.comment_ranges.iter().filter(|(_, a, b)| a <= c && c <= b && a.story == c.story).min_by_key(|(_, a, b)| (b.path.len(), b.offset as i64 - a.offset as i64)).map(|(id, _, _)| *id)
}

/// The suggestion at the caret.
pub fn change_at_caret(s: &App) -> Option<u32> {
    let c = &s.ed.sel.focus;
    s.changes.iter().find(|ch| ch.start.story == c.story && ch.start <= *c && *c <= ch.end).map(|ch| ch.id)
}

/// Whether the rail shows: comments are on and there's an open thread or a draft.
pub fn rail_visible(s: &App) -> bool {
    s.prefs.show_comments && (s.comment_draft.is_some() || !s.comment_ranges.is_empty() || !s.changes.is_empty())
}

/// A suggestion's card: who, when, what, and accept / reject.
fn change_card(_s: &App, c: &Change, active: bool, today: &str) -> El {
    let id = c.id;
    let verb = match c.kind {
        RevKind::Insert => "Add",
        RevKind::Delete => "Delete",
        RevKind::Format => "Format",
    };
    let mut snippet: String = c.text.chars().take(140).collect();
    if c.text.chars().count() > 140 {
        snippet.push('…');
    }
    let color = {
        let rgb = quire_layout::author_color(&c.author).0;
        Color::srgb(rgb)
    };
    let mut card = col().w(CARD_W).padding(12.0).gap(8.0).radius(10.0).fill(if active { Color::WHITE } else { Color::srgb(0xF8FAFD) }).outline(if active { 0.0 } else { 1.0 }, 0.0, theme::border());
    if active {
        card = card.shadow(2.0, 10.0, Color::srgba_u8(60, 64, 67, 70));
    }
    card.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(avatar(&c.author))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(text(if c.author.is_empty() { "Unknown".to_owned() } else { c.author.to_string() }).font(theme::UI_MEDIUM).color(theme::text()).truncate())
                    .child(text(c.date.as_deref().map(|d| short_date(d, today)).unwrap_or_default()).font(TextStyle::new(12.0, 400.0)).color(theme::text_dim())),
            )
            .child(small_btn(&ic::CHECK, "Accept suggestion", move |s, tx| {
                s.ed.now = s.now;
                s.ed.resolve_changes(Some(id), true);
                s.after_edit(tx);
            }))
            .child(small_btn(&ic::CLOSE, "Reject suggestion", move |s, tx| {
                s.ed.now = s.now;
                s.ed.resolve_changes(Some(id), false);
                s.after_edit(tx);
            })),
    )
    .child(
        row()
            .w_full()
            .gap(6.0)
            .child(text(format!("{verb}:")).font(theme::UI_MEDIUM).color(theme::text()))
            .child(text(format!("“{snippet}”")).font(theme::UI).color(color).wrap().grow(1.0).min_w(0.0)),
    )
    .on_press(move |s: &mut App| s.active_change = Some(id))
}

fn initials_color(name: &str) -> Color {
    const C: [u32; 8] = [0x1A73E8, 0xD93025, 0x188038, 0xE37400, 0x9334E6, 0x007B83, 0xC5221F, 0x3367D6];
    let h = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    Color::srgb(C[h as usize % C.len()])
}

fn avatar(name: &str) -> El {
    let ch = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into());
    row().size(32.0, 32.0).center().radius(16.0).fill(initials_color(name)).child(text(ch).font(TextStyle::new(14.0, 500.0)).color(Color::WHITE))
}

/// The local time zone's offset from UTC in seconds (asked of `date` once).
fn utc_offset() -> i64 {
    static OFF: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| {
        let out = std::process::Command::new("date").arg("+%z").output().ok();
        let z = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
        let sign = if z.starts_with('-') { -1 } else { 1 };
        let digits: String = z.chars().filter(|c| c.is_ascii_digit()).collect();
        let v: i64 = digits.parse().unwrap_or(0);
        sign * ((v / 100) * 3600 + (v % 100) * 60)
    })
}

/// Seconds since the epoch of an ISO 8601 date (UTC when it ends in `Z` or has no zone).
fn parse_iso(iso: &str) -> Option<i64> {
    let (day, time) = iso.split_once('T').unwrap_or((iso, "00:00:00"));
    let d: Vec<i64> = day.split('-').filter_map(|v| v.parse().ok()).collect();
    let [y, m, dd] = d[..] else { return None };
    let t: Vec<i64> = time.trim_end_matches('Z').split([':', '.']).take(3).filter_map(|v| v.parse().ok()).collect();
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + t.first().unwrap_or(&0) * 3600 + t.get(1).unwrap_or(&0) * 60 + t.get(2).unwrap_or(&0))
}

fn iso_of(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y}-{m:02}-{d:02}T{:02}:{:02}:{:02}", tod / 3600, tod / 60 % 60, tod % 60)
}

/// "Dec 13" or "9:41 PM Today" in local time, from an ISO 8601 date.
fn short_date(iso: &str, now_day: &str) -> String {
    let local = parse_iso(iso).map(|t| iso_of(t + utc_offset())).unwrap_or_else(|| iso.to_owned());
    let iso = local.as_str();
    let (day, time) = iso.split_once('T').unwrap_or((iso, ""));
    if day == now_day {
        let hm: Vec<u32> = time.split(':').take(2).filter_map(|v| v.parse().ok()).collect();
        if let [h, m] = hm[..] {
            let (h12, ap) = (if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" });
            return format!("{h12}:{m:02} {ap} Today");
        }
    }
    let parts: Vec<u32> = day.split('-').filter_map(|v| v.parse().ok()).collect();
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    match parts[..] {
        [y, m, d] if (1..=12).contains(&m) => {
            if now_day.starts_with(&y.to_string()) { format!("{} {d}", M[m as usize - 1]) } else { format!("{} {d}, {y}", M[m as usize - 1]) }
        }
        _ => iso.to_owned(),
    }
}

/// Now as ISO 8601 UTC, and today's date part.
pub fn now_iso() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", tod / 3600, tod / 60 % 60, tod % 60)
}

fn body_text(c: &Comment) -> String {
    c.blocks.iter().filter_map(|b| b.as_para()).map(|p| p.plain_text()).collect::<Vec<_>>().join("\n")
}

fn small_btn(i: &'static rune::text::Icon, label: &'static str, f: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    row().size(30.0, 30.0).center().radius(15.0).hover(theme::hover()).child(icon(i, 18.0).color(theme::icon())).help(label).label(label).role("button").on_press(f)
}

fn pill(label: &'static str, primary: bool, enabled: bool, f: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    let b = row()
        .h(32.0)
        .px(14.0)
        .center()
        .radius(16.0)
        .fill(if primary && enabled { theme::accent() } else if primary { Color::srgb(0xE3E3E3) } else { Color::TRANSPARENT })
        .child(text(label).font(theme::UI_MEDIUM).color(if primary && enabled { Color::WHITE } else if primary { Color::srgb(0x9AA0A6) } else { theme::accent() }))
        .role("button")
        .label(label);
    if enabled { b.hover(if primary { Color::srgb(0x0842A0) } else { theme::hover() }).on_press(f) } else { b }
}

/// The text box for a new comment, reply or edit.
fn draft_box(s: &App, d: &Draft) -> El {
    let placeholder = match d.kind {
        DraftKind::New(..) => "Add a comment",
        DraftKind::Reply(_) => "Reply",
        DraftKind::Edit(_) => "Edit comment",
    };
    let action = match d.kind {
        DraftKind::Reply(_) => "Reply",
        DraftKind::Edit(_) => "Save",
        DraftKind::New(..) => "Comment",
    };
    let has_text = !d.edit.text.trim().is_empty();
    let _ = s;
    col()
        .gap(8.0)
        .w_full()
        .child(
            text_input(&d.edit, theme::UI)
                .key("comment-draft")
                .w_full()
                .min_h(36.0)
                .px(10.0)
                .py(8.0)
                .radius(18.0)
                .outline(1.0, 0.0, Color::srgb(0x747775))
                .fill(Color::WHITE)
                .placeholder(placeholder, theme::text_dim())
                .color(theme::text())
                .on_edit(|s: &mut App| &mut s.comment_draft.as_mut().expect("draft").edit),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(spacer())
                .child(pill("Cancel", false, true, |s, tx| {
                    s.comment_draft = None;
                    tx.blur();
                }))
                .child(pill(action, true, has_text, submit).key("comment-submit")),
        )
}

/// Saves the draft.
pub fn submit(s: &mut App, tx: &mut Tx) {
    let Some(d) = s.comment_draft.take() else { return };
    let txt = d.edit.text.trim().to_owned();
    if txt.is_empty() {
        return;
    }
    s.ed.now = s.now;
    let (author, initials) = (s.prefs.author.clone(), initials_of(&s.prefs.author));
    let date = now_iso();
    match d.kind {
        DraftKind::New(a, b) => {
            s.ed.sel = Selection { anchor: a, focus: b };
            if let Some(id) = s.ed.add_comment(&author, &initials, &date, &txt) {
                s.active_comment = Some(id);
            }
        }
        DraftKind::Reply(id) => {
            s.ed.reply_comment(id, &author, &initials, &date, &txt);
            s.active_comment = Some(id);
        }
        DraftKind::Edit(id) => s.ed.edit_comment(id, &txt),
    }
    tx.blur();
    s.after_edit(tx);
}

pub fn initials_of(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase()
}

/// One thread's card.
fn card(s: &App, root: &Comment, active: bool, today: &str) -> El {
    let id = root.id;
    let mut c = col().w(CARD_W).padding(12.0).gap(10.0).radius(10.0).fill(if active { Color::WHITE } else { Color::srgb(0xF8FAFD) }).outline(if active { 0.0 } else { 1.0 }, 0.0, theme::border());
    if active {
        c = c.shadow(2.0, 10.0, Color::srgba_u8(60, 64, 67, 70));
    }
    let thread: Vec<&Comment> = std::iter::once(root).chain(s.ed.doc.comments.iter().filter(|x| x.parent == Some(id))).collect();
    for (n, cm) in thread.iter().enumerate() {
        let cid = cm.id;
        let editing = s.comment_draft.as_ref().is_some_and(|d| d.kind == DraftKind::Edit(cid));
        let mut head = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(avatar(&cm.author))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(text(if cm.author.is_empty() { "Unknown".to_owned() } else { cm.author.to_string() }).font(theme::UI_MEDIUM).color(theme::text()).truncate())
                    .child(text(cm.date.as_deref().map(|d| short_date(d, today)).unwrap_or_default()).font(TextStyle::new(12.0, 400.0)).color(theme::text_dim())),
            );
        if active {
            if n == 0 {
                head = head.child(small_btn(&ic::CHECK_CIRCLE, "Resolve", move |s, tx| {
                    s.ed.now = s.now;
                    s.ed.resolve_comment(id, true);
                    s.active_comment = None;
                    s.toast("Comment resolved");
                    s.after_edit(tx);
                }));
            }
            head = head
                .child(small_btn(&ic::EDIT, "Edit", move |s, tx| {
                    let t = s.ed.doc.comments.iter().find(|c| c.id == cid).map(body_text).unwrap_or_default();
                    s.comment_draft = Some(Draft { kind: DraftKind::Edit(cid), edit: TextEdit::new(t) });
                    tx.focus("comment-draft", true);
                }))
                .child(small_btn(&ic::DELETE, if n == 0 { "Delete thread" } else { "Delete" }, move |s, tx| {
                    s.ed.now = s.now;
                    s.ed.delete_comment(cid);
                    if n == 0 {
                        s.active_comment = None;
                    }
                    s.after_edit(tx);
                }));
        }
        c = c.child(head);
        if editing {
            if let Some(d) = &s.comment_draft {
                c = c.child(draft_box(s, d));
            }
        } else {
            c = c.child(text(body_text(cm)).font(theme::UI).color(theme::text()).wrap().w_full());
        }
    }
    if active {
        match &s.comment_draft {
            Some(d) if d.kind == DraftKind::Reply(id) => c = c.child(draft_box(s, d)),
            Some(d) if matches!(d.kind, DraftKind::Edit(_)) => {}
            _ => {
                c = c.child(
                    row()
                        .w_full()
                        .h(36.0)
                        .px(12.0)
                        .center_y()
                        .radius(18.0)
                        .outline(1.0, 0.0, Color::srgb(0xC4C7C5))
                        .child(text("Reply").font(theme::UI).color(theme::text_dim()))
                        .on_press(move |s: &mut App, tx: &mut Tx| {
                            s.comment_draft = Some(Draft { kind: DraftKind::Reply(id), edit: TextEdit::new("") });
                            tx.focus("comment-draft", true);
                        }),
                );
            }
        }
    }
    c.on_press(move |s: &mut App| {
        if s.active_comment != Some(id) {
            s.active_comment = Some(id);
            if s.comment_draft.as_ref().is_some_and(|d| !matches!(d.kind, DraftKind::New(..))) {
                s.comment_draft = None;
            }
        }
    })
}

/// A rough height for a card, to stack cards without overlap before they're laid out.
fn card_h(s: &App, root: &Comment, active: bool) -> f32 {
    let per_line = ((CARD_W - 24.0) / 7.4).max(10.0) as usize;
    let lines = |c: &Comment| body_text(c).split('\n').map(|l| l.chars().count() / per_line + 1).sum::<usize>() as f32;
    let mut h = 24.0 + 42.0 + lines(root) * 20.0;
    for r in s.ed.doc.comments.iter().filter(|x| x.parent == Some(root.id)) {
        h += 10.0 + 42.0 + lines(r) * 20.0;
    }
    if active {
        h += 46.0 + if s.comment_draft.is_some() { 50.0 } else { 0.0 };
    }
    h
}

/// The cards for threads anchored on page `i`, positioned (in pixels) beside it.
pub fn rail(s: &App, i: usize, page_h: f32) -> Vec<El> {
    let k = s.k();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let today = iso_of(now + utc_offset())[..10].to_owned();
    let active = s.active_comment.or_else(|| at_caret(s));
    // (y, element) for each card on this page, in order.
    let mut items: Vec<(f32, f32, bool, El)> = Vec::new();
    for (id, a, _) in &s.comment_ranges {
        let id = *id;
        let Some((pg, _, y, _)) = s.layout.caret(a, None) else { continue };
        if pg as usize != i {
            continue;
        }
        let Some(root) = s.ed.doc.comments.iter().find(|c| c.id == id) else { continue };
        let on = active == Some(id);
        items.push((y * k, card_h(s, root, on), on, card(s, root, on, &today)));
    }
    if let Some(d) = &s.comment_draft
        && let DraftKind::New(a, _) = &d.kind
        && let Some((pg, _, y, _)) = s.layout.caret(a, None)
        && pg as usize == i
    {
        let mut c = col().w(CARD_W).padding(12.0).gap(10.0).radius(10.0).fill(Color::WHITE).shadow(2.0, 10.0, Color::srgba_u8(60, 64, 67, 70));
        c = c.child(row().gap(8.0).center_y().child(avatar(&s.prefs.author)).child(text(s.prefs.author.clone()).font(theme::UI_MEDIUM).color(theme::text())));
        c = c.child(draft_box(s, d));
        items.push((y * k, 150.0, true, c.on_press(|_: &mut App| {})));
    }
    // Suggestions.
    let active_change = s.active_change.or_else(|| change_at_caret(s));
    for c in &s.changes {
        let Some((pg, _, y, _)) = s.layout.caret(&c.start, None) else { continue };
        if pg as usize != i {
            continue;
        }
        let on = active_change == Some(c.id);
        let lines = (c.text.chars().count().min(141) / 30 + 1) as f32;
        items.push((y * k, 72.0 + lines * 20.0, on, change_card(s, c, on, &today)));
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Stack downwards from each anchor, then pull up from the page bottom if they run off it.
    let mut ys: Vec<f32> = Vec::with_capacity(items.len());
    let mut bottom = 0.0f32;
    for (y, h, _, _) in &items {
        let top = y.max(bottom);
        ys.push(top);
        bottom = top + h + 10.0;
    }
    let mut limit = page_h;
    for (n, (_, h, _, _)) in items.iter().enumerate().rev() {
        if ys[n] + h > limit {
            ys[n] = (limit - h).max(0.0);
        }
        limit = ys[n] - 10.0;
    }
    items.into_iter().zip(ys).map(|((_, _, on, e), y)| e.absolute(if on { 0.0 } else { 12.0 }, y)).collect()
}

/// Comment highlights on page `i`: open threads pale yellow, the active one stronger.
pub fn highlights(s: &App, i: usize, k: f32, out: &mut Vec<El>) {
    let active = s.active_comment.or_else(|| at_caret(s));
    let mut push = |a: &Pos, b: &Pos, c: Color| {
        for (p, x, y, w, h) in s.layout.selection_rects(&s.ed.doc, a, b) {
            if p as usize == i {
                out.push(el().absolute(x * k, y * k).size((w * k).max(0.5), (h * k).max(0.5)).fill(c).inert());
            }
        }
    };
    for (id, a, b) in &s.comment_ranges {
        let c = if active == Some(*id) { Color::srgba_u8(251, 188, 4, 110) } else { Color::srgba_u8(253, 226, 147, 120) };
        push(a, b, c);
    }
    if let Some(d) = &s.comment_draft
        && let DraftKind::New(a, b) = &d.kind
    {
        push(a, b, Color::srgba_u8(251, 188, 4, 110));
    }
}
