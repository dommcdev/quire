//! Agent control: every Quire window serves newline-delimited JSON requests
//! (`{"id":…,"method":…,"params":{…}}` → `{"id":…,"result":…}` or `{"id":…,"error":…}`) on an
//! owner-only Unix socket, `<runtime dir>/quire/<pid>.ctl`. Requests are handled on the UI thread
//! (a worker queues them and wakes the window), so they act exactly as the menus and keys do.
//! `quire mcp` (see `mcp.rs`) speaks MCP to agents and forwards here; Rune's inspector socket
//! (`<pid>.ui`) adds the element tree, synthetic pointer/keyboard input and screenshots.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use quire_model::numbering::ListKind;
use quire_model::*;
use rune::Tx;
use serde_json::{Map, Value, json};

use crate::cmd::{self, Cmd};
use crate::state::{App, Dialog};

pub struct Req {
    pub method: String,
    pub params: Value,
    pub reply: mpsc::Sender<Result<Value, String>>,
}

pub type Queue = Arc<Mutex<Vec<Req>>>;

/// Wakes the UI thread so `poll` drains the queue.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

static QUEUE: std::sync::OnceLock<Queue> = std::sync::OnceLock::new();

/// Where instances put their sockets.
pub fn socket_dir() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_dir());
    match base {
        Some(b) => b.join("quire"),
        None => {
            #[cfg(unix)]
            let uid = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata("/proc/self").or_else(|_| std::fs::metadata(".")).expect("metadata"));
            #[cfg(not(unix))]
            let uid = 0;
            std::env::temp_dir().join(format!("quire-{uid}"))
        }
    }
}

pub fn ctl_path(pid: u32) -> PathBuf {
    socket_dir().join(format!("{pid}.ctl"))
}

pub fn ui_path(pid: u32) -> PathBuf {
    socket_dir().join(format!("{pid}.ui"))
}

fn make_dir() -> std::io::Result<PathBuf> {
    let dir = socket_dir();
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(dir)
}

/// Before Rune starts: in a window `quire mcp` launched, ask Rune to serve its inspector at
/// `<pid>.ui` too (tooling builds; not when the command line already picked a socket or runs a
/// headless capture). Only there: while the inspector is on, Rune keeps file dialogs virtual
/// (answered by `ui_input`), which would leave a person's Open and Save as doing nothing.
pub fn prepare_ui_socket() {
    if !cfg!(feature = "tooling")
        || std::env::var_os("QUIRE_AGENT_LAUNCHED").is_none()
        || std::env::var_os("QUIRE_NO_AGENT").is_some()
        || std::env::var_os("RUNE_INSPECT_SOCKET").is_some()
    {
        return;
    }
    let headless = ["--snap", "--script", "--tree", "--html", "--plan", "--video", "--out", "--strip", "--trace", "--list-scenes", "--help", "--inspect-socket"];
    if std::env::args().any(|a| headless.iter().any(|h| a == *h || a.starts_with(&format!("{h}=")))) {
        return;
    }
    if make_dir().is_ok() {
        // SAFETY: called first thing in `main`, before any other thread exists.
        unsafe { std::env::set_var("RUNE_INSPECT_SOCKET", ui_path(std::process::id())) };
    }
}

/// Starts serving `<pid>.ctl` (or `QUIRE_CONTROL_SOCKET`) on a worker thread.
pub fn start(waker: Wake) {
    if std::env::var_os("QUIRE_NO_AGENT").is_some() {
        return;
    }
    let queue: Queue = Arc::default();
    if QUEUE.set(queue.clone()).is_err() {
        return;
    }
    #[cfg(unix)]
    {
        let q = queue.clone();
        std::thread::Builder::new()
            .name("quire-agent".into())
            .spawn(move || {
                use std::os::unix::net::UnixListener;
                let path = std::env::var_os("QUIRE_CONTROL_SOCKET").map(PathBuf::from).unwrap_or_else(|| ctl_path(std::process::id()));
                if make_dir().is_err() {
                    return;
                }
                let _ = std::fs::remove_file(&path);
                let Ok(listener) = UnixListener::bind(&path) else { return };
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
                }
                clean_stale();
                for conn in listener.incoming().flatten() {
                    let (q, w) = (q.clone(), waker.clone());
                    std::thread::spawn(move || serve(conn, q, w));
                }
            })
            .ok();
    }
    #[cfg(not(unix))]
    let _ = (waker, queue);
}

/// Removes sockets of instances that are gone.
#[cfg(unix)]
fn clean_stale() {
    let Ok(rd) = std::fs::read_dir(socket_dir()) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let pid = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u32>().ok());
        if let Some(pid) = pid
            && !std::path::Path::new(&format!("/proc/{pid}")).exists()
        {
            let _ = std::fs::remove_file(&p);
        }
    }
}

#[cfg(unix)]
fn serve(conn: std::os::unix::net::UnixStream, q: Queue, waker: Wake) {
    let Ok(mut out) = conn.try_clone() else { return };
    for line in BufReader::new(conn).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(v) => {
                let id = v.get("id").cloned().unwrap_or(Value::Null);
                let method = v.get("method").and_then(Value::as_str).unwrap_or_default().to_owned();
                let params = v.get("params").cloned().unwrap_or_else(|| json!({}));
                let (tx, rx) = mpsc::channel();
                q.lock().unwrap().push(Req { method, params, reply: tx });
                waker();
                match rx.recv_timeout(Duration::from_secs(120)) {
                    Ok(Ok(r)) => json!({ "id": id, "result": r }),
                    Ok(Err(e)) => json!({ "id": id, "error": e }),
                    Err(_) => json!({ "id": id, "error": "Quire didn't answer (is a modal native dialog open?)" }),
                }
            }
            Err(e) => json!({ "id": null, "error": format!("bad JSON: {e}") }),
        };
        if writeln!(out, "{resp}").and_then(|_| out.flush()).is_err() {
            break;
        }
    }
}

/// Handles queued requests (from `poll`); returns whether anything changed.
pub fn drain(s: &mut App, tx: &mut Tx) -> bool {
    let Some(q) = QUEUE.get() else { return false };
    let reqs = std::mem::take(&mut *q.lock().unwrap());
    if reqs.is_empty() {
        return false;
    }
    for r in reqs {
        // A screenshot answers once the next frame is drawn.
        if r.method == "screenshot" {
            let reply = r.reply;
            tx.capture_frame(move |_: &mut App, px: Result<rune::FramePixels, rune::CaptureError>, _: &mut Tx| {
                let res = px.map_err(|e| format!("{e:?}")).and_then(|px| {
                    let png = px.to_png().ok_or("empty frame")?;
                    Ok(json!({ "png_base64": crate::mcp::base64(&png), "width": px.width, "height": px.height }))
                });
                let _ = reply.send(res);
            });
            continue;
        }
        let before = s.ed.version;
        s.ed.now = s.now;
        let res = handle(s, &r.method, &r.params, tx);
        if s.ed.version != before {
            s.after_edit(tx);
        }
        let _ = r.reply.send(res);
    }
    true
}

// ---- positions ------------------------------------------------------------------------------

fn story_name(st: Story) -> String {
    match st {
        Story::Body => "body".into(),
        Story::HeaderFooter(i) => format!("header_footer:{i}"),
        Story::Footnote(i) => format!("footnote:{i}"),
        Story::Endnote(i) => format!("endnote:{i}"),
        Story::Comment(i) => format!("comment:{i}"),
    }
}

fn parse_story(v: Option<&Value>) -> Result<Story, String> {
    let Some(s) = v.and_then(Value::as_str) else { return Ok(Story::Body) };
    let (kind, n) = s.split_once(':').unwrap_or((s, "0"));
    let n: u32 = n.parse().map_err(|_| format!("bad story {s:?}"))?;
    Ok(match kind {
        "body" => Story::Body,
        "header_footer" | "header" | "footer" => Story::HeaderFooter(n),
        "footnote" => Story::Footnote(n),
        "endnote" => Story::Endnote(n),
        "comment" => Story::Comment(n),
        _ => return Err(format!("bad story {s:?} (body, header_footer:N, footnote:ID, endnote:ID)")),
    })
}

fn char_off(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].chars().count()
}

fn byte_off(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(b, _)| b)
}

fn pos_json(doc: &Document, p: &Pos) -> Value {
    let off = doc.para_at(p).map_or(p.off(), |para| char_off(&para.text, p.off()));
    json!({ "story": story_name(p.story), "path": p.path.to_vec(), "offset": off })
}

fn parse_pos(doc: &Document, v: &Value) -> Result<Pos, String> {
    let story = parse_story(v.get("story"))?;
    let path: Path = v
        .get("path")
        .and_then(Value::as_array)
        .ok_or("a position needs \"path\" (block indices, e.g. [3] or [2, row, cell, 0])")?
        .iter()
        .map(|x| x.as_u64().map(|n| n as u32).ok_or("path entries are integers"))
        .collect::<Result<_, _>>()?;
    let para = doc.para(story, &path).ok_or_else(|| format!("no paragraph at {:?} in {}", path.to_vec(), story_name(story)))?;
    let off = match v.get("offset") {
        Some(Value::String(s)) if s == "end" => para.len(),
        Some(o) => byte_off(&para.text, o.as_u64().ok_or("\"offset\" is a character count or \"end\"")? as usize),
        None => 0,
    };
    Ok(Pos::new(story, path, off))
}

// ---- reading ---------------------------------------------------------------------------------

fn rgb_hex(c: Rgb) -> String {
    format!("#{:06X}", c.0)
}

fn char_json(doc: &Document, para_style: Option<&str>, c: &CharProps) -> Map<String, Value> {
    let r = doc.styles.resolve_char(para_style, c);
    let mut m = Map::new();
    let font = match r.fonts.ascii.as_ref() {
        Some(FontRef::Name(n)) => Some(n.to_string()),
        Some(FontRef::Theme(t)) => Some(doc.theme.font(*t).to_owned()),
        None => None,
    };
    if let Some(f) = font {
        m.insert("font".into(), json!(f));
    }
    if let Some(sz) = r.size {
        m.insert("size".into(), json!(units::half_pt_to_pt(sz)));
    }
    for (k, v) in [("bold", r.bold), ("italic", r.italic), ("strike", r.strike), ("small_caps", r.small_caps), ("caps", r.caps)] {
        if v == Some(true) {
            m.insert(k.into(), json!(true));
        }
    }
    if r.underline.is_some_and(|u| u != Underline::None) {
        m.insert("underline".into(), json!(true));
    }
    match r.vert_align {
        Some(VertAlign::Super) => {
            m.insert("superscript".into(), json!(true));
        }
        Some(VertAlign::Sub) => {
            m.insert("subscript".into(), json!(true));
        }
        _ => {}
    }
    if let Some(c) = r.color.and_then(Color::rgb) {
        m.insert("color".into(), json!(rgb_hex(c)));
    }
    if let Some(Highlight::Rgb(c)) = r.highlight {
        m.insert("highlight".into(), json!(rgb_hex(c)));
    }
    if let Some(l) = &c.link {
        m.insert("link".into(), json!(l.as_ref()));
    }
    if let Some(rev) = &c.rev {
        m.insert("suggestion".into(), json!({ "id": rev.id, "kind": format!("{:?}", rev.kind).to_lowercase(), "author": rev.author.as_ref() }));
    }
    m
}

fn para_json(doc: &Document, story: Story, path: &[u32], p: &Paragraph, formatting: bool) -> Value {
    let style = doc.styles.para_style_id(&p.props).map(str::to_owned);
    let resolved = doc.styles.resolve_para(&p.props, &doc.numbering);
    let mut m = Map::new();
    m.insert("path".into(), json!(path));
    m.insert("type".into(), json!("paragraph"));
    m.insert("style".into(), json!(style.clone().unwrap_or_else(|| "Normal".into())));
    m.insert("text".into(), json!(p.text));
    if let Some(nr) = resolved.numbering.flatten() {
        let kind = match doc.numbering.kind_of(nr.num_id) {
            Some(ListKind::Bullet) => "bullet",
            Some(ListKind::Numbered) => "numbered",
            Some(ListKind::Check) => "check",
            None => "list",
        };
        m.insert("list".into(), json!({ "kind": kind, "level": nr.level }));
    }
    if formatting {
        let a = resolved.align.unwrap_or_default();
        m.insert("align".into(), json!(format!("{a:?}").to_lowercase()));
        if let Some(LineSpacing::Multiple(x)) = resolved.line {
            m.insert("line_spacing".into(), json!(x));
        }
        let pt = |t: Option<i32>| t.map(|t| t as f32 / 20.0);
        m.insert("space_before_pt".into(), json!(pt(resolved.space_before)));
        m.insert("space_after_pt".into(), json!(pt(resolved.space_after)));
        m.insert("indent_left_pt".into(), json!(pt(resolved.indent_left)));
        m.insert("indent_first_pt".into(), json!(pt(resolved.indent_first)));
        for (k, v) in [("keep_with_next", resolved.keep_next), ("keep_lines_together", resolved.keep_lines), ("page_break_before", resolved.page_break_before)] {
            if v == Some(true) {
                m.insert(k.into(), json!(true));
            }
        }
        let mut start = 0usize;
        let runs: Vec<Value> = p
            .looks()
            .iter()
            .map(|r| {
                let end = r.end as usize;
                let mut o = char_json(doc, style.as_deref(), &r.props);
                o.insert("text".into(), json!(p.text.get(start..end).unwrap_or_default()));
                start = end;
                Value::Object(o)
            })
            .collect();
        m.insert("runs".into(), Value::Array(runs));
        if !p.objects.is_empty() {
            let objs: Vec<Value> = p
                .text
                .match_indices(OBJ)
                .zip(&p.objects)
                .map(|((b, _), o)| {
                    let (kind, extra) = match o {
                        Inline::Image(i) => ("image", json!({ "alt": i.alt.as_deref(), "width_pt": i.cx as f32 / 12700.0, "height_pt": i.cy as f32 / 12700.0 })),
                        Inline::FootnoteRef(id) => ("footnote", json!({ "id": id })),
                        Inline::EndnoteRef(id) => ("endnote", json!({ "id": id })),
                        Inline::Shape(_) => ("drawing", json!({})),
                        Inline::Field(_) => ("field", json!({})),
                        Inline::CommentRef(id) => ("comment", json!({ "id": id })),
                        Inline::Eq(eq) => ("equation", json!({ "code": eq.code.text })),
                        Inline::Ruby(r) => ("ruby", json!({ "text": r.base.plain_text(), "reading": r.text.plain_text() })),
                        Inline::Opaque(x) if x.contains("m:oMath") => ("equation", json!({})),
                        Inline::Opaque(_) => ("object", json!({})),
                    };
                    json!({ "offset": char_off(&p.text, b), "kind": kind, "info": extra })
                })
                .collect();
            m.insert("objects".into(), Value::Array(objs));
        }
    }
    let _ = story;
    Value::Object(m)
}

fn blocks_json(doc: &Document, story: Story, blocks: &[Block], prefix: &mut Vec<u32>, formatting: bool, range: Option<(usize, usize)>) -> Vec<Value> {
    let mut out = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        if let Some((from, to)) = range
            && (i < from || i >= to)
        {
            continue;
        }
        prefix.push(i as u32);
        match b {
            Block::Para(p) => out.push(para_json(doc, story, prefix, p, formatting)),
            Block::Table(t) => {
                let rows: Vec<Value> = t
                    .rows
                    .iter()
                    .enumerate()
                    .map(|(ri, r)| {
                        Value::Array(
                            r.cells
                                .iter()
                                .enumerate()
                                .map(|(ci, c)| {
                                    prefix.extend([ri as u32, ci as u32]);
                                    let v = json!({ "span": c.props.grid_span.max(1), "blocks": blocks_json(doc, story, &c.blocks, prefix, formatting, None) });
                                    prefix.truncate(prefix.len() - 2);
                                    v
                                })
                                .collect(),
                        )
                    })
                    .collect();
                out.push(json!({ "path": prefix.clone(), "type": "table", "rows": rows }));
            }
        }
        prefix.pop();
    }
    out
}

fn plain(blocks: &[Block]) -> String {
    let mut t = String::new();
    story_text(blocks, &mut t);
    t
}

fn story_text(blocks: &[Block], out: &mut String) {
    for b in blocks {
        match b {
            Block::Para(p) => {
                out.push_str(&p.text.replace(OBJ, ""));
                out.push('\n');
            }
            Block::Table(t) => {
                for r in &t.rows {
                    let cells: Vec<String> = r
                        .cells
                        .iter()
                        .map(|c| {
                            let mut s = String::new();
                            story_text(&c.blocks, &mut s);
                            s.trim_end().replace('\n', " / ")
                        })
                        .collect();
                    out.push_str(&cells.join("\t"));
                    out.push('\n');
                }
            }
        }
    }
}

fn dialog_name(d: &Dialog) -> String {
    match d {
        Dialog::Error(e) => format!("error: {e}"),
        Dialog::Unsaved(a) => format!("unsaved_changes (then {a:?})"),
        other => {
            let dbg = format!("{other:?}");
            let mut out = String::new();
            for (i, ch) in dbg.split('(').next().unwrap_or_default().chars().enumerate() {
                if ch.is_uppercase() && i > 0 {
                    out.push('_');
                }
                out.push(ch.to_ascii_lowercase());
            }
            out
        }
    }
}

fn state_json(s: &App) -> Value {
    let caret = s.ed.resolved_caret();
    let para = s.ed.doc.para_at(&s.ed.sel.focus);
    let style = para.and_then(|p| s.ed.doc.styles.para_style_id(&p.props).map(str::to_owned)).unwrap_or_else(|| "Normal".into());
    let fmt = char_json(&s.ed.doc, Some(&style), &caret);
    json!({
        "path": s.path.as_ref().map(|p| p.display().to_string()),
        "title": s.title.text,
        "dirty": s.ed.is_dirty(),
        "version": s.ed.version,
        "pages": s.layout.pages.len(),
        "layout_complete": s.layout.complete,
        "zoom": s.zoom,
        "pageless": s.pageless,
        "mode": if s.ed.suggesting.is_some() { "suggesting" } else { "editing" },
        "can_undo": s.ed.can_undo(),
        "can_redo": s.ed.can_redo(),
        "selection": {
            "anchor": pos_json(&s.ed.doc, &s.ed.sel.anchor),
            "focus": pos_json(&s.ed.doc, &s.ed.sel.focus),
            "collapsed": s.ed.sel.is_collapsed(),
            "text": s.ed.selected_text(),
        },
        "caret_format": fmt,
        "paragraph_style": style,
        "dialog": s.dialog.as_ref().map(dialog_name),
        "menu_open": s.menu,
        "dropdown_open": s.dropdown,
        "context_menu_open": s.ctx_menu.is_some(),
        "find_bar": s.find_bar,
        "toast": s.toast.as_ref().map(|t| t.0.clone()),
        "comments": s.ed.doc.comments.len(),
        "suggestions": s.changes.len(),
        "words": s.ed.counts(true).0,
        "prefs": {
            "dark_mode": s.prefs.dark_mode,
            "dark_pages": s.prefs.dark_pages,
            "spellcheck": s.prefs.spellcheck,
            "grammar": s.prefs.grammar,
            "show_ruler": s.prefs.show_ruler,
            "show_outline": s.prefs.show_outline,
            "show_comments": s.prefs.show_comments,
            "nonprinting": s.prefs.nonprinting,
            "author": s.prefs.author,
        },
        "compact": !s.show_chrome,
    })
}

// ---- requests --------------------------------------------------------------------------------

fn opt_bool(p: &Value, k: &str) -> Option<bool> {
    p.get(k).and_then(Value::as_bool)
}

fn handle(s: &mut App, method: &str, p: &Value, tx: &mut Tx) -> Result<Value, String> {
    match method {
        "hello" => Ok(json!({ "app": "quire", "version": env!("CARGO_PKG_VERSION"), "pid": std::process::id(), "path": s.path.as_ref().map(|p| p.display().to_string()), "title": s.title.text })),
        "state" => Ok(state_json(s)),
        "commands" => Ok(crate::agent_cmds::catalog()),
        "run" => {
            let name = p.get("command").and_then(Value::as_str).ok_or("\"command\" is required")?;
            let c = crate::agent_cmds::parse(name, p.get("args").unwrap_or(&Value::Null))?;
            let ran = crate::agent_cmds::name_of(&c);
            cmd::run(s, c, tx);
            let mut b = brief(s);
            b["ran"] = json!(ran);
            Ok(b)
        }
        "document" => {
            let story = parse_story(p.get("story"))?;
            let formatting = opt_bool(p, "formatting").unwrap_or(false);
            let from = p.get("from").and_then(Value::as_u64).map_or(0, |v| v as usize);
            let to = p.get("to").and_then(Value::as_u64).map_or(usize::MAX, |v| v as usize);
            let blocks = s.ed.doc.story(story).ok_or("no such story")?;
            let total = blocks.len();
            let list = blocks_json(&s.ed.doc, story, blocks, &mut Vec::new(), formatting, Some((from, to)));
            let hfs: Vec<Value> = s.ed.doc.header_footers.iter().enumerate().map(|(i, h)| json!({ "story": format!("header_footer:{i}"), "kind": format!("{:?}", h.kind).to_lowercase(), "text": plain(&h.blocks) })).collect();
            let notes = |v: &[Note], k: &str| -> Vec<Value> { v.iter().map(|n| json!({ "story": format!("{k}:{}", n.id), "text": plain(&n.blocks) })).collect() };
            Ok(json!({
                "story": story_name(story),
                "total_blocks": total,
                "blocks": list,
                "headers_footers": hfs,
                "footnotes": notes(&s.ed.doc.footnotes, "footnote"),
                "endnotes": notes(&s.ed.doc.endnotes, "endnote"),
            }))
        }
        "text" => {
            let story = parse_story(p.get("story"))?;
            let mut t = String::new();
            story_text(s.ed.doc.story(story).ok_or("no such story")?, &mut t);
            Ok(json!(t))
        }
        "select" => {
            select(s, p)?;
            s.after_move(tx);
            Ok(brief(s))
        }
        "insert_text" => {
            let text = p.get("text").and_then(Value::as_str).ok_or("\"text\" is required")?;
            let auto = opt_bool(p, "autoformat").unwrap_or(false);
            for (i, line) in text.split('\n').enumerate() {
                if i > 0 {
                    s.ed.enter();
                }
                if line.is_empty() {
                    continue;
                }
                if auto {
                    crate::keys::type_with_autoformat(s, line);
                } else {
                    s.ed.type_text(line);
                }
            }
            Ok(brief(s))
        }
        "key" => {
            let chord = p.get("key").and_then(Value::as_str).ok_or("\"key\" is required, e.g. \"Enter\", \"ctrl+b\", \"shift+Left\"")?;
            let times = p.get("repeat").and_then(Value::as_u64).unwrap_or(1).clamp(1, 1000);
            let ev = parse_chord(chord)?;
            for _ in 0..times {
                crate::keys::on_key(s, &ev, tx);
            }
            Ok(brief(s))
        }
        "format" => {
            format_text(s, p)?;
            Ok(brief(s))
        }
        "paragraph" => {
            format_paragraph(s, p, tx)?;
            Ok(brief(s))
        }
        "find" => {
            let q = p.get("query").and_then(Value::as_str).ok_or("\"query\" is required")?;
            s.find.query = rune::TextEdit::new(q);
            s.find.match_case = opt_bool(p, "match_case").unwrap_or(false);
            s.find.regex = opt_bool(p, "regex").unwrap_or(false);
            s.run_find();
            if let Some(e) = &s.find.error {
                return Err(e.clone());
            }
            let doc = &s.ed.doc;
            let matches: Vec<Value> = s
                .find
                .matches
                .iter()
                .take(500)
                .map(|(path, r)| {
                    let text = doc.para(Story::Body, path).map(|pp| &pp.text[..]).unwrap_or("");
                    json!({ "path": path.to_vec(), "start": char_off(text, r.start), "end": char_off(text, r.end), "text": text.get(r.clone()).unwrap_or_default() })
                })
                .collect();
            Ok(json!({ "count": s.find.matches.len(), "matches": matches }))
        }
        "replace" => {
            let q = p.get("find").and_then(Value::as_str).ok_or("\"find\" is required")?;
            let r = p.get("replace").and_then(Value::as_str).ok_or("\"replace\" is required")?;
            s.find.query = rune::TextEdit::new(q);
            s.find.replace = rune::TextEdit::new(r);
            s.find.match_case = opt_bool(p, "match_case").unwrap_or(false);
            s.find.regex = opt_bool(p, "regex").unwrap_or(false);
            s.run_find();
            if let Some(e) = &s.find.error {
                return Err(e.clone());
            }
            let n = if opt_bool(p, "all").unwrap_or(true) {
                s.replace_all(tx)
            } else {
                let had = s.find.matches.len();
                s.select_match(tx);
                s.replace_one(tx);
                usize::from(had > 0)
            };
            Ok(json!({ "replaced": n }))
        }
        "open" => {
            let path = p.get("path").and_then(Value::as_str).ok_or("\"path\" is required")?;
            if s.ed.is_dirty() && !opt_bool(p, "discard_changes").unwrap_or(false) {
                return Err("the document has unsaved changes: save it first or pass discard_changes: true".into());
            }
            s.open_path(std::path::Path::new(path))?;
            s.preload_images();
            tx.scroll_to_instant(crate::state::DOC_SCROLL, 0.0, 0.0);
            Ok(brief(s))
        }
        "new" => {
            if s.ed.is_dirty() && !opt_bool(p, "discard_changes").unwrap_or(false) {
                return Err("the document has unsaved changes: save it first or pass discard_changes: true".into());
            }
            cmd::new_document(s, tx);
            Ok(brief(s))
        }
        "save" => {
            let path = match p.get("path").and_then(Value::as_str) {
                Some(x) => PathBuf::from(x),
                None => s.save_target().ok_or("this document has no path Quire can save to: pass \"path\"")?,
            };
            let saved = s.save_to(&path)?;
            Ok(json!({ "saved": saved.display().to_string() }))
        }
        "export" => {
            let path = PathBuf::from(p.get("path").and_then(Value::as_str).ok_or("\"path\" is required")?);
            let ext = p.get("format").and_then(Value::as_str).map(str::to_owned).or_else(|| path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase())).ok_or("pass \"format\" or a path with an extension")?;
            if ext == "pdf" {
                if !s.layout.complete {
                    s.relayout();
                }
                s.export_pdf(&path)?;
            } else {
                let fmt = quire_formats::SaveFormat::from_name(&format!("x.{ext}")).ok_or_else(|| format!("can't export {ext}"))?;
                let bytes = quire_formats::save(&s.ed.doc, fmt).map_err(|e| e.to_string())?;
                std::fs::write(&path, bytes).map_err(|e| format!("couldn't write {}: {e}", path.display()))?;
            }
            Ok(json!({ "exported": path.display().to_string() }))
        }
        "insert_image" => {
            let path = PathBuf::from(p.get("path").and_then(Value::as_str).ok_or("\"path\" is required")?);
            if opt_bool(p, "replace").unwrap_or(false) {
                cmd::replace_image_file(s, &path)?;
            } else {
                cmd::insert_image_file(s, &path, tx);
            }
            Ok(brief(s))
        }
        "set_title" => {
            let t = p.get("title").and_then(Value::as_str).ok_or("\"title\" is required")?;
            s.title = rune::TextEdit::new(t);
            Ok(brief(s))
        }
        "comments" => Ok(comments_json(s)),
        "comment" => comment(s, p, tx),
        "suggestions" => {
            let doc = &s.ed.doc;
            Ok(Value::Array(
                s.changes
                    .iter()
                    .map(|c| json!({ "id": c.id, "kind": format!("{:?}", c.kind).to_lowercase(), "author": c.author.as_ref(), "date": c.date.as_deref(), "text": c.text, "start": pos_json(doc, &c.start), "end": pos_json(doc, &c.end) }))
                    .collect(),
            ))
        }
        "resolve_suggestion" => {
            let accept = opt_bool(p, "accept").ok_or("\"accept\" (true/false) is required")?;
            let id = p.get("id").and_then(Value::as_u64).map(|v| v as u32);
            s.ed.resolve_changes(id, accept);
            Ok(brief(s))
        }
        "page_setup" => {
            page_setup(s, p, tx)?;
            Ok(brief(s))
        }
        "proofread" => {
            let story = parse_story(p.get("story"))?;
            let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
            let mut out = Vec::new();
            for path in s.ed.doc.para_paths(story) {
                let Some(para) = s.ed.doc.para(story, &path) else { continue };
                let t = &para.text;
                let mut found: Vec<(usize, usize, Value)> = Vec::new();
                if s.prefs.spellcheck {
                    for &(a, b) in crate::proof::misspelled(t, Some(para)).iter() {
                        found.push((a, b, json!({ "kind": "spelling", "message": "Possible spelling mistake", "suggestions": rune::spell::suggest(&t[a..b]).into_iter().take(3).collect::<Vec<_>>() })));
                    }
                }
                if s.prefs.grammar && cmd::checks_grammar(s, story, &path) {
                    for i in crate::proof::grammar_now(t).iter().filter(|i| !para.crosses_field(i.start, i.end)) {
                        found.push((i.start, i.end, json!({ "kind": "grammar", "rule": i.kind, "message": i.message, "suggestions": i.fixes })));
                    }
                }
                found.sort_by_key(|f| f.0);
                for (a, b, mut v) in found {
                    v["path"] = json!(path.to_vec());
                    v["start"] = json!(char_off(t, a));
                    v["end"] = json!(char_off(t, b));
                    v["text"] = json!(&t[a..b]);
                    out.push(v);
                }
                if out.len() >= limit {
                    break;
                }
            }
            out.truncate(limit);
            Ok(json!({ "dictionaries_loaded": crate::proof::spell_ready(), "issues": out }))
        }
        "set_pref" => {
            let key = p.get("key").and_then(Value::as_str).ok_or("\"key\" is required")?;
            let v = p.get("value").ok_or("\"value\" is required")?;
            set_pref(s, key, v)?;
            s.prefs.save();
            Ok(state_json(s)["prefs"].clone())
        }
        _ => Err(format!("unknown method {method:?}")),
    }
}

fn brief(s: &App) -> Value {
    json!({
        "version": s.ed.version,
        "dirty": s.ed.is_dirty(),
        "selection": { "anchor": pos_json(&s.ed.doc, &s.ed.sel.anchor), "focus": pos_json(&s.ed.doc, &s.ed.sel.focus), "text": s.ed.selected_text().chars().take(200).collect::<String>() },
        "dialog": s.dialog.as_ref().map(dialog_name),
        "pages": s.layout.pages.len(),
    })
}

fn select(s: &mut App, p: &Value) -> Result<(), String> {
    let doc = &s.ed.doc;
    if opt_bool(p, "all").unwrap_or(false) {
        s.ed.select_all();
        return Ok(());
    }
    if let Some(t) = p.get("text").and_then(Value::as_str) {
        let n = p.get("occurrence").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
        let case = opt_bool(p, "match_case").unwrap_or(true);
        let story = parse_story(p.get("story"))?;
        let needle = if case { t.to_owned() } else { t.to_lowercase() };
        let mut seen = 0;
        for path in doc.para_paths(story) {
            let Some(para) = doc.para(story, &path) else { continue };
            let hay = if case { para.text.clone() } else { para.text.to_lowercase() };
            if hay.len() != para.text.len() && !case {
                continue;
            }
            for (b, _) in hay.match_indices(&needle) {
                seen += 1;
                if seen == n {
                    let a = Pos::new(story, path.clone(), b);
                    let f = Pos::new(story, path, b + needle.len());
                    s.ed.sel = Selection { anchor: a, focus: f };
                    return Ok(());
                }
            }
        }
        return Err(format!("{t:?} occurs {seen} time(s) in {}", story_name(story)));
    }
    if let Some(pp) = p.get("paragraph") {
        let a = parse_pos(doc, &json!({ "story": p.get("story"), "path": pp, "offset": 0 }))?;
        let f = parse_pos(doc, &json!({ "story": p.get("story"), "path": pp, "offset": "end" }))?;
        s.ed.sel = Selection { anchor: a, focus: f };
        return Ok(());
    }
    if let Some(st) = p.get("start") {
        let a = parse_pos(doc, st)?;
        let f = match p.get("end") {
            Some(e) => parse_pos(doc, e)?,
            None => a.clone(),
        };
        s.ed.sel = Selection { anchor: a, focus: f };
        return Ok(());
    }
    match p.get("to").and_then(Value::as_str) {
        Some("start") => {
            let st = parse_story(p.get("story"))?;
            s.ed.sel = Selection::caret(doc.story_start(st));
            Ok(())
        }
        Some("end") => {
            let st = parse_story(p.get("story"))?;
            s.ed.sel = Selection::caret(doc.story_end(st));
            Ok(())
        }
        _ => Err("pass one of: all, text (+occurrence), paragraph (path), start/end positions, or to: start|end".into()),
    }
}

fn format_text(s: &mut App, p: &Value) -> Result<(), String> {
    let o = p.as_object().ok_or("expected an object")?;
    let color = match o.get("color") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(c)) => Some(Some(crate::agent_cmds::parse_color(c)?)),
        _ => return Err("\"color\" is \"#RRGGBB\" or null".into()),
    };
    let highlight = match o.get("highlight") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(c)) => Some(Some(crate::agent_cmds::parse_color(c)?)),
        _ => return Err("\"highlight\" is \"#RRGGBB\" or null".into()),
    };
    if let Some(f) = o.get("font").and_then(Value::as_str) {
        let scripts = s.engine.shaper.fonts.scripts(f);
        s.ed.set_font(f, scripts);
    }
    if let Some(sz) = o.get("size").and_then(Value::as_f64) {
        s.ed.set_size(sz as f32);
    }
    if let Some(c) = color {
        s.ed.set_color(c);
    }
    if let Some(h) = highlight {
        s.ed.set_highlight(h);
    }
    if let Some(l) = o.get("link") {
        s.ed.set_link(l.as_str().filter(|x| !x.is_empty()));
    }
    let flags: Vec<(&str, bool)> = ["bold", "italic", "underline", "strike", "superscript", "subscript", "small_caps"].iter().filter_map(|k| o.get(*k).and_then(Value::as_bool).map(|v| (*k, v))).collect();
    if !flags.is_empty() {
        s.ed.format(|c| {
            for (k, v) in &flags {
                match *k {
                    "bold" => (c.bold, c.cs_bold) = (Some(*v), Some(*v)),
                    "italic" => (c.italic, c.cs_italic) = (Some(*v), Some(*v)),
                    "underline" => c.underline = Some(if *v { Underline::Single } else { Underline::None }),
                    "strike" => c.strike = Some(*v),
                    "small_caps" => c.small_caps = Some(*v),
                    "superscript" => c.vert_align = Some(if *v { VertAlign::Super } else { VertAlign::Baseline }),
                    "subscript" => c.vert_align = Some(if *v { VertAlign::Sub } else { VertAlign::Baseline }),
                    _ => {}
                }
            }
        });
    }
    Ok(())
}

fn format_paragraph(s: &mut App, p: &Value, tx: &mut Tx) -> Result<(), String> {
    let o = p.as_object().ok_or("expected an object")?;
    if let Some(st) = o.get("style").and_then(Value::as_str) {
        cmd::run(s, crate::agent_cmds::parse("style", &json!({ "style": st }))?, tx);
    }
    if let Some(a) = o.get("align").and_then(Value::as_str) {
        cmd::run(s, crate::agent_cmds::parse("align", &json!({ "align": a }))?, tx);
    }
    if let Some(l) = o.get("list") {
        let want = l.as_str().unwrap_or("none");
        let cur = s.ed.doc.para_at(&s.ed.sel.focus).map(|pp| s.ed.doc.styles.resolve_para(&pp.props, &s.ed.doc.numbering)).and_then(|r| r.numbering.flatten()).and_then(|nr| s.ed.doc.numbering.kind_of(nr.num_id));
        let kind = match want {
            "none" => None,
            k => Some(match k {
                "bullet" => ListKind::Bullet,
                "numbered" => ListKind::Numbered,
                "check" => ListKind::Check,
                _ => return Err(format!("unknown list {k:?}")),
            }),
        };
        if cur != kind {
            match (cur, kind) {
                (Some(c), None) => s.ed.toggle_list(c),
                (_, Some(k)) => s.ed.toggle_list(k),
                _ => {}
            }
        }
    }
    let tw = |k: &str| o.get(k).and_then(Value::as_f64).map(|v| (v * 20.0).round() as i32);
    let (sb, sa, il, ir, ifst) = (tw("space_before_pt"), tw("space_after_pt"), tw("indent_left_pt"), tw("indent_right_pt"), tw("indent_first_pt"));
    let ls = o.get("line_spacing").and_then(Value::as_f64);
    let (kn, kl, pbb, wc) = (opt_bool(p, "keep_with_next"), opt_bool(p, "keep_lines_together"), opt_bool(p, "page_break_before"), opt_bool(p, "widow_control"));
    if [sb, sa, il, ir, ifst].iter().any(Option::is_some) || ls.is_some() || [kn, kl, pbb, wc].iter().any(Option::is_some) {
        s.ed.format_para(|pp| {
            if sb.is_some() {
                pp.space_before = sb;
                pp.before_auto = Some(false);
            }
            if sa.is_some() {
                pp.space_after = sa;
                pp.after_auto = Some(false);
            }
            if il.is_some() {
                pp.indent_left = il;
            }
            if ir.is_some() {
                pp.indent_right = ir;
            }
            if ifst.is_some() {
                pp.indent_first = ifst;
            }
            if let Some(l) = ls {
                pp.line = Some(LineSpacing::Multiple(l as f32));
            }
            if kn.is_some() {
                pp.keep_next = kn;
            }
            if kl.is_some() {
                pp.keep_lines = kl;
            }
            if pbb.is_some() {
                pp.page_break_before = pbb;
            }
            if wc.is_some() {
                pp.widow_control = wc;
            }
        });
    }
    Ok(())
}

fn comments_json(s: &App) -> Value {
    let doc = &s.ed.doc;
    let ranges: std::collections::HashMap<u32, (Pos, Pos)> = s.comment_ranges.iter().map(|(id, a, b)| (*id, (a.clone(), b.clone()))).collect();
    Value::Array(
        doc.comments
            .iter()
            .map(|c| {
                let mut t = String::new();
                story_text(&c.blocks, &mut t);
                let range = ranges.get(&c.id).map(|(a, b)| {
                    let quoted = if a.story == b.story && a.path == b.path { doc.para_at(a).and_then(|pp| pp.text.get(a.off()..b.off())).unwrap_or_default().to_owned() } else { String::new() };
                    json!({ "start": pos_json(doc, a), "end": pos_json(doc, b), "quoted": quoted })
                });
                json!({ "id": c.id, "parent": c.parent, "author": c.author.as_ref(), "date": c.date.as_deref(), "text": t.trim_end(), "resolved": c.done, "range": range })
            })
            .collect(),
    )
}

fn comment(s: &mut App, p: &Value, tx: &mut Tx) -> Result<Value, String> {
    let action = p.get("action").and_then(Value::as_str).ok_or("\"action\": add|reply|edit|resolve|reopen|delete")?;
    let id = p.get("id").and_then(Value::as_u64).map(|v| v as u32);
    let text = p.get("text").and_then(Value::as_str);
    let (author, initials) = (s.prefs.author.clone(), crate::comments::initials_of(&s.prefs.author));
    let date = crate::comments::now_iso();
    let need_id = || id.ok_or("\"id\" is required");
    match action {
        "add" => {
            if s.ed.sel.is_collapsed() {
                return Err("select the text to comment on first (select tool)".into());
            }
            let new = s.ed.add_comment(&author, &initials, &date, text.ok_or("\"text\" is required")?).ok_or("couldn't add a comment here")?;
            s.active_comment = Some(new);
            s.after_edit(tx);
            return Ok(json!({ "id": new }));
        }
        "reply" => {
            let new = s.ed.reply_comment(need_id()?, &author, &initials, &date, text.ok_or("\"text\" is required")?);
            return Ok(json!({ "id": new }));
        }
        "edit" => s.ed.edit_comment(need_id()?, text.ok_or("\"text\" is required")?),
        "resolve" => s.ed.resolve_comment(need_id()?, true),
        "reopen" => s.ed.resolve_comment(need_id()?, false),
        "delete" => s.ed.delete_comment(need_id()?),
        x => return Err(format!("unknown comment action {x:?}")),
    }
    Ok(json!({ "ok": true }))
}

fn page_setup(s: &mut App, p: &Value, tx: &mut Tx) -> Result<(), String> {
    cmd::run(s, Cmd::PageSetup, tx);
    let inches = |k: &str| p.get(k).and_then(Value::as_f64).map(|v| rune::TextEdit::new(format!("{v:.3}")));
    for (i, k) in ["margin_top_in", "margin_bottom_in", "margin_left_in", "margin_right_in"].iter().enumerate() {
        if let Some(t) = inches(k) {
            s.setup_fields[i] = t;
        }
    }
    if let Some(o) = p.get("orientation").and_then(Value::as_str) {
        s.setup_landscape = o == "landscape";
    }
    if let Some(name) = p.get("paper").and_then(Value::as_str) {
        let n = name.to_ascii_lowercase();
        s.setup_paper = crate::chrome::PAPERS.iter().position(|(pn, _, _)| pn.to_ascii_lowercase().starts_with(&n)).ok_or_else(|| format!("unknown paper {name:?} (Letter, Legal, Tabloid, Statement, Executive, A3, A4, A5, B5)"))?;
    }
    match p.get("page_color") {
        Some(Value::Null) => s.setup_color = None,
        Some(Value::String(c)) => s.setup_color = Some(crate::agent_cmds::parse_color(c)?),
        _ => {}
    }
    if let Some(pl) = opt_bool(p, "pageless") {
        s.setup_pageless = pl;
    }
    crate::chrome::apply_page_setup(s, tx);
    Ok(())
}

fn set_pref(s: &mut App, key: &str, v: &Value) -> Result<(), String> {
    let b = || v.as_bool().ok_or_else(|| format!("{key} takes true or false"));
    match key {
        "dark_mode" => s.prefs.dark_mode = b()?,
        "dark_pages" => s.prefs.dark_pages = b()?,
        "spellcheck" => s.prefs.spellcheck = b()?,
        "grammar" => s.prefs.grammar = b()?,
        "show_ruler" => s.prefs.show_ruler = b()?,
        "show_outline" => s.prefs.show_outline = b()?,
        "show_comments" => s.prefs.show_comments = b()?,
        "nonprinting" => s.prefs.nonprinting = b()?,
        "word_count_chip" => s.prefs.word_count_chip = b()?,
        "smart_quotes" => s.prefs.smart_quotes = b()?,
        "auto_capitalize" => s.prefs.auto_capitalize = b()?,
        "auto_lists" => s.prefs.auto_lists = b()?,
        "author" => s.prefs.author = v.as_str().ok_or("author takes a string")?.to_owned(),
        _ => return Err(format!("unknown preference {key:?}")),
    }
    crate::theme::set_dark(s.prefs.dark_mode);
    Ok(())
}

/// `"ctrl+shift+Enter"`, `"Backspace"`, `"a"`, `"alt+shift+5"` → a key event.
pub fn parse_chord(chord: &str) -> Result<rune::KeyEvent, String> {
    use rune::{Key, Mods};
    let mut mods = Mods::default();
    let parts: Vec<&str> = chord.split('+').collect();
    let (last, pre) = if chord.ends_with("++") { ("+", &parts[..parts.len() - 2]) } else { (parts[parts.len() - 1], &parts[..parts.len() - 1]) };
    for m in pre {
        match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "mod" => {
                mods.cmd = true;
                mods.ctrl = true;
            }
            "shift" => mods.shift = true,
            "alt" | "option" => mods.alt = true,
            "super" | "meta" | "logo" => mods.logo = true,
            x => return Err(format!("unknown modifier {x:?}")),
        }
    }
    let key = match last.to_ascii_lowercase().as_str() {
        "enter" | "return" => Key::Enter,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "space" => {
            if mods.cmd {
                Key::Command(' ')
            } else {
                Key::Text(" ".into())
            }
        }
        _ if last.chars().count() == 1 => {
            let c = last.chars().next().unwrap_or(' ');
            if mods.cmd { Key::Command(c.to_ascii_lowercase()) } else { Key::Text(if mods.shift { c.to_uppercase().to_string() } else { c.to_string() }) }
        }
        _ => return Err(format!("unknown key {last:?}")),
    };
    Ok(rune::KeyEvent { key, mods })
}
