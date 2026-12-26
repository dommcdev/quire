//! Quire: a fast, minimal word processor in the spirit of Google Docs, for DOCX and ODT files.
//!
//! `quire [FILE]` opens a document. Headless: `quire --snap out.png [--scene NAME] [-- FILE]`.

mod agent;
mod agent_cmds;
mod canvas;
mod chrome;
mod cmd;
mod comments;
mod history;
mod icons;
mod keys;
mod mcp;
mod prefs;
mod proof;
mod state;
mod theme;

use std::path::PathBuf;
use std::time::Duration;

use rune::{App as RuneApp, AppSpec, CloseResponse, Cx, El, ImageCache, Tx, WakeKey, Waker, col, row};

use state::{AfterSave, App, Dialog};

const BLINK: WakeKey = WakeKey::new(1);
const AUTOSAVE: WakeKey = WakeKey::new(2);
const AUTOSAVE_SECS: f64 = 30.0;

fn view(s: &App, cx: &mut Cx<App>) -> El {
    theme::set_dark(s.prefs.dark_mode);
    theme::set_dark_pages(s.prefs.dark_mode && s.prefs.dark_pages);
    if s.dialog == Some(Dialog::VersionHistory) {
        return rune_kit::root(chrome::versions(s, cx.window_size()), chrome::toast(s));
    }
    let k = theme::kit(s.prefs.dark_mode);
    chrome::sync_open_subs(s);
    let mut layer = Vec::new();
    let header = s.show_chrome.then(|| chrome::header(s, &k, &mut layer));
    let toolbar = chrome::toolbar(s, &k, &mut layer);
    // Overlays on the document: find bar (top right), word count (bottom left), outline button.
    let [_, vh, vw] = s.scroll.get();
    let ruler_h = if s.prefs.show_ruler { 21.0 } else { 0.0 };
    let mut overlays: Vec<El> = Vec::new();
    if let Some(f) = chrome::find_bar(s) {
        overlays.push(f.absolute((vw - 480.0).max(8.0), ruler_h + 8.0));
    }
    if let Some(c) = chrome::word_chip(s) {
        overlays.push(c.absolute(16.0, ruler_h + vh - 52.0));
    }
    if !s.prefs.show_outline {
        overlays.push(chrome::outline_button().absolute(12.0, ruler_h + 12.0));
    }
    let doc_column = col()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .h_full()
        .children(s.prefs.show_ruler.then(|| chrome::ruler(s)))
        .child(canvas::document(s, cx))
        .children(overlays)
        .on_secondary_press(|s: &mut App, p: rune::PointerPress, _tx: &mut Tx| {
            s.menu = None;
            s.dropdown = None;
            if s.ctx_menu.is_none() {
                s.ctx_menu = Some(p);
            }
        })
        .on_wheel(|s: &mut App, ev: rune::WheelEvent, tx: &mut Tx| {
            if !ev.mods.cmd || ev.dy == 0.0 {
                return false;
            }
            cmd::run(s, if ev.dy > 0.0 { cmd::Cmd::ZoomIn } else { cmd::Cmd::ZoomOut }, tx);
            true
        });
    // The menu wraps its trigger: the wrapper takes the column's place in the row.
    let doc_column = chrome::context_menu(s, &k, &mut layer, doc_column).grow(1.0).min_w(0.0).min_h(0.0).h_full();
    let body = row()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .children(s.prefs.show_outline.then(|| chrome::outline(s)))
        .child(doc_column);
    let root = col()
        .w_full()
        .h_full()
        .fill(theme::bg())
        .children(header)
        .child(toolbar)
        .child(row().w_full().h(1.0).fill(theme::border()))
        .child(body)
        .on_paste_content(|s: &mut App, c: &rune::ClipboardContent, tx: &mut Tx| cmd::paste(s, c, tx))
        .on_drop_files(|s: &mut App, paths: &[PathBuf], tx: &mut Tx| {
            for p in paths {
                let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "emf" | "wmf") {
                    cmd::insert_image_file(s, p, tx);
                } else {
                    cmd::open_file(s, p, tx);
                    break;
                }
            }
        });
    if let Some(d) = chrome::dialog(s) {
        layer.push(d);
    }
    if let Some(t) = chrome::toast(s) {
        layer.push(t);
    }
    rune_kit::root(root, layer)
}

fn setup(s: &mut App, waker: Waker) {
    s.register_embedded_fonts();
    s.images = Some(ImageCache::new(waker.clone()));
    s.waker = Some(waker);
    s.preload_images();
}

fn poll_images(s: &mut App) -> bool {
    let mut changed = s.load_wanted_media();
    if !s.want_adjusted.borrow().is_empty() {
        s.make_adjusted();
    }
    changed |= s.collect_rasters();
    let ready = s.decoded.values().filter(|i| i.size().is_some()).count();
    if ready != s.images_ready {
        s.images_ready = ready;
        changed = true;
    }
    changed
}

fn poll(s: &mut App, t: f64, tx: &mut Tx) -> bool {
    let prev = s.now;
    s.now = t;
    let mut changed = agent::drain(s, tx);
    // Spelling marks appear once the dictionaries are in; grammar as paragraphs come back.
    changed |= proof::collect();
    if proof::spell_ready() != s.spell_shown {
        s.spell_shown = proof::spell_ready();
        changed = true;
    }
    let title = format!("{}{} – Quire", if s.ed.is_dirty() { "• " } else { "" }, s.display_name());
    if title != s.shown_title {
        tx.set_title(title.clone());
        s.shown_title = title;
    }
    // Finish deferred layout of large documents right after the first frame paints.
    if !s.layout.complete {
        if s.layout_deferred {
            s.layout_deferred = false;
            tx.wake_after(Duration::from_millis(1));
        } else {
            s.relayout();
            changed = true;
        }
    }
    // Decoded images arrive asynchronously; off-screen pages load on demand when scrolled in.
    changed |= poll_images(s);
    if s.dialog != Some(Dialog::VersionHistory) {
        s.version_preview = None;
    } else if let Some(p) = &mut s.version_preview {
        if !p.view.layout.complete {
            p.view.relayout();
            changed = true;
        }
        changed |= poll_images(&mut p.view);
    }
    if (s.dialog == Some(Dialog::FindReplace) || s.find_bar) && (s.find.query.text != s.find.searched || s.find.match_case != s.find.searched_case || s.find.regex != s.find.searched_regex) {
        s.run_find();
        changed = true;
    }
    // Caret blink: redraw at each phase change, stop after ten idle seconds.
    let since = t - s.blink_epoch;
    if since < 10.0 && s.ed.sel.is_collapsed() {
        let phase = (since / 0.53).floor();
        let prev_phase = ((prev - s.blink_epoch) / 0.53).floor();
        if phase != prev_phase {
            changed = true;
        }
        tx.wake_at_key(BLINK, s.blink_epoch + (phase + 1.0) * 0.53);
    } else if since >= 10.0 && prev - s.blink_epoch < 10.0 {
        changed = true;
    }
    // Periodic background autosave for crash recovery when dirty.
    if s.ed.is_dirty() && s.ed.version != s.autosave_version {
        let elapsed = t - s.last_autosave;
        if elapsed >= AUTOSAVE_SECS {
            let doc = s.ed.doc.clone();
            let path = s.path.clone();
            s.last_autosave = t;
            s.autosave_version = s.ed.version;
            std::thread::spawn(move || {
                if let Ok(bytes) = quire_formats::save(&doc, quire_formats::SaveFormat::Docx) {
                    history::save_recovery(path.as_deref(), &bytes);
                }
            });
        } else {
            tx.wake_at_key(AUTOSAVE, s.last_autosave + AUTOSAVE_SECS);
        }
    }
    if let Some((_, until)) = &s.toast {
        if t > *until {
            s.toast = None;
            changed = true;
        } else {
            tx.wake_after(Duration::from_secs_f64((until - t).max(0.05)));
        }
    }
    changed
}

/// The document to open: the argument after `--`, else the first positional argument that
/// isn't a flag's value, with a document extension.
fn document_arg(args: Vec<String>) -> Option<PathBuf> {
    const DOC_EXT: &[&str] = &["docx", "docm", "dotx", "odt", "ott", "doc", "rtf", "txt", "md", "markdown", "html", "htm"];
    let is_doc = |a: &str| {
        let p = std::path::Path::new(a);
        p.extension().is_some_and(|e| DOC_EXT.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
    };
    if let Some(i) = args.iter().position(|a| a == "--") {
        return args.get(i + 1).map(PathBuf::from);
    }
    let mut prev_flag = false;
    for a in &args {
        if a.starts_with('-') {
            prev_flag = !a.contains('=');
            continue;
        }
        if !prev_flag && is_doc(a) {
            return Some(PathBuf::from(a));
        }
        prev_flag = false;
    }
    args.iter().find(|a| is_doc(a) && std::path::Path::new(a).is_file()).map(PathBuf::from)
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        std::process::exit(mcp::main(std::env::args().skip(2).collect()));
    }
    proof::install_bundled_dictionary();
    agent::prepare_ui_socket();
    let file = document_arg(std::env::args().skip(1).collect());
    let init_state = move || {
        let mut prefs = prefs::Prefs::load();
        let mut err = None;
        let mut s = if let Some(path) = &file {
            // Overlap fontconfig/Engine initialization with reading & parsing the document.
            let (engine, opened) = std::thread::scope(|sc| {
                let eng = sc.spawn(quire_layout::Engine::new);
                let res = std::fs::read(path)
                    .map_err(|e| format!("Couldn't read {}: {e}", path.display()))
                    .and_then(|bytes| quire_formats::open(&bytes, &path.to_string_lossy()).map_err(|e| format!("Couldn't open {}: {e}", path.display())));
                (eng.join().expect("engine init"), res)
            });
            match opened {
                Ok(doc) => {
                    prefs.add_recent(path);
                    prefs.save();
                    App::with_document_and_engine(doc, Some(path.clone()), engine)
                }
                Err(e) => {
                    err = Some(e);
                    App::with_document_and_engine(quire_model::Document::default(), None, engine)
                }
            }
        } else {
            App::default()
        };
        s.prefs = prefs;
        theme::set_dark(s.prefs.dark_mode);
        if let Some(e) = err {
            s.dialog = Some(Dialog::Error(e));
        } else if std::env::var_os("QUIRE_AGENT_LAUNCHED").is_some() {
            // A window an agent opened doesn't stop to offer crash recovery.
        } else if let Some(rec) = history::find_recovery(s.path.as_deref()) {
            s.recovery_prompt = Some(rec);
            s.dialog = Some(Dialog::Recover);
        }
        s
    };
    let spec = AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(keys::on_key),
        min_size: Some((640.0, 480.0)),
        scenes: &[
            ("find", |s| s.dialog = Some(Dialog::FindReplace)),
            ("menu", |s| s.menu = Some("m-format".into())),
            ("style", |s| s.dropdown = Some("dd-style")),
            ("outline-off", |s| s.prefs.show_outline = false),
            ("header", |s| {
                cmd::edit_header_footer(s, quire_model::HfKind::Header);
                s.relayout();
            }),
            ("dark", |s| {
                s.prefs.dark_mode = true;
                theme::set_dark(true);
            }),
            ("dark-pages", |s| {
                s.prefs.dark_mode = true;
                s.prefs.dark_pages = true;
                theme::set_dark(true);
            }),
            ("shape", |s| {
                for path in s.ed.doc.para_paths(quire_model::Story::Body) {
                    if let Some(p) = s.ed.doc.para(quire_model::Story::Body, &path) {
                        for ((off, _), obj) in p.text.match_indices(quire_model::OBJ).zip(p.objects.iter()) {
                            if matches!(obj, quire_model::Inline::Shape(_)) {
                                s.ed.select_object(&quire_model::Pos::new(quire_model::Story::Body, path, off));
                                return;
                            }
                        }
                    }
                }
            }),
            ("shape-edit", |s| {
                for path in s.ed.doc.para_paths(quire_model::Story::Body) {
                    if let Some(p) = s.ed.doc.para(quire_model::Story::Body, &path) {
                        for ((off, _), obj) in p.text.match_indices(quire_model::OBJ).zip(p.objects.iter()) {
                            if let quire_model::Inline::Shape(d) = obj {
                                let pos = quire_model::Pos::new(quire_model::Story::Body, path, off);
                                let existing = d.parts.first().map(|part| {
                                    part.text.iter().filter_map(|b| b.as_para().map(|p| p.plain_text())).collect::<Vec<_>>().join("\n")
                                }).unwrap_or_default();
                                s.ed.select_object(&pos);
                                s.shape_text = rune::TextEdit::new(existing);
                                s.shape_target = Some((pos, 0));
                                s.inline_shape_edit = true;
                                return;
                            }
                        }
                    }
                }
            }),
            ("print", |s| {
                s.dialog = Some(Dialog::Print);
            }),
        ],
        ..AppSpec::new("Quire", (1280.0, 860.0), App::default, view)
    };
    let app = RuneApp::new_with(spec, init_state);
    let handle = app.handle();
    let wake: agent::Wake = std::sync::Arc::new(move || handle.wake());
    agent::start(wake.clone());
    proof::start(wake);
    // Rune draws the letters of equations in a maths font of its own choice, unless told: ours, as in PDFs.
    let maths = quire_model::fonts::SUBSTITUTES.iter().find(|(name, _)| *name == "cambria math").map_or(&[][..], |(_, fonts)| fonts);
    app.script_fallback(*b"Zmth", format!("Cambria Math, {}", maths.join(", ")))
        .on_ime(keys::on_ime)
        .on_close_request(|s: &mut App, _tx: &mut Tx| {
            if s.ed.is_dirty() {
                s.dialog = Some(Dialog::Unsaved(AfterSave::Quit));
                CloseResponse::Defer
            } else {
                history::clear_recovery(s.path.as_deref());
                CloseResponse::Close
            }
        })
        .on_open_files(|s: &mut App, paths: &[PathBuf], tx: &mut Tx| {
            if let Some(p) = paths.first() {
                cmd::open_file(s, p, tx);
            }
        })
        .run();
}
