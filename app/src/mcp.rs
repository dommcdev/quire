//! `quire mcp`: a Model Context Protocol server on stdio, so AI agents can drive Quire.
//!
//! It attaches to a running Quire window (or launches one, visible or headless) and forwards
//! two kinds of tools:
//! - document tools to the window's control socket (`agent.rs`): every menu/toolbar/shortcut
//!   command by name, reading the document, selecting, typing, formatting, files, comments;
//! - UI tools to Rune's inspector socket: the element tree, clicks, keys, typing, scrolling,
//!   drags and screenshots, exactly as a person uses the window.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::agent;

const PROTOCOL: &str = "2025-06-18";

const INSTRUCTIONS: &str = "Quire is a desktop word processor (Google Docs look, DOCX/ODT files). \
Tools act on one Quire window: the most recent one, or one you launch/attach. \
Prefer the document tools (read_document, select, insert_text, format_text, format_paragraph, run_command, \
save_document…): they're exact and fast. Positions are {path, offset}: path is block indices from read_document \
(a table cell's paragraph is [table, row, cell, block]); offset counts characters. \
list_commands names every menu, toolbar and shortcut action for run_command. \
For anything else (dialogs, menus, the ruler, dragging images), use the ui_* tools as a person would: \
ui_tree lists what's on screen with names, keys and bounds; ui_click/ui_type/ui_key/ui_drag act; \
screenshot shows the window.";

struct Target {
    pid: u32,
    ui: Option<PathBuf>,
    child: Option<Child>,
    headless: bool,
}

struct Server {
    target: Option<Target>,
    launched: Vec<Child>,
    next_id: u64,
    default_headless: bool,
}

pub fn main(args: Vec<String>) -> i32 {
    let mut server = Server { target: None, launched: Vec::new(), next_id: 1, default_headless: args.iter().any(|a| a == "--headless") || std::env::var_os("QUIRE_MCP_HEADLESS").is_some() };
    if args.iter().any(|a| a == "--help" || a == "-h") {
        eprintln!("usage: quire mcp [--headless]\n\nAn MCP (Model Context Protocol) server on stdin/stdout that drives Quire windows.\nAdd it to an agent as a stdio server with the command `quire mcp`.");
        return 0;
    }
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            let _ = writeln!(out, "{}", json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } }));
            continue;
        };
        let Some(id) = msg.get("id").cloned() else { continue }; // notifications
        let method = msg.get("method").and_then(Value::as_str).unwrap_or_default();
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
        let resp = match method {
            "initialize" => json!({ "jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "quire", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            }}),
            "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
            "tools/list" => json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": tools() } }),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let result = match server.call(name, &args) {
                    Ok(content) => json!({ "content": content, "isError": false }),
                    Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
                };
                json!({ "jsonrpc": "2.0", "id": id, "result": result })
            }
            _ => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("method not found: {method}") } }),
        };
        if writeln!(out, "{resp}").and_then(|_| out.flush()).is_err() {
            break;
        }
    }
    // Headless windows end with the session; visible ones stay for the person.
    for mut c in server.launched.drain(..) {
        let _ = c.kill();
        let _ = c.wait();
    }
    if let Some(t) = server.target.as_mut()
        && t.headless
        && let Some(c) = t.child.as_mut()
    {
        let _ = c.kill();
    }
    0
}

// ---- tool catalog ---------------------------------------------------------------------------

fn tool(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({ "name": name, "description": description, "inputSchema": { "type": "object", "properties": props, "required": required } })
}

fn pos_schema() -> Value {
    json!({ "type": "object", "description": "{story?, path, offset}: story is body (default), header_footer:N, footnote:ID or endnote:ID; path is block indices; offset is a character count or \"end\"", "properties": { "story": { "type": "string" }, "path": { "type": "array", "items": { "type": "integer" } }, "offset": {} } })
}

fn tools() -> Vec<Value> {
    let b = json!({ "type": "boolean" });
    let s = json!({ "type": "string" });
    let n = json!({ "type": "number" });
    let i = json!({ "type": "integer" });
    vec![
        tool("launch", "Open a new Quire window (optionally on a file) and make it the target. headless runs it offscreen.", json!({ "path": s, "headless": b }), &[]),
        tool("list_windows", "List running Quire windows (pid, title, file, unsaved changes) and which one is targeted.", json!({}), &[]),
        tool("attach", "Target a running Quire window by pid (from list_windows).", json!({ "pid": i }), &["pid"]),
        tool("get_state", "The target window's state: file, title, unsaved changes, pages, zoom, mode, selection (positions and text), formatting at the caret, paragraph style, open dialog/menu, preferences.", json!({}), &[]),
        tool(
            "read_document",
            "The document's blocks: paragraphs (path, style, text, list) and tables (rows of cells of blocks), plus headers/footers and notes. formatting adds alignment, spacing, indents and styled runs (font, size, bold, colour, links, suggestions) and inline objects. from/to limit top-level block indices.",
            json!({ "story": s, "formatting": b, "from": i, "to": i }),
            &[],
        ),
        tool("get_text", "The document as plain text (tables as tab-separated rows).", json!({ "story": s }), &[]),
        tool("list_commands", "Every command (menus, toolbar, shortcuts) run_command accepts, with arguments.", json!({}), &[]),
        tool("run_command", "Run a command by name, as the menu, toolbar button or shortcut does, on the current selection. See list_commands.", json!({ "command": s, "args": { "type": "object" } }), &["command"]),
        tool(
            "select",
            "Set the selection: {all:true}; {text, occurrence?, match_case?, story?} selects the n-th occurrence; {paragraph: path}; {start: pos, end?: pos}; or {to: \"start\"|\"end\", story?}.",
            json!({ "all": b, "text": s, "occurrence": i, "match_case": b, "story": s, "paragraph": { "type": "array", "items": i }, "start": pos_schema(), "end": pos_schema(), "to": s }),
            &[],
        ),
        tool("insert_text", "Type text at the selection (replacing it). \\n starts a new paragraph. autoformat applies smart quotes, substitutions and Docs' list/heading autoformat as when typing.", json!({ "text": s, "autoformat": b }), &["text"]),
        tool("press_key", "Press a key or shortcut in the document, e.g. Enter, Backspace, Tab, shift+Left, ctrl+b, ctrl+alt+2, ctrl+Enter (page break). repeat presses it again.", json!({ "key": s, "repeat": i }), &["key"]),
        tool(
            "format_text",
            "Set character formatting on the selection (explicit values, not toggles): bold, italic, underline, strike, superscript, subscript, small_caps (booleans), font, size (pt), color/highlight (\"#RRGGBB\" or null), link (URL or \"\" to remove).",
            json!({ "bold": b, "italic": b, "underline": b, "strike": b, "superscript": b, "subscript": b, "small_caps": b, "font": s, "size": n, "color": {}, "highlight": {}, "link": s }),
            &[],
        ),
        tool(
            "format_paragraph",
            "Set paragraph formatting on the selected paragraphs: style (Normal, Title, Subtitle, Heading1..6), align (left/center/right/justify), list (bullet/numbered/check/none), line_spacing (multiple), space_before_pt, space_after_pt, indent_left_pt, indent_right_pt, indent_first_pt (negative = hanging), keep_with_next, keep_lines_together, page_break_before, widow_control.",
            json!({ "style": s, "align": s, "list": s, "line_spacing": n, "space_before_pt": n, "space_after_pt": n, "indent_left_pt": n, "indent_right_pt": n, "indent_first_pt": n, "keep_with_next": b, "keep_lines_together": b, "page_break_before": b, "widow_control": b }),
            &[],
        ),
        tool(
            "proofread",
            "Spelling and grammar issues in a story (default the body), as the red and blue underlines show them: path, start/end character offsets, the flagged text, kind (spelling/grammar), message and suggested replacements. Fix one with select + insert_text.",
            json!({ "story": s, "limit": i }),
            &[],
        ),
        tool("find", "Find text in the body: matches with paragraph paths and character ranges.", json!({ "query": s, "match_case": b, "regex": b }), &["query"]),
        tool("replace", "Find and replace in the body (all by default). regex replacements may use $1.", json!({ "find": s, "replace": s, "match_case": b, "regex": b, "all": b }), &["find", "replace"]),
        tool("open_document", "Open a file (DOCX, ODT, DOC, RTF, Markdown, HTML, text) in the target window.", json!({ "path": s, "discard_changes": b }), &["path"]),
        tool("new_document", "Start a new blank document in the target window.", json!({ "discard_changes": b }), &[]),
        tool("save_document", "Save (to path, which also becomes the document's file; the extension picks DOCX/ODT/MD/TXT…), or to its own file.", json!({ "path": s }), &[]),
        tool("export_document", "Write the document to path as pdf, docx, odt, rtf, epub, md, html or txt, without changing its file.", json!({ "path": s, "format": s }), &["path"]),
        tool("insert_image", "Insert a picture file at the caret, or with replace:true swap the selected image's picture.", json!({ "path": s, "replace": b }), &["path"]),
        tool("set_title", "Rename the document's title.", json!({ "title": s }), &["title"]),
        tool("list_comments", "Comments: id, thread parent, author, text, resolved, and the text range they're on.", json!({}), &[]),
        tool("comment", "Comment actions: add (on the selection, with text), reply (id, text), edit (id, text), resolve (id), reopen (id), delete (id).", json!({ "action": s, "id": i, "text": s }), &["action"]),
        tool("list_suggestions", "Suggested edits (tracked changes): id, kind, author, text, range.", json!({}), &[]),
        tool("resolve_suggestion", "Accept or reject one suggestion by id, or all when id is omitted.", json!({ "id": i, "accept": b }), &["accept"]),
        tool(
            "page_setup",
            "Page setup for the whole document: paper (Letter, Legal, Tabloid, Statement, Executive, A3, A4, A5, B5), orientation (portrait/landscape), margin_*_in (inches), page_color (\"#RRGGBB\" or null), pageless.",
            json!({ "paper": s, "orientation": s, "margin_top_in": n, "margin_bottom_in": n, "margin_left_in": n, "margin_right_in": n, "page_color": {}, "pageless": b }),
            &[],
        ),
        tool("set_preference", "Set a preference: dark_mode, dark_pages, spellcheck, show_ruler, show_outline, show_comments, nonprinting, word_count_chip, smart_quotes, auto_capitalize, auto_lists (booleans) or author (string).", json!({ "key": s, "value": {} }), &["key", "value"]),
        tool("screenshot", "A PNG of the window (or of rect [x, y, w, h] in window points).", json!({ "rect": { "type": "array", "items": n } }), &[]),
        tool(
            "ui_tree",
            "What's on screen: one line per element with its role, name, key, bounds (x, y, w, h in window points), state and value. Menus, dialogs and popups appear when open. filter keeps lines containing it (and their ancestors).",
            json!({ "filter": s }),
            &[],
        ),
        tool(
            "ui_click",
            "Click an element (by key, or by name as ui_tree shows it, optionally narrowed by role; the topmost match wins, so an open menu's item beats a toolbar button) or a point. button: left (default) or right; count: 2 double-clicks, 3 triple-clicks. Use for menus, toolbar buttons, dialog buttons, the page.",
            json!({ "key": s, "name": s, "role": s, "x": n, "y": n, "button": s, "count": i }),
            &[],
        ),
        tool(
            "ui_action",
            "A semantic action on an element (by key, or name and role): click, focus, expand, collapse, increment, decrement, scrollIntoView, contextMenu — the actions ui_tree's elements offer to assistive technology.",
            json!({ "key": s, "name": s, "role": s, "action": s }),
            &["action"],
        ),
        tool("ui_type", "Type text into whatever has the keyboard (a dialog field, the title, or the document).", json!({ "text": s }), &["text"]),
        tool("ui_key", "Press a key or shortcut as the keyboard does (to the focused element), e.g. Enter, Escape, Tab, ctrl+s, ctrl+shift+v, alt+shift+5, Down.", json!({ "key": s, "repeat": i }), &["key"]),
        tool("ui_scroll", "Scroll at a point (default: the middle of the window) by dx, dy points (positive dy scrolls down).", json!({ "x": n, "y": n, "dx": n, "dy": n }), &[]),
        tool("ui_drag", "Drag with the mouse from one point to another (resize images, move them, drag the ruler, select text).", json!({ "from": { "type": "array", "items": n }, "to": { "type": "array", "items": n } }), &["from", "to"]),
        tool("ui_hover", "Move the pointer over a point (shows tooltips).", json!({ "x": n, "y": n }), &["x", "y"]),
        tool("ui_focus", "Give the keyboard to an element by key (a text field, say).", json!({ "key": s }), &["key"]),
        tool(
            "ui_input",
            "Raw Rune input script events, for anything the other ui_ tools don't cover: e.g. [{\"type\":\"file-dialog\",\"path\":\"/tmp/a.png\"}] answers a file dialog, {\"type\":\"paste\",\"paste\":\"text\"} pastes, {\"type\":\"magnify\",…}.",
            json!({ "events": { "type": "array", "items": { "type": "object" } } }),
            &["events"],
        ),
        tool("ui_wait", "Wait until the window is idle, or (with text) until that text is on screen; timeout in seconds (default 5).", json!({ "text": s, "timeout": n }), &[]),
    ]
}

// ---- sockets --------------------------------------------------------------------------------

#[cfg(unix)]
fn rpc(path: &Path, req: &Value, timeout: Duration) -> Result<Value, String> {
    use std::os::unix::net::UnixStream;
    let mut s = UnixStream::connect(path).map_err(|e| format!("can't reach {}: {e}", path.display()))?;
    s.set_read_timeout(Some(timeout)).ok();
    writeln!(s, "{req}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|e| format!("no answer from {}: {e}", path.display()))?;
    serde_json::from_str(&line).map_err(|e| format!("bad answer: {e}"))
}

#[cfg(not(unix))]
fn rpc(_path: &Path, _req: &Value, _timeout: Duration) -> Result<Value, String> {
    Err("quire mcp needs Unix sockets (Linux or macOS)".into())
}

fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists() || !Path::new("/proc").exists()
}

impl Server {
    fn ctl(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let t = self.ensure()?;
        let path = agent::ctl_path(t);
        let id = self.next_id;
        self.next_id += 1;
        let r = rpc(&path, &json!({ "id": id, "method": method, "params": params }), Duration::from_secs(130))?;
        if let Some(e) = r.get("error").filter(|e| !e.is_null()) {
            return Err(e.as_str().map_or_else(|| e.to_string(), str::to_owned));
        }
        Ok(r.get("result").cloned().unwrap_or(Value::Null))
    }

    fn ui(&mut self, method: &str, mut params: Value) -> Result<Value, String> {
        self.ensure()?;
        let path = self.target.as_ref().and_then(|t| t.ui.clone()).ok_or(
            "this is a window someone opened, so it has no UI inspector (that would turn its file dialogs off): document tools and screenshot work; for ui_* tools, `launch` a window of your own",
        )?;
        let id = self.next_id;
        self.next_id += 1;
        let timeout = params.get("timeout").and_then(Value::as_f64).unwrap_or(10.0) + 10.0;
        if let Some(o) = params.as_object_mut() {
            o.entry("window").or_insert(json!("main"));
        }
        let r = rpc(&path, &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }), Duration::from_secs_f64(timeout))?;
        if let Some(e) = r.get("error").filter(|e| !e.is_null()) {
            return Err(e.get("message").and_then(Value::as_str).map_or_else(|| e.to_string(), str::to_owned));
        }
        Ok(r.get("result").cloned().unwrap_or(Value::Null))
    }

    /// The target's pid: the current one if it's still there, else the newest running window,
    /// else a new one.
    fn ensure(&mut self) -> Result<u32, String> {
        if let Some(t) = &self.target
            && alive(t.pid)
            && agent::ctl_path(t.pid).exists()
        {
            return Ok(t.pid);
        }
        self.target = None;
        if let Some((pid, _)) = instances().into_iter().next() {
            self.attach_pid(pid);
            return Ok(pid);
        }
        self.launch(None, self.default_headless)
    }

    fn attach_pid(&mut self, pid: u32) {
        let ui = agent::ui_path(pid);
        self.target = Some(Target { pid, ui: ui.exists().then_some(ui), child: None, headless: false });
    }

    fn launch(&mut self, path: Option<&str>, headless: bool) -> Result<u32, String> {
        // Without a display there's no window to open: run offscreen.
        let no_display = cfg!(target_os = "linux") && ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY"].iter().all(|v| std::env::var_os(v).is_none_or(|x| x.is_empty()));
        let headless = headless || no_display;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut cmd = std::process::Command::new(exe);
        let ui = headless.then(|| agent::socket_dir().join(format!("mcp-{}-{}.ui", std::process::id(), self.next_id)));
        self.next_id += 1;
        if let Some(ui) = &ui {
            let _ = std::fs::create_dir_all(agent::socket_dir());
            cmd.env("RUNE_INSPECT_SOCKET", ui).arg("--realtime").args(["--size", "1280x860"]);
        }
        if let Some(p) = path {
            let abs = std::fs::canonicalize(p).map_err(|e| format!("{p}: {e}"))?;
            cmd.arg("--").arg(abs);
        }
        let log = std::env::temp_dir().join(format!("quire-mcp-{}-{}.log", std::process::id(), self.next_id));
        let err = std::fs::File::create(&log).map(std::process::Stdio::from).unwrap_or_else(|_| std::process::Stdio::null());
        cmd.env("QUIRE_AGENT_LAUNCHED", "1").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(err);
        let mut child = cmd.spawn().map_err(|e| format!("couldn't start Quire: {e}"))?;
        let pid = child.id();
        // Wait for the control socket (and the inspector) to answer.
        let deadline = Instant::now() + Duration::from_secs(20);
        let ui = ui.unwrap_or_else(|| agent::ui_path(pid));
        loop {
            let ok = rpc(&agent::ctl_path(pid), &json!({ "id": 0, "method": "hello" }), Duration::from_secs(5)).is_ok();
            if ok && (!cfg!(feature = "tooling") || ui.exists()) {
                break;
            }
            if let Ok(Some(status)) = child.try_wait() {
                let tail = std::fs::read_to_string(&log).unwrap_or_default();
                let tail: String = tail.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
                return Err(format!("Quire exited ({status}) before it was ready: {tail}"));
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                return Err("Quire started but didn't open its control socket".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if let Some(old) = self.target.take()
            && let Some(c) = old.child
            && old.headless
        {
            self.launched.push(c);
        }
        self.target = Some(Target { pid, ui: ui.exists().then_some(ui), child: Some(child), headless });
        Ok(pid)
    }

    fn call(&mut self, name: &str, a: &Value) -> Result<Vec<Value>, String> {
        let text = |v: Value| -> Vec<Value> { vec![json!({ "type": "text", "text": if let Value::String(s) = &v { s.clone() } else { serde_json::to_string_pretty(&v).unwrap_or_default() } })] };
        let str_arg = |k: &str| a.get(k).and_then(Value::as_str);
        match name {
            "launch" => {
                let pid = self.launch(str_arg("path"), a.get("headless").and_then(Value::as_bool).unwrap_or(self.default_headless))?;
                Ok(text(json!({ "pid": pid, "state": self.ctl("hello", json!({}))? })))
            }
            "list_windows" => {
                let cur = self.target.as_ref().map(|t| t.pid);
                let list: Vec<Value> = instances()
                    .into_iter()
                    .map(|(pid, _)| {
                        let info = rpc(&agent::ctl_path(pid), &json!({ "id": 0, "method": "state" }), Duration::from_secs(5)).ok().and_then(|r| r.get("result").cloned()).unwrap_or(Value::Null);
                        json!({ "pid": pid, "targeted": Some(pid) == cur, "title": info.get("title"), "path": info.get("path"), "dirty": info.get("dirty") })
                    })
                    .collect();
                Ok(text(Value::Array(list)))
            }
            "attach" => {
                let pid = a.get("pid").and_then(Value::as_u64).ok_or("pid is required")? as u32;
                if !agent::ctl_path(pid).exists() || !alive(pid) {
                    return Err(format!("no Quire window with pid {pid}"));
                }
                self.attach_pid(pid);
                Ok(text(self.ctl("state", json!({}))?))
            }
            "get_state" => Ok(text(self.ctl("state", json!({}))?)),
            "read_document" => Ok(text(self.ctl("document", a.clone())?)),
            "get_text" => Ok(text(self.ctl("text", a.clone())?)),
            "list_commands" => {
                let list = self.ctl("commands", json!({}))?;
                let lines: Vec<String> = list
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| {
                        let args = c["args"].as_str().unwrap_or_default();
                        format!("{}{} — {}", c["name"].as_str().unwrap_or_default(), if args.is_empty() { String::new() } else { format!(" {{{args}}}") }, c["description"].as_str().unwrap_or_default())
                    })
                    .collect();
                Ok(text(json!(lines.join("\n"))))
            }
            "run_command" => Ok(text(self.ctl("run", json!({ "command": a.get("command"), "args": a.get("args").cloned().unwrap_or_else(|| json!({})) }))?)),
            "select" => Ok(text(self.ctl("select", a.clone())?)),
            "insert_text" => Ok(text(self.ctl("insert_text", a.clone())?)),
            "press_key" => Ok(text(self.ctl("key", a.clone())?)),
            "format_text" => Ok(text(self.ctl("format", a.clone())?)),
            "format_paragraph" => Ok(text(self.ctl("paragraph", a.clone())?)),
            "find" => Ok(text(self.ctl("find", a.clone())?)),
            "proofread" => Ok(text(self.ctl("proofread", a.clone())?)),
            "replace" => Ok(text(self.ctl("replace", a.clone())?)),
            "open_document" => {
                let mut p = a.clone();
                if let Some(path) = str_arg("path") {
                    p["path"] = json!(std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?.display().to_string());
                }
                Ok(text(self.ctl("open", p)?))
            }
            "new_document" => Ok(text(self.ctl("new", a.clone())?)),
            "save_document" => Ok(text(self.ctl("save", abs_path(a))?)),
            "export_document" => Ok(text(self.ctl("export", abs_path(a))?)),
            "insert_image" => Ok(text(self.ctl("insert_image", abs_path(a))?)),
            "set_title" => Ok(text(self.ctl("set_title", a.clone())?)),
            "list_comments" => Ok(text(self.ctl("comments", json!({}))?)),
            "comment" => Ok(text(self.ctl("comment", a.clone())?)),
            "list_suggestions" => Ok(text(self.ctl("suggestions", json!({}))?)),
            "resolve_suggestion" => Ok(text(self.ctl("resolve_suggestion", a.clone())?)),
            "page_setup" => Ok(text(self.ctl("page_setup", a.clone())?)),
            "set_preference" => Ok(text(self.ctl("set_pref", a.clone())?)),
            "screenshot" if self.target.as_ref().is_some_and(|t| t.ui.is_none()) || self.ensure().is_ok_and(|_| self.target.as_ref().is_some_and(|t| t.ui.is_none())) => {
                // A window someone opened has no inspector: Quire draws the frame itself.
                let r = self.ctl("screenshot", json!({}))?;
                let data = r.get("png_base64").and_then(Value::as_str).ok_or("no image")?.to_owned();
                Ok(vec![json!({ "type": "image", "data": data, "mimeType": "image/png" })])
            }
            "screenshot" => {
                let path = std::env::temp_dir().join(format!("quire-shot-{}-{}.png", std::process::id(), self.next_id));
                let mut p = json!({ "path": path.display().to_string() });
                if let Some(r) = a.get("rect") {
                    p["rect"] = r.clone();
                }
                self.ui("wait", json!({ "idle": true, "timeout": 2.0 })).ok();
                self.ui("snap", p)?;
                let bytes = std::fs::read(&path).map_err(|e| format!("screenshot: {e}"))?;
                let _ = std::fs::remove_file(&path);
                Ok(vec![json!({ "type": "image", "data": base64(&bytes), "mimeType": "image/png" })])
            }
            "ui_tree" => {
                let r = self.ui("tree", json!({}))?;
                let root = r.get("tree").and_then(|t| t.get("accessibility")).cloned().unwrap_or(Value::Null);
                let mut lines = Vec::new();
                outline(&root, 0, &mut lines);
                let out = match str_arg("filter") {
                    Some(f) if !f.is_empty() => filter_outline(&lines, &f.to_lowercase()),
                    _ => lines.iter().map(|(_, l)| l.clone()).collect(),
                };
                Ok(text(json!(out.join("\n"))))
            }
            "ui_click" => {
                // A collapsed menu row with a submenu (or a menu bar title) opens as a person's
                // click opens it.
                if a.get("x").is_none() && a.get("button").is_none() && a.get("count").is_none() {
                    let (node, rev) = self.find_node(a)?;
                    let has = |f: &str, v: &str| node.get(f).and_then(Value::as_array).is_some_and(|l| l.iter().any(|x| x == v));
                    if has("states", "collapsed") && has("actions", "expand") && node.get("key").is_some() {
                        self.action(&node, rev, "expand")?;
                        return Ok(text(json!(format!("opened {}", node.get("name").and_then(Value::as_str).unwrap_or("menu")))));
                    }
                }
                let (x, y) = self.point(a)?;
                let count = a.get("count").and_then(Value::as_u64).unwrap_or(1);
                let right = str_arg("button") == Some("right");
                let ty = match (right, count) {
                    (true, _) => "secondary-click",
                    (_, 2) => "double-click",
                    (_, 3) => "triple-click",
                    _ => "click",
                };
                self.ui("input", json!({ "events": [{ "type": ty, "x": x, "y": y }] }))?;
                Ok(text(json!(format!("clicked at ({x:.0}, {y:.0})"))))
            }
            "ui_action" => {
                let act = str_arg("action").ok_or("action is required")?;
                let (node, rev) = self.find_node(a)?;
                Ok(text(self.action(&node, rev, act)?))
            }
            "ui_type" => {
                let t = str_arg("text").ok_or("text is required")?;
                self.ui("input", json!({ "events": [{ "type": "type", "text": t }] }))?;
                Ok(text(json!("typed")))
            }
            "ui_key" => {
                let ev = key_event(str_arg("key").ok_or("key is required")?)?;
                let n = a.get("repeat").and_then(Value::as_u64).unwrap_or(1).clamp(1, 200);
                let events: Vec<Value> = (0..n).map(|_| ev.clone()).collect();
                self.ui("input", json!({ "events": events }))?;
                Ok(text(json!("pressed")))
            }
            "ui_scroll" => {
                let (x, y) = (a.get("x").and_then(Value::as_f64).unwrap_or(640.0), a.get("y").and_then(Value::as_f64).unwrap_or(500.0));
                let (dx, dy) = (a.get("dx").and_then(Value::as_f64).unwrap_or(0.0), a.get("dy").and_then(Value::as_f64).unwrap_or(0.0));
                self.ui("input", json!({ "events": [{ "type": "wheel", "x": x, "y": y, "dx": -dx, "dy": -dy, "precise": true }] }))?;
                Ok(text(json!("scrolled")))
            }
            "ui_drag" => {
                let pt = |k: &str| -> Result<(f64, f64), String> {
                    let v = a.get(k).and_then(Value::as_array).ok_or(format!("{k} is [x, y]"))?;
                    Ok((v.first().and_then(Value::as_f64).unwrap_or(0.0), v.get(1).and_then(Value::as_f64).unwrap_or(0.0)))
                };
                let ((x0, y0), (x1, y1)) = (pt("from")?, pt("to")?);
                self.ui("input", json!({ "events": [{ "type": "drag", "x": x0, "y": y0, "to": format!("{x1},{y1}"), "dur": 0.3 }], "paced": true }))
                    .or_else(|_| {
                        self.ui(
                            "input",
                            json!({ "paced": true, "events": [
                                { "t": 0.0, "type": "down", "x": x0, "y": y0 },
                                { "t": 0.05, "type": "move", "x": (x0 * 2.0 + x1) / 3.0, "y": (y0 * 2.0 + y1) / 3.0 },
                                { "t": 0.1, "type": "move", "x": (x0 + x1 * 2.0) / 3.0, "y": (y0 + y1 * 2.0) / 3.0 },
                                { "t": 0.15, "type": "move", "x": x1, "y": y1 },
                                { "t": 0.2, "type": "up", "x": x1, "y": y1 },
                            ]}),
                        )
                    })?;
                Ok(text(json!("dragged")))
            }
            "ui_hover" => {
                let (x, y) = (a.get("x").and_then(Value::as_f64).unwrap_or(0.0), a.get("y").and_then(Value::as_f64).unwrap_or(0.0));
                self.ui("input", json!({ "events": [{ "type": "move", "x": x, "y": y }] }))?;
                Ok(text(json!("moved")))
            }
            "ui_focus" => {
                let k = str_arg("key").ok_or("key is required")?;
                self.ui("input", json!({ "events": [{ "focus_key": k }] }))?;
                Ok(text(json!("focused")))
            }
            "ui_input" => Ok(text(self.ui("input", json!({ "events": a.get("events").cloned().unwrap_or_else(|| json!([])), "paced": true }))?)),
            "ui_wait" => {
                let mut p = json!({ "timeout": a.get("timeout").and_then(Value::as_f64).unwrap_or(5.0) });
                match str_arg("text") {
                    Some(t) => p["text"] = json!(t),
                    None => p["idle"] = json!(true),
                }
                Ok(text(self.ui("wait", p)?))
            }
            _ => Err(format!("unknown tool {name}")),
        }
    }

    /// Where to click: an element's centre (by key or name, from the tree) or x/y.
    fn point(&mut self, a: &Value) -> Result<(f64, f64), String> {
        if let (Some(x), Some(y)) = (a.get("x").and_then(Value::as_f64), a.get("y").and_then(Value::as_f64)) {
            return Ok((x, y));
        }
        let (n, _) = self.find_node(a)?;
        let b = n.get("bounds").and_then(Value::as_array).ok_or("element has no bounds")?;
        let f = |i: usize| b.get(i).and_then(Value::as_f64).unwrap_or(0.0);
        Ok((f(0) + f(2) / 2.0, f(1) + f(3) / 2.0))
    }

    /// The element named by `key`, or by `name` (and `role`), with the tree's revision.
    fn find_node(&mut self, a: &Value) -> Result<(Value, u64), String> {
        let key = a.get("key").and_then(Value::as_str);
        let name = a.get("name").and_then(Value::as_str);
        if key.is_none() && name.is_none() {
            return Err("pass key, name, or x and y".into());
        }
        let r = self.ui("tree", json!({}))?;
        let revision = r.get("revision").and_then(Value::as_u64).unwrap_or(0);
        let root = r.get("tree").and_then(|t| t.get("accessibility")).cloned().unwrap_or(Value::Null);
        let mut nodes = Vec::new();
        flatten(&root, &mut nodes);
        let role = a.get("role").and_then(Value::as_str);
        // The last match is the topmost: open menus, popups and dialogs come after the window.
        let hit = |exact: bool| {
            nodes.iter().rev().find(|n| {
                if let Some(k) = key {
                    return n.get("key").and_then(Value::as_str) == Some(k);
                }
                if role.is_some_and(|r| n.get("role").and_then(Value::as_str) != Some(r)) {
                    return false;
                }
                let nm = n.get("name").and_then(Value::as_str).unwrap_or_default();
                let want = name.unwrap_or_default();
                if exact { nm.eq_ignore_ascii_case(want) } else { nm.to_lowercase().contains(&want.to_lowercase()) }
            })
        };
        let n = hit(true).or_else(|| hit(false)).ok_or_else(|| format!("nothing on screen is {} (see ui_tree)", key.map_or_else(|| format!("named {:?}", name.unwrap_or_default()), |k| format!("keyed {k:?}"))))?;
        Ok(((*n).clone(), revision))
    }

    /// A semantic accessibility action on an element that has a key.
    fn action(&mut self, node: &Value, revision: u64, action: &str) -> Result<Value, String> {
        let key = node.get("key").and_then(Value::as_str).ok_or("that element has no key to act on; use ui_click")?;
        self.ui("action", json!({ "revision": revision, "key": key, "action": action }))
    }
}

fn abs_path(a: &Value) -> Value {
    let mut p = a.clone();
    if let Some(path) = a.get("path").and_then(Value::as_str) {
        let pb = PathBuf::from(path);
        let abs = if pb.is_absolute() { pb } else { std::env::current_dir().map(|d| d.join(&pb)).unwrap_or(pb) };
        p["path"] = json!(abs.display().to_string());
    }
    p
}

/// Running instances, newest first: (pid, ctl socket).
fn instances() -> Vec<(u32, PathBuf)> {
    let mut v: Vec<(u32, PathBuf, std::time::SystemTime)> = std::fs::read_dir(agent::socket_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "ctl" {
                return None;
            }
            let pid: u32 = p.file_stem()?.to_str()?.parse().ok()?;
            let t = e.metadata().and_then(|m| m.modified()).ok()?;
            alive(pid).then_some((pid, p, t))
        })
        .collect();
    v.sort_by(|a, b| b.2.cmp(&a.2));
    v.into_iter().map(|(a, b, _)| (a, b)).collect()
}

fn flatten<'a>(n: &'a Value, out: &mut Vec<&'a Value>) {
    if n.is_object() {
        out.push(n);
    }
    for c in n.get("children").and_then(Value::as_array).into_iter().flatten() {
        flatten(c, out);
    }
}

/// One line per meaningful element (named, keyed, actionable or valued), indented by depth.
fn outline(n: &Value, depth: usize, out: &mut Vec<(usize, String)>) {
    let role = n.get("role").and_then(Value::as_str).unwrap_or("");
    let name = n.get("name").and_then(Value::as_str);
    let key = n.get("key").and_then(Value::as_str);
    let value = n.get("value").and_then(Value::as_str);
    let actions = n.get("actions").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    let shown = name.is_some() || key.is_some() || value.is_some() || actions;
    let d = if shown {
        let mut l = format!("{}{role}", "  ".repeat(depth));
        if let Some(nm) = name {
            l.push_str(&format!(" {nm:?}"));
        }
        if let Some(k) = key {
            l.push_str(&format!(" key={k}"));
        }
        if let Some(b) = n.get("bounds").and_then(Value::as_array) {
            let f: Vec<String> = b.iter().map(|v| format!("{:.0}", v.as_f64().unwrap_or(0.0))).collect();
            l.push_str(&format!(" ({})", f.join(",")));
        }
        if let Some(st) = n.get("states").and_then(Value::as_array).filter(|s| !s.is_empty()) {
            let st: Vec<&str> = st.iter().filter_map(Value::as_str).collect();
            l.push_str(&format!(" [{}]", st.join(" ")));
        }
        if let Some(acts) = n.get("actions").and_then(Value::as_array) {
            let extra: Vec<&str> = acts.iter().filter_map(Value::as_str).filter(|a| !matches!(*a, "click" | "focus")).collect();
            if !extra.is_empty() {
                l.push_str(&format!(" actions={}", extra.join(",")));
            }
        }
        if let Some(v) = value {
            let v: String = v.chars().take(120).collect();
            l.push_str(&format!(" value={v:?}"));
        }
        out.push((depth, l));
        depth + 1
    } else {
        depth
    };
    for c in n.get("children").and_then(Value::as_array).into_iter().flatten() {
        outline(c, d, out);
    }
}

/// Lines containing `f`, with the lines of their ancestors.
fn filter_outline(lines: &[(usize, String)], f: &str) -> Vec<String> {
    let mut keep = vec![false; lines.len()];
    for (i, (d, l)) in lines.iter().enumerate() {
        if l.to_lowercase().contains(f) {
            keep[i] = true;
            let mut want = *d;
            for j in (0..i).rev() {
                if want == 0 {
                    break;
                }
                if lines[j].0 < want {
                    keep[j] = true;
                    want = lines[j].0;
                }
            }
        }
    }
    lines.iter().zip(keep).filter(|(_, k)| *k).map(|((_, l), _)| l.clone()).collect()
}

/// `"ctrl+shift+s"` → a Rune script key event.
fn key_event(chord: &str) -> Result<Value, String> {
    let parts: Vec<&str> = chord.split('+').collect();
    let (last, mods) = if chord.ends_with("++") { ("+", &parts[..parts.len() - 2]) } else { (parts[parts.len() - 1], &parts[..parts.len() - 1]) };
    let mut ev = Map::new();
    ev.insert("type".into(), json!("key"));
    for m in mods {
        let flag = match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "mod" => "cmd",
            "shift" => "shift",
            "alt" | "option" => "alt",
            "super" | "meta" | "logo" => "logo",
            x => return Err(format!("unknown modifier {x:?}")),
        };
        ev.insert(flag.into(), json!(true));
    }
    let name = match last.to_ascii_lowercase().as_str() {
        "enter" | "return" => "Enter".to_owned(),
        "esc" | "escape" => "Escape".to_owned(),
        "backspace" => "Backspace".to_owned(),
        "delete" | "del" => "Delete".to_owned(),
        "tab" => "Tab".to_owned(),
        "space" => " ".to_owned(),
        "left" => "ArrowLeft".to_owned(),
        "right" => "ArrowRight".to_owned(),
        "up" => "ArrowUp".to_owned(),
        "down" => "ArrowDown".to_owned(),
        "home" => "Home".to_owned(),
        "end" => "End".to_owned(),
        "pageup" => "PageUp".to_owned(),
        "pagedown" => "PageDown".to_owned(),
        _ if last.chars().count() == 1 => last.to_lowercase(),
        _ => last.to_owned(),
    };
    ev.insert("name".into(), json!(name));
    Ok(Value::Object(ev))
}

pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn chords_become_script_keys() {
        assert_eq!(key_event("ctrl+shift+s").unwrap(), json!({ "type": "key", "cmd": true, "shift": true, "name": "s" }));
        assert_eq!(key_event("Enter").unwrap(), json!({ "type": "key", "name": "Enter" }));
        assert!(key_event("hyper+x").is_err());
    }

    #[test]
    fn filter_keeps_ancestors() {
        let lines = vec![(0, "window".to_owned()), (1, "menu \"File\"".to_owned()), (2, "item \"Save\"".to_owned()), (1, "button \"Bold\"".to_owned())];
        assert_eq!(filter_outline(&lines, "save"), vec!["window", "menu \"File\"", "item \"Save\""]);
    }
}
