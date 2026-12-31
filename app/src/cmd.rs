//! Commands: everything menus, the toolbar and shortcuts do goes through `run`.

use std::path::PathBuf;
use std::sync::Arc;

use quire_formats::docx::CLIP_TYPE;
use quire_model::numbering::ListKind;
use quire_model::*;
use rune::{ClipboardContent, FileDialogOptions, TextEdit, Tx};

use crate::state::{AfterSave, App, Dialog, DOC_SCROLL};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    New,
    NewWindow,
    Open,
    Save,
    SaveAs,
    Download(&'static str),
    PageSetup,
    Print,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PastePlain,
    SelectAll,
    SelectMatching,
    Delete,
    Find,
    FindReplace,
    Zoom(f32),
    ZoomIn,
    ZoomOut,
    ZoomFit,
    ToggleOutline,
    ToggleRuler,
    InsertImage,
    InsertTable(usize, usize),
    InsertHr,
    PageBreak,
    ColumnBreak,
    ToggleHyphenation,
    SectionBreak(bool),
    Footnote,
    Endnote,
    Header,
    Footer,
    PageNumbers(bool),
    PageXofY(bool),
    InsertPageCount,
    Link,
    InsertDate,
    InsertTime,
    InsertToc(bool),
    UpdateToc,
    Bold,
    Italic,
    Underline,
    Strike,
    SmallCaps,
    Superscript,
    Subscript,
    SizeUp,
    SizeDown,
    Size(f32),
    Font(String),
    Color(Option<Rgb>),
    Highlight(Option<Rgb>),
    Style(&'static str),
    /// Update a paragraph style definition to match the caret's current formatting.
    UpdateStyle(&'static str),
    Align(Align),
    LineSpacing(f32),
    ToggleSpaceBefore,
    ToggleSpaceAfter,
    List(ListKind),
    Indent(bool),
    ClearFormatting,
    Case(u8),
    WordCount,
    RowAbove,
    RowBelow,
    MoveRowUp,
    MoveRowDown,
    ColLeft,
    ColRight,
    DeleteRow,
    DeleteCol,
    DeleteTable,
    /// Repeat the rows down to the caret's on every page (or stop, if it already is one).
    PinHeaderRows,
    DistributeColumns,
    DistributeRows,
    /// Sort the table's body rows by the caret's column, A→Z (true) or Z→A.
    SortTable(bool),
    Shortcuts,
    ToggleSpelling,
    CompareDocuments,
    Columns(u16),
    ToggleColumnSep,
    ColumnsOptions,
    LineNumbers(Option<LineNumberRestart>),
    /// Replace the misspelled word at the caret.
    Correct(String),
    /// The selected image's text wrapping: in line, wrap text, break text, behind, in front.
    ImageWrap(u8),
    /// The selected shape/chart's text wrapping: 0 in line, 1 wrap, 2 break, 3 behind, 4 in front.
    ShapeWrap(u8),
    /// Recolor the selected shape's primary fill (None = transparent).
    ShapeFill(Option<Rgb>),
    /// Edit the selected shape's text or chart data.
    ShapeEdit,
    /// Delete the selected shape/chart.
    ShapeDelete,
    ImageResetSize,
    TableProperties,
    BordersShading,
    Watermark,
    HeaderFooterOptions,
    VersionHistory,
    /// Insert an equation, or edit the one beside the caret or selected.
    Equation,
    InsertTextBox,
    InsertShape,
    InsertChart,
    /// Bring back a saved version (replacing the document, unsaved) or open it as a copy.
    RestoreVersion(usize),
    OpenVersion(usize),
    /// Restart the caret's numbered list at 1 from its item, or join it to the list before.
    RestartNumbering,
    ContinueNumbering,
    /// Insert > Bookmark at the selection.
    Bookmark,
    RemoveBookmark(String),
    /// Link the selection to a bookmark, or to the heading at a top-level body index (giving it
    /// a bookmark Word can follow).
    LinkBookmark(String),
    LinkHeading(u32),
    /// Start or finish cropping the selected image.
    ImageCrop,
    ImageResetCrop,
    ImageOptions,
    AltText,
    OpenRecent(usize),
    Details,
    ToggleNonPrinting,
    ToggleWordCountChip,
    ToggleChrome,
    TogglePageless,
    ToggleDarkMode,
    Preferences,
    SpecialChars,
    CustomSpacing,
    FirstPageHeader,
    ListPreset(ListKind, u8),
    MergeCells,
    UnmergeCells,
    CellColor(Option<Rgb>),
    Orientation(bool),
    DropCap(Option<DropCap>),
    PaintFormat,
    AddComment,
    /// Editing (false) or suggesting (true).
    Suggesting(bool),
    /// Accept (true) or reject every suggestion.
    ResolveAll(bool),
    RemoveHeaderFooter,
    ToggleComments,
    About,
    Quit,
    Escape,
    /// Dark mode draws the pages dark too (on screen only).
    ToggleDarkPages,
    /// View > Theme: light (0), dark (1), dark with dark pages (2).
    Theme(u8),
    ToggleFullScreen,
    /// Insert > Emoji (the special characters dialog on its emoji tabs).
    Emoji,
    /// Insert > Page numbers > More options (start at, show on first page).
    PageNumberOptions,
    ToggleKeepWithNext,
    ToggleKeepLines,
    /// "Prevent single lines" (widow and orphan control).
    ToggleWidowControl,
    /// "Add page break before".
    TogglePageBreakBefore,
    /// Copy the caret's formatting (Ctrl+Alt+C) and paste it onto the selection (Ctrl+Alt+V).
    CopyFormat,
    PasteFormat,
    /// Split the caret's cell into two columns.
    SplitCell,
    /// Replace the selected image with a picture from a file, keeping its width.
    ReplaceImage,
    /// Tools > Spelling and grammar check: step through misspellings.
    SpellingCheck,
    /// File > Make a copy: save a copy elsewhere, keeping this document open.
    MakeCopy,
    /// File > Rename: edit the title.
    Rename,
    /// Apply the grammar issue at the caret's n-th fix.
    GrammarFix(usize),
    /// Stop showing the grammar issue at the caret (this session).
    IgnoreGrammar,
    /// Tools > Spelling and grammar > Show grammar suggestions.
    ToggleGrammar,
    /// The font menu's More fonts: every installed family, searchable.
    MoreFonts,
}

/// Runs a command; returns whether it changed visible state.
pub fn run(s: &mut App, cmd: Cmd, tx: &mut Tx) {
    s.menu = None;
    s.dropdown = None;
    s.ctx_menu = None;
    s.open_subs.clear();
    // The keyboard goes back to the document (a menu or button had it); commands that open a
    // field focus it themselves below.
    if tx.focused().is_some() {
        tx.blur();
    }
    s.ed.now = s.now;
    refresh_suggest_date(s);
    let before = s.ed.version;
    match cmd {
        Cmd::New => {
            if s.ed.is_dirty() {
                s.dialog = Some(Dialog::Unsaved(AfterSave::New));
                return;
            }
            new_document(s, tx);
        }
        Cmd::NewWindow => {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).spawn();
            }
        }
        Cmd::Open => {
            if s.ed.is_dirty() {
                s.dialog = Some(Dialog::Unsaved(AfterSave::Open));
                return;
            }
            open_dialog(tx);
        }
        Cmd::Save => save(s, tx),
        Cmd::SaveAs => save_as(s, tx, None),
        Cmd::Download("pdf") => {
            let mut opts = FileDialogOptions::new().filter("PDF", &["pdf"]);
            opts.file_name = Some(format!("{}.pdf", s.title.text.trim().replace(['/', '\\'], "-")));
            opts.directory = s.path.as_ref().and_then(|p| p.parent()).map(PathBuf::from);
            tx.save_file(opts, |s: &mut App, r, _tx| {
                if let Ok(Some(path)) = r {
                    match s.export_pdf(&path) {
                        Ok(()) => s.toast(format!("Exported {}", path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())),
                        Err(e) => s.dialog = Some(Dialog::Error(e)),
                    }
                }
            });
        }
        Cmd::Download(ext) => save_as(s, tx, Some(ext)),
        Cmd::Print => {
            let (printers, default) = list_printers();
            let dest = default.as_deref().and_then(|d| printers.iter().position(|p| p == d)).unwrap_or(0);
            let cur_pg = s.layout.caret(&s.ed.sel.focus, s.caret_page).map_or(0, |(p, _, _, _)| p as usize);
            s.print_dialog = crate::state::PrintDialog {
                printers,
                dest,
                pages: crate::state::PrintPages::All,
                range: TextEdit::new(format!("1-{}", s.layout.pages.len().max(1))),
                copies: TextEdit::new("1"),
                duplex: crate::state::PrintDuplex::OneSided,
                media: 0,
                preview_page: cur_pg.min(s.layout.pages.len().saturating_sub(1)),
            };
            s.dialog = Some(Dialog::Print);
        }
        Cmd::PageSetup => {
            let sect = s.ed.doc.final_section.clone();
            s.setup_fields = crate::chrome::margin_texts(&sect).map(TextEdit::new);
            s.setup_landscape = sect.landscape || sect.page_w > sect.page_h;
            s.setup_paper = crate::chrome::paper_of(&sect);
            s.setup_color = s.ed.doc.settings.page_color();
            s.setup_pageless = s.pageless;
            s.dialog = Some(Dialog::PageSetup);
        }
        Cmd::Undo => {
            s.ed.undo();
        }
        Cmd::Redo => {
            s.ed.redo();
        }
        Cmd::Copy => copy(s, tx),
        Cmd::Cut => {
            copy(s, tx);
            if !s.ed.sel.is_collapsed() {
                s.ed.backspace(false);
            }
        }
        Cmd::Paste => tx.read_clipboard(|s: &mut App, c: &ClipboardContent, tx: &mut Tx| paste(s, c, tx)),
        Cmd::PastePlain => {
            s.paste_plain_next = true;
            tx.read_clipboard(|s: &mut App, c: &ClipboardContent, tx: &mut Tx| paste(s, c, tx));
        }
        Cmd::SelectAll => s.ed.select_all(),
        Cmd::SelectMatching => {
            let count = s.ed.select_matching_text();
            s.toast(match count {
                0 => "Select some text first.".to_owned(),
                1 => "No other text has this formatting.".to_owned(),
                n => format!("{n} matching passages selected."),
            });
        }
        Cmd::Delete => s.ed.delete_forward(false),
        Cmd::Find | Cmd::FindReplace => {
            if !s.ed.sel.is_collapsed() {
                let t = s.ed.selected_text();
                if !t.contains('\n') {
                    s.find.query = TextEdit::new(t);
                }
            }
            if cmd == Cmd::Find {
                s.find_bar = true;
                s.run_find();
                tx.focus("find-bar-query", true);
            } else {
                s.find_bar = false;
                s.dialog = Some(Dialog::FindReplace);
                s.run_find();
                tx.focus("find-query", true);
            }
        }
        Cmd::Zoom(z) => s.set_zoom(z),
        Cmd::ZoomIn => s.set_zoom((s.zoom * 1.1).min(4.0)),
        Cmd::ZoomOut => s.set_zoom((s.zoom / 1.1).max(0.25)),
        Cmd::ZoomFit => {
            let z = s.fit_width_zoom();
            s.set_zoom(z);
        }
        Cmd::ToggleOutline => {
            s.prefs.show_outline = !s.prefs.show_outline;
            s.prefs.save();
        }
        Cmd::ToggleRuler => {
            s.prefs.show_ruler = !s.prefs.show_ruler;
            s.prefs.save();
        }
        Cmd::ToggleNonPrinting => {
            s.prefs.nonprinting = !s.prefs.nonprinting;
            s.prefs.save();
        }
        Cmd::ToggleWordCountChip => {
            s.prefs.word_count_chip = !s.prefs.word_count_chip;
            s.prefs.save();
        }
        Cmd::Preferences => {
            s.prefs_dialog = crate::state::PrefsDialog {
                tab: 0,
                author: TextEdit::new(s.prefs.author.clone()),
                smart_quotes: s.prefs.smart_quotes,
                auto_lists: s.prefs.auto_lists,
                auto_capitalize: s.prefs.auto_capitalize,
                auto_substitute: s.prefs.auto_substitute,
                spellcheck: s.prefs.spellcheck,
                grammar: s.prefs.grammar,
                word_count_chip: s.prefs.word_count_chip,
                subs: s.prefs.substitutions.clone(),
                new_from: TextEdit::new(""),
                new_to: TextEdit::new(""),
            };
            s.dialog = Some(Dialog::Preferences);
        }
        Cmd::ToggleChrome => s.show_chrome = !s.show_chrome,
        Cmd::TogglePageless => {
            s.pageless = !s.pageless;
            s.relayout();
        }
        Cmd::ToggleDarkMode => {
            s.prefs.dark_mode = !s.prefs.dark_mode;
            crate::theme::set_dark(s.prefs.dark_mode);
            s.prefs.save();
        }
        Cmd::OpenRecent(i) => {
            if let Some(p) = s.prefs.recent.get(i).cloned() {
                if s.ed.is_dirty() {
                    s.pending_open = Some(p);
                    s.dialog = Some(Dialog::Unsaved(AfterSave::OpenPath));
                    return;
                }
                if p.exists() {
                    open_file(s, &p, tx);
                } else {
                    s.prefs.recent.retain(|r| *r != p);
                    s.prefs.save();
                    s.toast(format!("{} no longer exists", p.display()));
                }
            }
        }
        Cmd::Details => s.dialog = Some(Dialog::Details),
        Cmd::AddComment => {
            if s.ed.sel.is_collapsed() {
                let p = s.ed.sel.focus.clone();
                s.ed.select_word(&p);
            }
            if s.ed.sel.is_collapsed() {
                s.toast("Select some text to comment on.");
            } else {
                let (a, b) = (s.ed.sel.start().clone(), s.ed.sel.end().clone());
                s.prefs.show_comments = true;
                s.active_comment = None;
                s.comment_draft = Some(crate::comments::Draft { kind: crate::comments::DraftKind::New(a, b), edit: TextEdit::new("") });
                tx.focus("comment-draft", true);
            }
        }
        Cmd::Suggesting(on) => {
            s.ed.suggesting = on.then(|| (s.prefs.author.as_str().into(), crate::comments::now_iso().into()));
            s.toast(if on { "Suggesting: your edits become suggestions" } else { "Editing: your edits change the document directly" });
        }
        Cmd::ResolveAll(accept) => {
            let n = s.changes.len();
            if n == 0 {
                s.toast("There are no suggestions.");
            } else {
                s.ed.resolve_changes(None, accept);
                s.toast(format!("{} {n} suggestion{}", if accept { "Accepted" } else { "Rejected" }, if n == 1 { "" } else { "s" }));
            }
        }
        Cmd::RemoveHeaderFooter => {
            if let Story::HeaderFooter(idx) = s.ed.sel.focus.story {
                s.ed.checkpoint(EditKind::Other);
                let unset = |r: &mut HfRefs| {
                    for v in [&mut r.default, &mut r.first, &mut r.even] {
                        if *v == Some(idx) {
                            *v = None;
                        }
                    }
                };
                let f = Arc::make_mut(&mut s.ed.doc.final_section);
                unset(&mut f.headers);
                unset(&mut f.footers);
                for b in &mut s.ed.doc.body {
                    if let Block::Para(p) = b
                        && p.section.is_some()
                    {
                        let p = Arc::make_mut(p);
                        if let Some(sect) = p.section.as_mut() {
                            let sect = Arc::make_mut(sect);
                            unset(&mut sect.headers);
                            unset(&mut sect.footers);
                        }
                        p.touch();
                    }
                }
                let p = s.ed.doc.story_start(Story::Body);
                s.ed.sel = Selection::caret(p);
            }
        }
        Cmd::ToggleComments => {
            s.prefs.show_comments = !s.prefs.show_comments;
            s.prefs.save();
        }
        Cmd::SpecialChars => s.dialog = Some(Dialog::SpecialChars(0)),
        Cmd::CustomSpacing => {
            let p = current_para_props(s);
            let line = match p.line {
                Some(LineSpacing::Multiple(m)) => format!("{m:.2}"),
                Some(LineSpacing::Exact(t)) | Some(LineSpacing::AtLeast(t)) => format!("{}pt", units::twips_to_pt(t)),
                None => "1.00".into(),
            };
            s.spacing_fields = [
                TextEdit::new(line),
                TextEdit::new(format!("{}", units::twips_to_pt(p.space_before.unwrap_or(0)))),
                TextEdit::new(format!("{}", units::twips_to_pt(p.space_after.unwrap_or(0)))),
            ];
            s.dialog = Some(Dialog::Spacing);
            tx.focus("sp-line", true);
        }
        Cmd::FirstPageHeader => {
            s.ed.checkpoint(EditKind::Other);
            let i = s.ed.sel.focus.path.first().copied().unwrap_or(0) as usize;
            let on = !s.ed.doc.section_at(i.min(s.ed.doc.body.len().saturating_sub(1))).title_page;
            crate::chrome::set_section(s, i, |sect| sect.title_page = on);
        }
        Cmd::ListPreset(k, p) => s.ed.apply_list_preset(k, p),
        Cmd::MergeCells => merge_cells(s),
        Cmd::UnmergeCells => unmerge_cells(s),
        Cmd::CellColor(c) => cell_color(s, c),
        Cmd::Orientation(land) => {
            s.ed.checkpoint(EditKind::Other);
            let set = |sect: &mut Section| {
                let (a, b) = (sect.page_w.min(sect.page_h), sect.page_w.max(sect.page_h));
                sect.landscape = land;
                (sect.page_w, sect.page_h) = if land { (b, a) } else { (a, b) };
            };
            set(Arc::make_mut(&mut s.ed.doc.final_section));
            for b in &mut s.ed.doc.body {
                if let Block::Para(p) = b
                    && p.section.is_some()
                {
                    let p = Arc::make_mut(p);
                    if let Some(sect) = p.section.as_mut() {
                        set(Arc::make_mut(sect));
                    }
                    p.touch();
                }
            }
        }
        Cmd::PaintFormat => {
            s.paint_format = if s.paint_format.is_some() {
                None
            } else {
                s.toast("Select text to paint the formatting onto");
                Some(caret_format(s))
            };
        }
        Cmd::InsertImage => {
            let opts = FileDialogOptions::new().filter("Images", &["png", "jpg", "jpeg", "gif", "bmp", "webp", "svg"]);
            tx.open_file(opts, |s: &mut App, r, tx| {
                if let Ok(Some(path)) = r {
                    insert_image_file(s, &path, tx);
                }
            });
        }
        Cmd::InsertTable(r, c) => s.ed.insert_table(r, c),
        Cmd::InsertHr => s.ed.insert_horizontal_rule(),
        Cmd::PageBreak => s.ed.page_break(),
        Cmd::ColumnBreak => s.ed.column_break(),
        Cmd::ToggleHyphenation => {
            // A document setting (`w:autoHyphenation`), undoable like any edit.
            s.ed.checkpoint(EditKind::Other);
            let on = !s.ed.doc.settings.auto_hyphenation;
            Arc::make_mut(&mut s.ed.doc.settings).auto_hyphenation = on;
            s.ed.doc.styles_changed();
            s.after_edit(tx);
        }
        Cmd::SectionBreak(next_page) => section_break(s, next_page),
        Cmd::Footnote => footnote(s),
        Cmd::Endnote => endnote(s),
        Cmd::Header => edit_header_footer(s, HfKind::Header),
        Cmd::Footer => edit_header_footer(s, HfKind::Footer),
        Cmd::PageNumbers(footer) => page_numbers(s, footer, false),
        Cmd::PageXofY(footer) => page_numbers(s, footer, true),
        Cmd::InsertPageCount => {
            let pos = s.ed.sel.focus.clone();
            s.ed.checkpoint(EditKind::Other);
            let props = s.ed.doc.para_at(&pos).map(|p| p.props_at(pos.off())).unwrap_or_default();
            let total = s.layout.pages.len().max(1).to_string();
            let end = s.ed.doc.insert_inline(&pos, Inline::Field(Field { kind: FieldKind::NumPages, instr: "NUMPAGES".into(), result: total.into() , form: None }), &props);
            s.ed.sel = Selection::caret(end);
        }
        Cmd::Link => {
            s.link_edit = TextEdit::new(current_link(s).unwrap_or_default());
            s.dialog = Some(Dialog::Link);
            tx.focus("link-url", true);
        }
        Cmd::InsertDate => {
            let d = today();
            s.ed.type_text(&d);
        }
        Cmd::InsertTime => {
            let t = now_time();
            s.ed.type_text(&t);
        }
        Cmd::InsertToc(with_pages) => insert_toc(s, with_pages),
        Cmd::UpdateToc => update_toc(s),
        Cmd::Bold => s.ed.toggle_bold(),
        Cmd::Italic => s.ed.toggle_italic(),
        Cmd::Underline => s.ed.toggle_underline(),
        Cmd::Strike => s.ed.toggle_strike(),
        Cmd::SmallCaps => {
            let on = !s.ed.resolved_caret().small_caps.unwrap_or(false);
            s.ed.format(move |c| c.small_caps = Some(on));
        }
        Cmd::Superscript => s.ed.toggle_vert(VertAlign::Super),
        Cmd::Subscript => s.ed.toggle_vert(VertAlign::Sub),
        Cmd::SizeUp => s.ed.step_size(true),
        Cmd::SizeDown => s.ed.step_size(false),
        Cmd::Size(pt) => s.ed.set_size(pt),
        Cmd::Font(f) => {
            let scripts = s.engine.shaper.fonts.scripts(&f);
            s.ed.set_font(&f, scripts);
            s.prefs.recent_fonts.retain(|x| *x != f);
            s.prefs.recent_fonts.insert(0, f);
            s.prefs.recent_fonts.truncate(5);
            s.prefs.save();
        }
        Cmd::MoreFonts => {
            if s.fonts.is_empty() {
                s.fonts = s.engine.shaper.fonts.families();
            }
            s.link_edit = TextEdit::new("");
            s.dialog = Some(Dialog::Fonts);
            tx.focus("font-search", true);
        }
        Cmd::Color(c) => s.ed.set_color(c),
        Cmd::Highlight(c) => s.ed.set_highlight(c),
        Cmd::Style(id) => {
            if s.ed.doc.styles.get(id).is_none() {
                add_missing_style(s, id);
            }
            s.ed.set_style(id);
        }
        Cmd::UpdateStyle(id) => update_style_to_match(s, id),
        Cmd::Align(a) => {
            let bidi = current_para_props(s).bidi == Some(true);
            s.ed.set_align(a.mirrored(bidi));
        }
        Cmd::LineSpacing(m) => s.ed.set_line_spacing(LineSpacing::Multiple(m)),
        Cmd::ToggleSpaceBefore => {
            let has = current_para_props(s).space_before.unwrap_or(0) > 0;
            s.ed.format_para(move |p| p.space_before = Some(if has { 0 } else { 200 }));
        }
        Cmd::ToggleSpaceAfter => {
            let has = current_para_props(s).space_after.unwrap_or(0) > 0;
            s.ed.format_para(move |p| p.space_after = Some(if has { 0 } else { 200 }));
        }
        Cmd::List(k) => s.ed.toggle_list(k),
        Cmd::Indent(more) => s.ed.indent(more),
        Cmd::ClearFormatting => s.ed.clear_formatting(),
        Cmd::Case(c) => change_case(s, c),
        Cmd::WordCount => s.dialog = Some(Dialog::WordCount),
        Cmd::DistributeRows => distribute_rows(s),
        Cmd::MoveRowUp | Cmd::MoveRowDown => move_rows(s, cmd == Cmd::MoveRowDown),
        Cmd::RowAbove | Cmd::RowBelow | Cmd::ColLeft | Cmd::ColRight | Cmd::DeleteRow | Cmd::DeleteCol | Cmd::DeleteTable | Cmd::PinHeaderRows | Cmd::DistributeColumns | Cmd::SortTable(_) => table_cmd(s, &cmd),
        Cmd::Shortcuts => s.dialog = Some(Dialog::Shortcuts),
        Cmd::ToggleSpelling => {
            s.prefs.spellcheck = !s.prefs.spellcheck;
            s.prefs.save();
        }
        Cmd::CompareDocuments => {
            let opts = FileDialogOptions::new()
                .filter("Documents", &["docx", "odt", "doc", "rtf", "txt", "md", "html", "htm"])
                .filter("Word", &["docx", "doc"])
                .filter("OpenDocument", &["odt"]);
            tx.open_file(opts, |s: &mut App, r, tx| {
                let Ok(Some(path)) = r else { return };
                match std::fs::read(&path)
                    .map_err(|e| format!("Couldn't read {}: {e}", path.display()))
                    .and_then(|bytes| quire_formats::open(&bytes, &path.to_string_lossy()).map_err(|e| format!("Couldn't open {}: {e}", path.display())))
                {
                    Ok(other) => {
                        let author = s.prefs.author.clone();
                        let date = crate::comments::now_iso();
                        let diff = quire_model::compare_documents(&s.ed.doc, &other, &author, &date);
                        let n = diff.changes().len();
                        let base_name = s.display_name();
                        let other_name = path.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| "Comparison".into());
                        s.load_doc(diff, None);
                        s.title = TextEdit::new(format!("Comparison of {base_name} and {other_name}"));
                        s.ed.version = s.ed.version.wrapping_add(1);
                        s.preload_images();
                        tx.scroll_to_instant(DOC_SCROLL, 0.0, 0.0);
                        if n == 0 {
                            s.toast("Documents are identical");
                        } else {
                            s.toast(format!("Found {n} difference{} — review beside the page", if n == 1 { "" } else { "s" }));
                        }
                    }
                    Err(e) => s.dialog = Some(Dialog::Error(e)),
                }
            });
        }
        Cmd::DropCap(dc) => {
            s.ed.now = s.now;
            s.ed.format_para(move |p| p.drop_cap = dc);
            s.after_edit(tx);
        }
        Cmd::Columns(n) => {
            edit_caret_section(s, |sect| {
                sect.columns = n;
                sect.column_widths.clear();
                if sect.column_space <= 0 {
                    sect.column_space = 720;
                }
            });
        }
        Cmd::ToggleColumnSep => {
            edit_caret_section(s, |sect| {
                sect.column_sep = !sect.column_sep;
            });
        }
        Cmd::ColumnsOptions => {
            let sect = caret_section(s);
            s.columns_dialog = crate::state::ColumnsDialog {
                count: sect.columns.clamp(1, 3),
                spacing: TextEdit::new(format!("{:.2}", units::twips_to_pt(sect.column_space) / 72.0)),
                sep: sect.column_sep,
            };
            s.dialog = Some(Dialog::Columns);
        }
        Cmd::LineNumbers(mode) => {
            edit_caret_section(s, |sect| {
                sect.line_numbers = mode.map(|restart| {
                    let mut ln = sect.line_numbers.unwrap_or_default();
                    ln.restart = restart;
                    ln
                });
            });
        }
        Cmd::Correct(word) => {
            if let Some((a, b)) = misspelled_at_caret(s) {
                let pos = s.ed.sel.focus.clone();
                s.ed.sel = Selection { anchor: pos.at(a), focus: pos.at(b) };
                s.ed.type_text(&word);
                s.ed.break_group();
            }
        }
        Cmd::ImageWrap(m) => image_wrap(s, m),
        Cmd::ShapeWrap(m) => shape_wrap(s, m),
        Cmd::ShapeFill(color) => shape_fill(s, color),
        Cmd::ShapeEdit => {
            if let Some((pos, _)) = s.ed.selected_shape() {
                edit_shape_text(s, pos, 0, tx);
            }
        }
        Cmd::ShapeDelete => {
            if s.ed.selected_shape().is_some() {
                s.ed.delete_forward(false);
            }
        }
        Cmd::TableProperties => open_table_dialog(s, tx),
        Cmd::Equation => {
            let target = equation_at(s);
            let src = target.as_ref().and_then(|p| s.ed.doc.para_at(p).and_then(|q| q.object_index(p.off()).and_then(|i| q.objects.get(i).cloned()))).and_then(|o| match o {
                Inline::Opaque(x) => quire_formats::omml::to_latex(&x),
                _ => None,
            });
            s.equation = TextEdit::new(src.unwrap_or_default());
            s.equation_target = target;
            s.dialog = Some(Dialog::Equation);
            tx.focus("eq-src", true);
        }
        Cmd::InsertTextBox => {
            let pos = s.ed.sel.start().clone();
            let tb = quire_formats::docx::text_box("", 216.0, 64.0);
            s.ed.insert_inline(Inline::Shape(Arc::new(tb)));
            s.ed.select_object(&pos);
            s.shape_text = TextEdit::new("");
            s.shape_target = Some((pos, 0));
            s.inline_shape_edit = true;
            s.dialog = None;
            tx.focus("inline-shape-edit", true);
        }
        Cmd::InsertShape => {
            s.shape_dialog = crate::state::ShapeDialog {
                kind: 1,
                label: TextEdit::new(""),
                width: TextEdit::new("2.5"),
                height: TextEdit::new("1.2"),
                fill: Some(Rgb(0xD3E3FD)),
                stroke: Some(Rgb(0x0B57D0)),
            };
            s.dialog = Some(Dialog::InsertShape);
            tx.focus("shape-label", true);
        }
        Cmd::InsertChart => {
            s.chart_target = None;
            s.chart_dialog = crate::state::ChartDialog {
                kind: 0,
                title: TextEdit::new("Quarterly Revenue"),
                categories: TextEdit::new("Q1, Q2, Q3, Q4"),
                series: [
                    (TextEdit::new("2025"), TextEdit::new("12, 18, 15, 22")),
                    (TextEdit::new("2026"), TextEdit::new("15, 21, 19, 28")),
                    (TextEdit::new(""), TextEdit::new("")),
                ],
            };
            s.dialog = Some(Dialog::InsertChart);
            tx.focus("chart-title", true);
        }
        Cmd::VersionHistory => match s.path.clone() {
            Some(p) => {
                s.versions = crate::history::list(&p);
                s.dialog = Some(Dialog::VersionHistory);
                s.version_preview = None;
                crate::history::preview(s, 0);
            }
            None => s.toast("Save the document to start its version history."),
        },
        Cmd::RestoreVersion(i) | Cmd::OpenVersion(i) => {
            let restore = matches!(cmd, Cmd::RestoreVersion(_));
            if s.ed.is_dirty() {
                s.toast("Save your changes first; they'll be kept as a version too.");
                return;
            }
            let Some(v) = s.versions.get(i).cloned() else { return };
            // Restore exactly the version shown, even if another window has
            // since pruned the file from history.
            let opened = if let Some(p) = s.version_preview.as_ref().filter(|p| p.index == i) {
                Ok(p.view.ed.doc.clone())
            } else {
                std::fs::read(&v.file).map_err(|e| e.to_string()).and_then(|b| quire_formats::open(&b, &v.file.to_string_lossy()).map_err(|e| e.to_string()))
            };
            match opened {
                Ok(doc) => {
                    let when = crate::history::age(v.ms, crate::history::now_ms()).to_lowercase();
                    s.dialog = None;
                    if restore {
                        let path = s.path.clone();
                        s.load_doc(doc, path);
                        // Restored, but not saved over the file until asked.
                        s.ed.saved_version = u64::MAX;
                        s.toast(format!("Restored the version from {when}. Save to keep it."));
                    } else {
                        let stem = s.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        s.load_doc(doc, None);
                        s.title = TextEdit::new(format!("{stem} (version from {when})"));
                    }
                    s.preload_images();
                    tx.scroll_to_instant(DOC_SCROLL, 0.0, 0.0);
                }
                Err(e) => s.dialog = Some(Dialog::Error(format!("Couldn't open that version: {e}"))),
            }
        }
        Cmd::HeaderFooterOptions => {
            let i = s.ed.sel.focus.path.first().copied().unwrap_or(0) as usize;
            let sect = s.ed.doc.section_at(i.min(s.ed.doc.body.len().saturating_sub(1))).clone();
            let inches = |tw: i32| TextEdit::new(format!("{:.2}", tw as f32 / 1440.0));
            s.hf_dialog = crate::state::HfDialog { margins: [inches(sect.header_dist), inches(sect.footer_dist)], first: sect.title_page, odd_even: s.ed.doc.settings.even_and_odd_headers };
            s.dialog = Some(Dialog::HeaderFooterOptions);
        }
        Cmd::RestartNumbering => {
            if !s.ed.restart_numbering(1) {
                s.toast("Put the cursor in a numbered list first.");
            }
        }
        Cmd::ContinueNumbering => {
            if !s.ed.continue_numbering() {
                s.toast("There's no earlier list to continue.");
            }
        }
        Cmd::Bookmark => {
            let (a, b) = (s.ed.sel.start().clone(), s.ed.sel.end().clone());
            if !matches!(a.story, Story::Body) {
                s.toast("Bookmarks go in the document body.");
            } else if s.ed.add_bookmark(&a, &b, "bookmark").is_some() {
                s.toast("Bookmark added. Link to it from Insert > Link.");
            }
        }
        Cmd::RemoveBookmark(name) => s.ed.remove_bookmark(&name),
        Cmd::LinkBookmark(name) => {
            s.dialog = None;
            tx.blur();
            apply_link(s, &format!("#{name}"), tx);
        }
        Cmd::LinkHeading(i) => {
            s.dialog = None;
            tx.blur();
            let at = Pos::body(&[i], 0);
            let name = match s.ed.bookmarks().into_iter().find(|(_, p)| p.path == at.path && p.offset == 0) {
                Some((n, _)) => Some(n),
                None => s.ed.add_bookmark(&at, &at, "_heading_"),
            };
            if let Some(n) = name {
                apply_link(s, &format!("#{n}"), tx);
            }
        }
        Cmd::Watermark => {
            let existing = watermarks(&s.ed.doc);
            let first = existing.first().and_then(|pos| s.ed.doc.para_at(pos).and_then(|p| p.object_index(pos.off()).and_then(|i| p.objects.get(i)).cloned()));
            let (text, diagonal) = match first {
                Some(Inline::Shape(d)) => (d.parts.first().and_then(|p| p.text.first()).and_then(|b| b.as_para()).map(|p| p.plain_text()).unwrap_or_default(), d.parts.first().is_some_and(|p| p.rot.rem_euclid(360.0) > 0.5)),
                _ => ("CONFIDENTIAL".to_owned(), true),
            };
            s.watermark_dialog = crate::state::WatermarkDialog { text: TextEdit::new(text), diagonal, color: Some(Rgb(0xC0C0C0)), opacity: 0.5, existing: !existing.is_empty() };
            s.dialog = Some(Dialog::Watermark);
            tx.focus("wm-text", true);
        }
        Cmd::BordersShading => {
            let p = s.ed.doc.para_at(&s.ed.sel.focus).map(|p| p.props.clone()).unwrap_or_default();
            let sides = |p: &ParaProps| {
                let b = s.ed.doc.styles.resolve_para(p, &s.ed.doc.numbering).borders.unwrap_or_default();
                [b.top, b.bottom, b.left, b.right, b.between].map(|x| x.filter(|x| x.style != BorderStyle::None))
            };
            let styled = sides(&ParaProps { borders: None, ..p.clone() }).iter().any(Option::is_some);
            let sides = sides(&p);
            let first = sides.iter().flatten().next().copied();
            let mut d = crate::state::BorderDialog {
                sides: sides.map(|x| x.is_some()),
                width: first.map_or(8, |b| b.size),
                style: first.map_or(BorderStyle::Single, |b| b.style),
                color: first.map(|b| b.color),
                shading: p.shading.flatten(),
                shading_changed: false,
                padding: TextEdit::new(first.map_or("1".to_owned(), |b| b.space.to_string())),
                initial: None,
                initial_sides: sides.map(|x| x.is_some()),
                styled,
            };
            d.initial = first.map(|_| d.border());
            s.border_dialog = d;
            s.dialog = Some(Dialog::ParaBorders);
        }
        Cmd::ImageOptions => {
            if let Some((_, im)) = s.ed.selected_image() {
                s.image_angle = TextEdit::new(im.adjust.rot.rem_euclid(360.0).to_string());
                s.dialog = Some(Dialog::ImageOptions);
            }
        }
        Cmd::ImageCrop => {
            let pos = s.ed.selected_image().map(|(p, _)| p);
            s.crop_mode = if s.crop_mode.is_some() { None } else { pos };
        }
        Cmd::ImageResetCrop => {
            if let Some((pos, img)) = s.ed.selected_image().map(|(p, i)| (p, i.clone()))
                && img.cropped()
            {
                // The whole picture at the same scale, where it was.
                let (cw, ch) = (units::emu_to_pt(img.cx), units::emu_to_pt(img.cy));
                let (fx, fy, fw, fh) = Image::uncropped(img.crop, 0.0, 0.0, cw, ch);
                s.ed.update_image(&pos, |im| {
                    im.set_crop([0.0; 4]);
                    im.set_size(units::pt_to_emu(fw), units::pt_to_emu(fh));
                    if let Some(a) = &mut im.anchor {
                        if a.align_x.is_none() && a.pct_x.is_none() {
                            a.x += units::pt_to_emu(fx);
                        }
                        if a.align_y.is_none() && a.pct_y.is_none() {
                            a.y += units::pt_to_emu(fy);
                        }
                    }
                });
                s.ed.select_object(&pos);
            }
        }
        Cmd::ImageResetSize => {
            if let Some((pos, img)) = s.ed.selected_image().map(|(p, i)| (p, i.clone()))
                && let Some((w, h)) = s.decoded.get(&img.media).and_then(|i| i.size()).map(|[w, h]| (w as f32 * 0.75 * (1.0 - img.crop[0] - img.crop[2]).max(0.01), h as f32 * 0.75 * (1.0 - img.crop[1] - img.crop[3]).max(0.01)))
            {
                let max_w = units::twips_to_pt(s.ed.doc.final_section.text_width());
                let k = if w > max_w { max_w / w } else { 1.0 };
                s.ed.update_image(&pos, |im| {
                    im.set_size(units::pt_to_emu(w * k), units::pt_to_emu(h * k));
                });
                s.ed.select_object(&pos);
            }
        }
        Cmd::AltText => {
            if let Some((_, img)) = s.ed.selected_image() {
                s.link_edit = TextEdit::new(img.alt.as_deref().unwrap_or(""));
                s.dialog = Some(Dialog::AltText);
                tx.focus("alt-text", true);
            }
        }
        Cmd::About => s.dialog = Some(Dialog::About),
        Cmd::Quit => {
            if s.ed.is_dirty() {
                s.dialog = Some(Dialog::Unsaved(AfterSave::Quit));
            } else {
                tx.quit();
            }
        }
        Cmd::ToggleDarkPages => {
            s.prefs.dark_pages = !s.prefs.dark_pages;
            if s.prefs.dark_pages && !s.prefs.dark_mode {
                s.prefs.dark_mode = true;
                crate::theme::set_dark(true);
            }
            s.prefs.save();
        }
        Cmd::Theme(t) => {
            s.prefs.dark_mode = t > 0;
            s.prefs.dark_pages = t == 2;
            crate::theme::set_dark(s.prefs.dark_mode);
            s.prefs.save();
        }
        Cmd::ToggleFullScreen => {
            s.full_screen = !s.full_screen;
            tx.set_full_screen(s.full_screen);
        }
        Cmd::Emoji => s.dialog = Some(Dialog::SpecialChars(crate::chrome::EMOJI_TAB)),
        Cmd::PageNumberOptions => {
            let sect = caret_section(s);
            s.page_num_dialog = crate::state::PageNumDialog {
                first_page: !sect.title_page,
                restart: sect.page_num_start.is_some(),
                start: TextEdit::new(sect.page_num_start.unwrap_or(1).to_string()),
            };
            s.dialog = Some(Dialog::PageNumbers);
        }
        Cmd::ToggleKeepWithNext => {
            let on = current_para_props(s).keep_next != Some(true);
            s.ed.format_para(move |p| p.keep_next = Some(on));
        }
        Cmd::ToggleKeepLines => {
            let on = current_para_props(s).keep_lines != Some(true);
            s.ed.format_para(move |p| p.keep_lines = Some(on));
        }
        Cmd::ToggleWidowControl => {
            let on = current_para_props(s).widow_control == Some(false);
            s.ed.format_para(move |p| p.widow_control = Some(on));
        }
        Cmd::TogglePageBreakBefore => {
            let on = current_para_props(s).page_break_before != Some(true);
            s.ed.format_para(move |p| p.page_break_before = Some(on));
        }
        Cmd::CopyFormat => {
            s.copied_format = Some(caret_format(s));
            s.toast("Formatting copied");
        }
        Cmd::PasteFormat => {
            if let Some(f) = s.copied_format.clone() {
                s.paint_format = Some(f);
                apply_paint(s, tx);
            }
        }
        Cmd::SplitCell => split_cell(s),
        Cmd::ReplaceImage => {
            if s.ed.selected_image().is_none() {
                s.toast("Select an image first.");
                return;
            }
            let opts = FileDialogOptions::new().filter("Images", &["png", "jpg", "jpeg", "gif", "bmp", "webp", "svg"]);
            tx.open_file(opts, |s: &mut App, r, tx| {
                if let Ok(Some(path)) = r {
                    match replace_image_file(s, &path) {
                        Ok(()) => s.after_edit(tx),
                        Err(e) => s.dialog = Some(Dialog::Error(e)),
                    }
                }
            });
        }
        Cmd::SpellingCheck => {
            if !s.prefs.spellcheck {
                s.prefs.spellcheck = true;
                s.prefs.save();
            }
            s.spell_ignored.clear();
            next_misspelling(s);
            s.dialog = Some(Dialog::Spelling);
        }
        Cmd::MakeCopy => {
            let stem = format!("Copy of {}", s.title.text.trim().replace(['/', '\\'], "-"));
            let ext = s.path.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_ascii_lowercase()).filter(|e| e == "odt").unwrap_or_else(|| "docx".into());
            let mut opts = FileDialogOptions::new().filter("Documents", &[ext.as_str()]);
            opts.file_name = Some(format!("{stem}.{ext}"));
            opts.directory = s.path.as_ref().and_then(|p| p.parent()).map(PathBuf::from);
            tx.save_file(opts, |s: &mut App, r, _tx| {
                if let Ok(Some(path)) = r {
                    match save_copy(s, &path) {
                        Ok(()) => s.toast(format!("Saved a copy as {}", path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())),
                        Err(e) => s.dialog = Some(Dialog::Error(e)),
                    }
                }
            });
        }
        Cmd::GrammarFix(n) => {
            if let Some((pos, issue)) = grammar_at_caret(s)
                && let Some(fix) = issue.fixes.get(n)
            {
                s.ed.sel = Selection { anchor: pos.at(issue.start), focus: pos.at(issue.end) };
                if fix.is_empty() {
                    s.ed.backspace(false);
                } else {
                    s.ed.type_text(fix);
                }
                s.ed.break_group();
            }
        }
        Cmd::IgnoreGrammar => {
            if let Some((pos, issue)) = grammar_at_caret(s)
                && let Some(p) = s.ed.doc.para_at(&pos)
            {
                s.grammar_ignored.insert((p.text[issue.start..issue.end].to_owned(), issue.message));
            }
        }
        Cmd::ToggleGrammar => {
            s.prefs.grammar = !s.prefs.grammar;
            s.prefs.save();
        }
        Cmd::Rename => {
            s.show_chrome = true;
            tx.focus("title", true);
        }
        Cmd::Escape => {
            if s.crop_mode.is_some() {
                s.crop_mode = None;
            } else if s.dialog.is_some() {
                s.dialog = None;
            } else if s.find_bar {
                s.find_bar = false;
                s.find.matches.clear();
            } else if s.paint_format.is_some() {
                s.paint_format = None;
            } else if s.ed.selections().len() > 1 {
                s.ed.move_to(s.ed.sel.focus.clone(), false);
            } else if !matches!(s.ed.sel.focus.story, Story::Body) {
                // Leave header/footer/footnote/endnote editing, returning to the note reference when applicable.
                let p = match s.ed.sel.focus.story {
                    Story::Footnote(id) => find_note_ref(&s.ed.doc, id, false),
                    Story::Endnote(id) => find_note_ref(&s.ed.doc, id, true),
                    _ => None,
                }
                .unwrap_or_else(|| s.ed.doc.story_start(Story::Body));
                s.ed.move_to(p, false);
            }
        }
    }
    if s.ed.version != before {
        s.after_edit(tx);
    } else {
        s.reveal_caret(tx);
    }
}

/// Suggestions made now carry the current time.
pub fn refresh_suggest_date(s: &mut App) {
    if let Some((a, _)) = &s.ed.suggesting {
        s.ed.suggesting = Some((a.clone(), crate::comments::now_iso().into()));
    }
}

pub fn new_document(s: &mut App, tx: &mut Tx) {
    let images = s.images.take();
    let waker = s.waker.take();
    let full_screen = s.full_screen;
    let prefs = std::mem::take(&mut s.prefs);
    let show_chrome = s.show_chrome;
    let fonts = std::mem::take(&mut s.fonts);
    let zoom = s.zoom;
    let scroll = s.scroll.clone();
    *s = App::with_document(Document::default(), None);
    s.images = images;
    s.waker = waker;
    s.full_screen = full_screen;
    s.prefs = prefs;
    s.show_chrome = show_chrome;
    s.fonts = fonts;
    s.scroll = scroll;
    s.set_zoom(zoom);
    tx.scroll_to_instant(DOC_SCROLL, 0.0, 0.0);
}

pub fn open_dialog(tx: &mut Tx) {
    let opts = FileDialogOptions::new()
        .filter("Documents", &["docx", "odt", "doc", "rtf", "txt", "md", "html", "htm"])
        .filter("Word", &["docx", "doc"])
        .filter("OpenDocument", &["odt"]);
    tx.open_file(opts, |s: &mut App, r, tx| {
        if let Ok(Some(path)) = r {
            open_file(s, &path, tx);
        }
    });
}

pub fn open_file(s: &mut App, path: &std::path::Path, tx: &mut Tx) {
    match s.open_path(path) {
        Ok(()) => {
            s.preload_images();
            tx.scroll_to_instant(DOC_SCROLL, 0.0, 0.0);
            s.autosave_version = s.ed.version;
            s.last_autosave = s.now;
            if let Some(rec) = crate::history::find_recovery(Some(path)) {
                s.recovery_prompt = Some(rec);
                s.dialog = Some(Dialog::Recover);
            } else if s.ed.doc.preserved.format == SourceFormat::Doc {
                s.toast("Opened a Word 97–2003 file. Saving will create a .docx copy.");
            } else if !s.changes.is_empty() {
                let n = s.changes.len();
                s.toast(format!("This document has {n} suggested change{}. Review them beside the page.", if n == 1 { "" } else { "s" }));
            }
        }
        Err(e) => s.dialog = Some(Dialog::Error(e)),
    }
}

pub fn save(s: &mut App, tx: &mut Tx) {
    match s.save_target() {
        Some(p) => match s.save_to(&p) {
            Ok(p) => {
                s.toast(format!("Saved {}", p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
                after_saved(s, tx);
            }
            Err(e) => s.dialog = Some(Dialog::Error(e)),
        },
        None => save_as(s, tx, None),
    }
}

fn after_saved(s: &mut App, tx: &mut Tx) {
    if s.quit_after_save {
        s.quit_after_save = false;
        tx.quit();
    }
}

pub fn save_as(s: &mut App, tx: &mut Tx, ext: Option<&'static str>) {
    let stem = {
        let t = s.title.text.trim();
        if t.is_empty() { "Untitled document".to_owned() } else { t.replace(['/', '\\'], "-") }
    };
    let ext = ext.unwrap_or_else(|| match s.path.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_ascii_lowercase()) {
        Some(e) if e == "odt" => "odt",
        _ => "docx",
    });
    let mut opts = FileDialogOptions::new();
    opts.file_name = Some(format!("{stem}.{ext}"));
    opts.directory = s.path.as_ref().and_then(|p| p.parent()).map(PathBuf::from);
    let opts = match ext {
        "odt" => opts.filter("OpenDocument Text", &["odt"]),
        "rtf" => opts.filter("Rich Text Format", &["rtf"]),
        "epub" => opts.filter("EPUB Publication", &["epub"]),
        "txt" => opts.filter("Plain text", &["txt"]),
        "md" => opts.filter("Markdown", &["md"]),
        "html" => opts.filter("Web page", &["html"]),
        _ => opts.filter("Word document", &["docx"]),
    };
    let fallback = fallback_save_path(s, ext);
    tx.save_file(opts, move |s: &mut App, r, tx| {
        let path = match r {
            Ok(Some(path)) => path,
            Ok(None) => {
                s.quit_after_save = false;
                return;
            }
            // No file dialog here (no desktop portal, say): save in Documents rather than not at all.
            Err(e) => {
                eprintln!("quire: the save dialog failed ({e:?}); saving to {}", fallback.display());
                fallback.clone()
            }
        };
        match s.save_to(&path) {
            Ok(p) => {
                s.toast(format!("Saved {}", p.display()));
                after_saved(s, tx);
            }
            Err(e) => s.dialog = Some(Dialog::Error(e)),
        }
    });
}

/// Where Save goes when there's no file dialog: Documents (else home), named for the title, not
/// over an existing file.
fn fallback_save_path(s: &App, ext: &str) -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let docs = std::env::var_os("XDG_DOCUMENTS_DIR").map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(|| home.join("Documents"));
    let dir = if docs.is_dir() { docs } else { home };
    let stem = {
        let t = s.title.text.trim();
        if t.is_empty() { "Untitled document".to_owned() } else { t.replace(['/', '\\'], "-") }
    };
    let mut path = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    path
}

pub fn copy(s: &mut App, tx: &mut Tx) {
    if s.ed.sel.is_collapsed() {
        return;
    }
    let text = s.ed.selected_text();
    let blocks = s.ed.selected_blocks();
    let mut content = ClipboardContent::new(text.clone()).with_html(quire_formats::html::write(&s.ed.doc, &blocks));
    if let Some(docx) = quire_formats::docx::copy(&s.ed.doc, &blocks) {
        content = content.with_type(CLIP_TYPE, docx);
    }
    s.clip = Some((text, blocks, s.ed.doc.preserved.original_header_footers.clone()));
    tx.copy_rich(content);
}

pub fn paste(s: &mut App, content: &ClipboardContent, tx: &mut Tx) {
    s.ed.now = s.now;
    let plain = std::mem::take(&mut s.paste_plain_next);
    if !plain
        && let Some((t, blocks, from)) = &s.clip
        && *t == content.text()
        && Arc::ptr_eq(from, &s.ed.doc.preserved.original_header_footers)
    {
        s.ed.paste_blocks(blocks.clone());
    } else if !plain && content.offered_types().iter().any(|t| t == CLIP_TYPE) {
        // Copied in another document. What it lacks here comes along.
        let content = content.clone();
        tx.read_clipboard_format(CLIP_TYPE, move |s: &mut App, docx, tx| {
            s.ed.now = s.now;
            let mut doc = s.ed.doc.clone();
            if let Some(blocks) = docx.and_then(|b| quire_formats::docx::paste(&b, &mut doc)) {
                s.ed.paste_with(|d| {
                    *d = doc;
                    blocks
                });
                s.preload_images();
                s.after_edit(tx);
            } else {
                paste_foreign(s, &content, tx, false);
            }
        });
        return;
    } else {
        return paste_foreign(s, content, tx, plain);
    }
    s.after_edit(tx);
}

/// Pastes what another program copied.
fn paste_foreign(s: &mut App, content: &ClipboardContent, tx: &mut Tx, plain: bool) {
    let text = content.text().to_owned();
    if !plain && let Some(html) = content.html() {
        let mut doc = std::mem::take(&mut s.ed.doc);
        let blocks = quire_formats::html::read_blocks(html, &mut doc);
        s.ed.doc = doc;
        if blocks.is_empty() {
            s.ed.paste_plain(&text);
        } else {
            s.ed.paste_blocks(blocks);
        }
        s.preload_images();
    } else if let Some(img) = content.image().filter(|_| text.trim().is_empty() || content.html().is_none()) {
        let (w, h) = img.size();
        insert_image_bytes(s, img.png().to_vec(), "png", w, h);
    } else {
        s.ed.paste_plain(&text);
    }
    s.after_edit(tx);
}

pub fn insert_image_file(s: &mut App, path: &std::path::Path, tx: &mut Tx) {
    let Ok(bytes) = std::fs::read(path) else {
        s.dialog = Some(Dialog::Error(format!("Couldn't read {}", path.display())));
        return;
    };
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_else(|| "png".into());
    let (w, h) = image_size(&bytes).or_else(|| svg_size(&bytes)).unwrap_or((400, 300));
    insert_image_bytes(s, bytes, &ext, w, h);
    s.after_edit(tx);
}

/// Inserts image bytes at the caret, `w`×`h` pixels shown at 96 dpi, fitted to the text width.
fn image_mime(ext: &str) -> (&str, &'static str) {
    let ext = if ext == "jpg" { "jpeg" } else { ext };
    let mime = match ext {
        "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "emf" => "image/x-emf",
        "wmf" => "image/x-wmf",
        _ => "image/png",
    };
    (ext, mime)
}

pub fn insert_image_bytes(s: &mut App, bytes: Vec<u8>, ext: &str, w: u32, h: u32) {
    let (ext, mime) = image_mime(ext);
    let max_w = units::twips_to_pt(s.ed.doc.final_section.text_width());
    let mut wpt = w.max(1) as f32 * 0.75;
    let mut hpt = h.max(1) as f32 * 0.75;
    if wpt > max_w {
        hpt *= max_w / wpt;
        wpt = max_w;
    }
    s.ed.now = s.now;
    let name = s.ed.doc.add_media(ext, mime, bytes.into());
    s.ed.insert_image(name, wpt, hpt);
    s.preload_images();
}

/// An SVG's width and height attributes in pixels.
fn svg_size(b: &[u8]) -> Option<(u32, u32)> {
    let t = std::str::from_utf8(b.get(..b.len().min(4096))?).ok()?;
    let tag = &t[t.find("<svg")?..];
    let tag = &tag[..tag.find('>')?];
    let attr = |n: &str| -> Option<f32> {
        let i = tag.find(&format!(" {n}=\""))? + n.len() + 3;
        let v = &tag[i..];
        let v = &v[..v.find('"')?];
        units::parse_length_twips(v).map(|tw| tw as f32 / 15.0)
    };
    match (attr("width"), attr("height")) {
        (Some(w), Some(h)) => Some((w as u32, h as u32)),
        _ => {
            let i = tag.find("viewBox=\"")? + 9;
            let v: Vec<f32> = tag[i..].split('"').next()?.split([' ', ',']).filter_map(|x| x.parse().ok()).collect();
            (v.len() == 4).then(|| (v[2] as u32, v[3] as u32))
        }
    }
}

/// Sets the selected image's wrapping: 0 in line, 1 wrap text, 2 break text, 3 behind text,
/// 4 in front of text. Turning an inline image floating keeps it where it is.
fn image_wrap(s: &mut App, mode: u8) {
    let Some((pos, _)) = s.ed.selected_image().map(|(p, i)| (p, i.clone())) else { return };
    let bx = s.layout.image_box(&pos, s.caret_page);
    let margin_left = bx.and_then(|b| s.layout.pages.get(b.page as usize)).map_or(72.0, |p| p.margin_left);
    let para_top = s.layout.locate(&pos, s.caret_page).map(|(_, pp, _)| pp.top());
    let (x, y) = bx.map_or((0.0, 0.0), |b| (b.x - margin_left, (b.y - para_top.unwrap_or(b.y)).max(0.0)));
    s.ed.update_image(&pos, |im| {
        let was_inline = im.anchor.is_none();
        if mode == 0 {
            if !was_inline {
                im.source_xml = None;
            }
            im.anchor = None;
            return;
        }
        let mut a = im.anchor.clone().unwrap_or_else(|| Anchor {
            x: units::pt_to_emu(x),
            y: units::pt_to_emu(y),
            rel_x: AnchorRel::Margin,
            rel_y: AnchorRel::Paragraph,
            ..Default::default()
        });
        a.wrap = match mode {
            1 => Wrap::Square,
            2 => Wrap::TopBottom,
            _ => Wrap::None,
        };
        a.behind = mode == 3;
        if was_inline || im.source_xml.as_deref().is_some_and(|x| !x.starts_with("<w:drawing") && !x.starts_with("<mc:")) {
            im.source_xml = None;
        }
        im.anchor = Some(a);
    });
    s.ed.select_object(&pos);
}

/// Sets the selected shape/chart's text wrapping and patches its DOCX XML.
fn shape_wrap(s: &mut App, mode: u8) {
    let Some((pos, _)) = s.ed.selected_shape().map(|(p, d)| (p, d.clone())) else { return };
    let bx = s.layout.shape_box(&pos, s.caret_page);
    let margin_left = bx.and_then(|b| s.layout.pages.get(b.page as usize)).map_or(72.0, |p| p.margin_left);
    let para_top = s.layout.locate(&pos, s.caret_page).map(|(_, pp, _)| pp.top());
    let (x, y) = bx.map_or((0.0, 0.0), |b| (b.x - margin_left, (b.y - para_top.unwrap_or(b.y)).max(0.0)));
    s.ed.update_shape(&pos, |d| {
        if mode == 0 {
            d.anchor = None;
        } else {
            let mut a = d.anchor.clone().unwrap_or_else(|| Anchor {
                x: units::pt_to_emu(x),
                y: units::pt_to_emu(y),
                rel_x: AnchorRel::Margin,
                rel_y: AnchorRel::Paragraph,
                ..Default::default()
            });
            a.wrap = match mode {
                1 => Wrap::Square,
                2 => Wrap::TopBottom,
                _ => Wrap::None,
            };
            a.behind = mode == 3;
            d.anchor = Some(a);
        }
        quire_formats::docx::patch_shape_geometry(d, None);
    });
    s.ed.select_object(&pos);
}

/// Recolors the selected shape's primary fill and patches its DOCX XML.
fn shape_fill(s: &mut App, color: Option<Rgb>) {
    let Some((pos, _)) = s.ed.selected_shape().map(|(p, d)| (p, d.clone())) else { return };
    s.ed.update_shape(&pos, |d| {
        if let Some(p) = d.parts.first_mut() {
            p.fill = color.map(|c| (c.0 << 8) | 0xFF);
            p.effects.gradient = None;
        }
        quire_formats::docx::patch_shape_geometry(d, Some(color));
    });
    s.ed.select_object(&pos);
}

/// Pixel size of PNG/JPEG/GIF/BMP bytes.
pub fn image_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.starts_with(b"\x89PNG") && b.len() > 24 {
        return Some((u32::from_be_bytes(b[16..20].try_into().ok()?), u32::from_be_bytes(b[20..24].try_into().ok()?)));
    }
    if b.starts_with(b"GIF") && b.len() > 10 {
        return Some((u16::from_le_bytes([b[6], b[7]]) as u32, u16::from_le_bytes([b[8], b[9]]) as u32));
    }
    if b.starts_with(b"BM") && b.len() > 26 {
        return Some((u32::from_le_bytes(b[18..22].try_into().ok()?), i32::from_le_bytes(b[22..26].try_into().ok()?).unsigned_abs()));
    }
    if b.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = b[i + 1];
            let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
            if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
                let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
                return Some((w, h));
            }
            i += 2 + len;
        }
    }
    None
}

fn current_para_props(s: &App) -> ParaProps {
    s.ed.doc.para_at(&s.ed.sel.focus).map(|p| s.ed.doc.styles.resolve_para(&p.props, &s.ed.doc.numbering)).unwrap_or_default()
}

fn current_link(s: &App) -> Option<String> {
    let p = s.ed.doc.para_at(&s.ed.sel.focus)?;
    let at = if s.ed.sel.is_collapsed() { s.ed.sel.focus.off() } else { s.ed.sel.start().off() + 1 };
    p.props_at(at.min(p.len())).link.as_deref().map(str::to_owned)
}

/// Selects the whole link around a collapsed caret (so editing a link edits all of it).
pub fn apply_link(s: &mut App, url: &str, tx: &mut Tx) {
    s.ed.now = s.now;
    let url = url.trim();
    let url = if url.is_empty() || url.contains("://") || url.starts_with('#') || url.starts_with("mailto:") {
        url.to_owned()
    } else if url.contains('@') && !url.contains('/') {
        format!("mailto:{url}")
    } else {
        format!("https://{url}")
    };
    if s.ed.sel.is_collapsed() {
        let pos = s.ed.sel.focus.clone();
        if let Some(p) = s.ed.doc.para_at(&pos) {
            let at = pos.off();
            let link = p.props_at(at).link.clone();
            if let Some(l) = link {
                // Extend over the runs sharing this link.
                let mut a = at;
                let mut b = at;
                for i in 0..p.runs.len() {
                    let r = p.run_range(i);
                    if p.runs[i].props.link.as_ref() == Some(&l) && r.start <= at && at <= r.end {
                        a = r.start;
                        b = r.end;
                    }
                }
                s.ed.sel = Selection { anchor: pos.at(a), focus: pos.at(b) };
            } else if !url.is_empty() {
                // No selection: insert the URL as linked text.
                let props = s.ed.caret_props();
                let mut c = (*props).clone();
                c.link = Some(url.as_str().into());
                c.style = Some("Hyperlink".into());
                s.ed.checkpoint(EditKind::Other);
                let end = s.ed.doc.insert_text(&pos, &url, &Arc::new(c));
                s.ed.sel = Selection::caret(end);
                s.after_edit(tx);
                return;
            }
        }
    }
    s.ed.set_link(if url.is_empty() { None } else { Some(&url) });
    s.after_edit(tx);
}

fn add_missing_style(s: &mut App, id: &str) {
    let defaults = StyleSheet::google_docs_defaults();
    if let Some(st) = defaults.get(id) {
        let st = st.clone();
        Arc::make_mut(&mut s.ed.doc.styles).upsert(st);
        s.ed.doc.styles_changed();
    }
}

/// The section covering the caret's current top-level block.
pub fn caret_section(s: &App) -> Arc<Section> {
    let i = s.ed.sel.focus.path.first().copied().unwrap_or(0) as usize;
    s.ed.doc.section_at(i).clone()
}

/// Mutates the caret's section as one undoable step.
pub fn edit_caret_section(s: &mut App, f: impl FnOnce(&mut Section)) {
    s.ed.checkpoint(EditKind::Other);
    let i = s.ed.sel.focus.path.first().copied().unwrap_or(0) as usize;
    let owner = s.ed.doc.body[i..].iter().position(|b| b.as_para().is_some_and(|p| p.section.is_some())).map(|k| i + k);
    let apply = |sect: &mut Section| {
        f(sect);
        if let Some(x) = &sect.extra
            && x.contains("<w:cols")
        {
            let cleaned = strip_element(x, "w:cols");
            sect.extra = (!cleaned.is_empty()).then(|| cleaned.into());
        }
    };
    match owner {
        Some(k) => {
            if let Some(p) = s.ed.doc.para_mut(Story::Body, &[k as u32])
                && let Some(sect) = p.section.as_mut()
            {
                apply(Arc::make_mut(sect));
            }
        }
        None => apply(Arc::make_mut(&mut s.ed.doc.final_section)),
    }
}

/// Applies the page number options dialog to the caret's section.
pub fn apply_page_numbers_dialog(s: &mut App, tx: &mut Tx) {
    let d = s.page_num_dialog.clone();
    let start = d.start.text.trim().parse::<u32>().unwrap_or(1);
    s.dialog = None;
    edit_caret_section(s, |sect| {
        sect.title_page = !d.first_page;
        sect.page_num_start = d.restart.then_some(start);
    });
    s.after_edit(tx);
}

/// Applies the Columns dialog settings to the caret's section.
pub fn apply_columns(s: &mut App) {
    let count = s.columns_dialog.count.clamp(1, 3);
    let inches = s.columns_dialog.spacing.text.trim().parse::<f32>().unwrap_or(0.5).clamp(0.0, 3.0);
    let space = (inches * 1440.0).round() as i32;
    let sep = s.columns_dialog.sep;
    edit_caret_section(s, |sect| {
        sect.columns = count;
        sect.column_widths.clear();
        sect.column_space = space;
        sect.column_sep = sep;
    });
    s.dialog = None;
}

/// Adds a pending substitution pair in the Preferences dialog if non-empty.
pub fn add_pref_sub(s: &mut App) {
    let from = s.prefs_dialog.new_from.text.trim().to_owned();
    let to = s.prefs_dialog.new_to.text.trim().to_owned();
    if from.is_empty() || to.is_empty() {
        return;
    }
    if let Some(existing) = s.prefs_dialog.subs.iter_mut().find(|(a, _)| a == &from) {
        existing.1 = to;
    } else {
        s.prefs_dialog.subs.insert(0, (from, to));
    }
    s.prefs_dialog.new_from = TextEdit::new("");
    s.prefs_dialog.new_to = TextEdit::new("");
}

/// Applies the Preferences dialog settings and persists them.
pub fn apply_prefs(s: &mut App) {
    add_pref_sub(s);
    let author = s.prefs_dialog.author.text.trim().to_owned();
    if !author.is_empty() {
        s.prefs.author = author;
    }
    s.prefs.smart_quotes = s.prefs_dialog.smart_quotes;
    s.prefs.auto_lists = s.prefs_dialog.auto_lists;
    s.prefs.auto_capitalize = s.prefs_dialog.auto_capitalize;
    s.prefs.auto_substitute = s.prefs_dialog.auto_substitute;
    s.prefs.spellcheck = s.prefs_dialog.spellcheck;
    s.prefs.grammar = s.prefs_dialog.grammar;
    s.prefs.word_count_chip = s.prefs_dialog.word_count_chip;
    s.prefs.substitutions = s.prefs_dialog.subs.clone();
    s.prefs.save();
    s.dialog = None;
}

/// Updates paragraph style `id` to match the caret's resolved formatting (Google Docs "Update X to match").
fn update_style_to_match(s: &mut App, id: &str) {
    if s.ed.doc.styles.get(id).is_none() {
        add_missing_style(s, id);
    }
    let Some(mut st) = s.ed.doc.styles.get(id).cloned() else { return };
    let chars = s.ed.resolved_caret().without_link();
    let para = current_para_props(s);
    s.ed.checkpoint(EditKind::Other);
    st.chars.fonts = chars.fonts;
    (st.chars.size, st.chars.cs_size) = (chars.size, chars.cs_size);
    (st.chars.bold, st.chars.cs_bold) = (chars.bold, chars.cs_bold);
    (st.chars.italic, st.chars.cs_italic) = (chars.italic, chars.cs_italic);
    st.chars.underline = chars.underline;
    st.chars.underline_color = chars.underline_color;
    st.chars.color = chars.color;
    st.para.align = para.align;
    st.para.line = para.line;
    st.para.space_before = para.space_before;
    st.para.space_after = para.space_after;
    (st.para.before_lines, st.para.after_lines) = (para.before_lines, para.after_lines);
    let name = st.name.clone();
    Arc::make_mut(&mut s.ed.doc.styles).upsert(st);
    s.ed.doc.styles_changed();
    s.ed.set_style(id);
    s.toast(format!("Updated {name} to match"));
}

fn change_case(s: &mut App, c: u8) {
    if s.ed.sel.is_collapsed() {
        return;
    }
    let (a, b) = (s.ed.sel.start().clone(), s.ed.sel.end().clone());
    s.ed.checkpoint(EditKind::Other);
    for path in s.ed.doc.paras_in(&a, &b) {
        let Some(p) = s.ed.doc.para_mut(a.story, &path) else { continue };
        let lo = if path == a.path { a.off() } else { 0 };
        let hi = if path == b.path { b.off().min(p.len()) } else { p.len() };
        let seg = p.text[lo..hi].to_owned();
        let mut out = String::with_capacity(seg.len());
        let mut start_word = true;
        for ch in seg.chars() {
            let conv: String = match c {
                0 => ch.to_lowercase().collect(),
                1 => ch.to_uppercase().collect(),
                _ => {
                    if start_word { ch.to_uppercase().collect() } else { ch.to_lowercase().collect() }
                }
            };
            // Keep byte offsets stable: only take same-length conversions.
            if conv.len() == ch.len_utf8() { out.push_str(&conv) } else { out.push(ch) }
            start_word = !ch.is_alphanumeric();
        }
        p.text.replace_range(lo..hi, &out);
        p.touch();
    }
}

fn section_break(s: &mut App, next_page: bool) {
    let pos = s.ed.sel.focus.clone();
    if pos.story != Story::Body || pos.path.len() != 1 {
        return;
    }
    s.ed.checkpoint(EditKind::Other);
    let mut sect = (*s.ed.doc.section_at(pos.path[0] as usize).clone()).clone();
    sect.start = if next_page { SectionStart::NextPage } else { SectionStart::Continuous };
    let after = s.ed.doc.split_paragraph(&pos, false);
    let mut before = pos.path.clone();
    before[0] = after.path[0] - 1;
    if let Some(p) = s.ed.doc.para_mut(Story::Body, &before) {
        p.section = Some(Arc::new(sect));
    }
    s.ed.sel = Selection::caret(after);
}

/// Locates the position right after the reference to footnote/endnote `id` in the document body.
pub fn find_note_ref(doc: &Document, id: u32, endnote: bool) -> Option<Pos> {
    fn search_blocks(blocks: &[Block], prefix: &mut Vec<u32>, id: u32, endnote: bool) -> Option<Pos> {
        for (bi, b) in blocks.iter().enumerate() {
            prefix.push(bi as u32);
            match b {
                Block::Para(p) => {
                    for (oi, o) in p.objects.iter().enumerate() {
                        let matched = match o {
                            Inline::FootnoteRef(n) if !endnote && *n == id => true,
                            Inline::EndnoteRef(n) if endnote && *n == id => true,
                            _ => false,
                        };
                        if matched {
                            let off = p
                                .text
                                .match_indices(OBJ)
                                .nth(oi)
                                .map_or(p.len(), |(at, _)| (at + OBJ.len_utf8()).min(p.len()));
                            return Some(Pos {
                                story: Story::Body,
                                path: prefix.iter().copied().collect(),
                                offset: off as u32,
                            });
                        }
                    }
                }
                Block::Table(t) => {
                    for (ri, r) in t.rows.iter().enumerate() {
                        prefix.push(ri as u32);
                        for (ci, c) in r.cells.iter().enumerate() {
                            prefix.push(ci as u32);
                            if let Some(pos) = search_blocks(&c.blocks, prefix, id, endnote) {
                                return Some(pos);
                            }
                            prefix.pop();
                        }
                        prefix.pop();
                    }
                }
            }
            prefix.pop();
        }
        None
    }
    let mut path = Vec::new();
    search_blocks(&doc.body, &mut path, id, endnote)
}

fn footnote(s: &mut App) {
    let pos = s.ed.sel.focus.clone();
    if pos.story != Story::Body {
        return;
    }
    let id = s.ed.doc.footnotes.iter().map(|n| n.id).max().map_or(1, |m| m + 1);
    s.ed.checkpoint(EditKind::Other);
    let mark = Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() });
    let mut note = Paragraph::default();
    let num = Arc::new(CharProps { vert_align: Some(VertAlign::Super), size: Some(20), ..Default::default() });
    note.insert_object(0, Inline::FootnoteRef(id), &num);
    note.insert_str(note.len(), " ", &Arc::new(CharProps { size: Some(20), ..Default::default() }));
    note.mark = Arc::new(CharProps { size: Some(20), ..Default::default() });
    Arc::make_mut(&mut s.ed.doc.footnotes).push(Note { id, blocks: vec![Block::para(note)], mark: None });
    let after = s.ed.doc.insert_inline(&pos, Inline::FootnoteRef(id), &mark);
    let _ = after;
    // Continue typing in the note.
    let p = Pos { story: Story::Footnote(id), path: [0u32].into_iter().collect(), offset: 4 };
    s.ed.sel = Selection::caret(p);
}

fn endnote(s: &mut App) {
    let pos = s.ed.sel.focus.clone();
    if pos.story != Story::Body {
        return;
    }
    let id = s.ed.doc.endnotes.iter().map(|n| n.id).max().map_or(1, |m| m + 1);
    s.ed.checkpoint(EditKind::Other);
    let mark = Arc::new(CharProps { vert_align: Some(VertAlign::Super), ..Default::default() });
    let mut note = Paragraph::default();
    let num = Arc::new(CharProps { vert_align: Some(VertAlign::Super), size: Some(20), ..Default::default() });
    note.insert_object(0, Inline::EndnoteRef(id), &num);
    note.insert_str(note.len(), " ", &Arc::new(CharProps { size: Some(20), ..Default::default() }));
    note.mark = Arc::new(CharProps { size: Some(20), ..Default::default() });
    Arc::make_mut(&mut s.ed.doc.endnotes).push(Note { id, blocks: vec![Block::para(note)], mark: None });
    let _ = s.ed.doc.insert_inline(&pos, Inline::EndnoteRef(id), &mark);
    // Continue typing in the endnote.
    let p = Pos { story: Story::Endnote(id), path: [0u32].into_iter().collect(), offset: 4 };
    s.ed.sel = Selection::caret(p);
}

/// Edits (creating if needed) the default header or footer of the caret's section.
pub fn edit_header_footer(s: &mut App, kind: HfKind) {
    let existing = {
        let sect = &s.ed.doc.final_section;
        match kind {
            HfKind::Header => sect.headers.default,
            HfKind::Footer => sect.footers.default,
        }
    };
    let idx = match existing {
        Some(i) => i,
        None => {
            s.ed.checkpoint(EditKind::Other);
            let hfs = Arc::make_mut(&mut s.ed.doc.header_footers);
            hfs.push(HeaderFooter { kind, blocks: vec![Block::para(Paragraph::default())] });
            let i = (hfs.len() - 1) as u32;
            let sect = Arc::make_mut(&mut s.ed.doc.final_section);
            match kind {
                HfKind::Header => sect.headers.default = Some(i),
                HfKind::Footer => sect.footers.default = Some(i),
            }
            i
        }
    };
    let p = s.ed.doc.story_start(Story::HeaderFooter(idx));
    s.ed.sel = Selection::caret(p);
}

fn page_numbers(s: &mut App, footer: bool, x_of_y: bool) {
    edit_header_footer(s, if footer { HfKind::Footer } else { HfKind::Header });
    let pos = s.ed.doc.story_end(s.ed.sel.focus.story);
    s.ed.checkpoint(EditKind::Other);
    s.ed.doc.format_paras(&pos, &pos, &|p| p.align = Some(Align::Right));
    let props = s.ed.doc.para_at(&pos).map(|p| p.props_at(pos.off())).unwrap_or_default();
    let total = s.layout.pages.len().max(1).to_string();
    let end = if x_of_y {
        let p1 = s.ed.doc.insert_text(&pos, "Page ", &props);
        let p2 = s.ed.doc.insert_inline(&p1, Inline::Field(Field { kind: FieldKind::Page, instr: "PAGE".into(), result: "1".into() , form: None }), &props);
        let p3 = s.ed.doc.insert_text(&p2, " of ", &props);
        s.ed.doc.insert_inline(&p3, Inline::Field(Field { kind: FieldKind::NumPages, instr: "NUMPAGES".into(), result: total.into() , form: None }), &props)
    } else {
        s.ed.doc.insert_inline(&pos, Inline::Field(Field { kind: FieldKind::Page, instr: "PAGE".into(), result: "1".into() , form: None }), &props)
    };
    s.ed.sel = Selection::caret(end);
}

fn toc_blocks(s: &App, with_page_numbers: bool) -> Vec<Block> {
    let text_w = caret_section(s).text_width().max(1440);
    let mut blocks = Vec::new();
    for (i, b) in s.ed.doc.body.iter().enumerate() {
        let Some(hp) = b.as_para() else { continue };
        let r = s.ed.doc.styles.resolve_para(&hp.props, &s.ed.doc.numbering);
        let Some(l) = r.outline_level.filter(|l| *l < 3) else { continue };
        let t = hp.plain_text();
        if t.trim().is_empty() {
            continue;
        }
        let path: Path = [i as u32].into_iter().collect();
        let pg_num = s
            .layout
            .heading_pages
            .get(&path)
            .and_then(|&pi| s.layout.pages.get(pi as usize).map(|pg| pg.number).or(Some(pi + 1)))
            .unwrap_or(1);
        let mut p = Paragraph::default();
        p.props.indent_left = Some(360 * l as i32);
        p.props.space_after = Some(60);
        if with_page_numbers {
            p.props.tabs = Some(vec![TabStop { pos: text_w, align: TabAlign::Right, leader: TabLeader::Dot }].into());
        }
        let link = Arc::new(CharProps { link: Some(format!("#{t}").into()), style: Some("Hyperlink".into()), ..Default::default() });
        p.insert_str(0, &t, &link);
        if with_page_numbers {
            let plain = Arc::new(CharProps { link: Some(format!("#{t}").into()), ..Default::default() });
            p.insert_str(p.len(), &format!("\t{pg_num}"), &plain);
        }
        blocks.push(Block::para(p));
    }
    blocks
}

fn is_toc_para(p: &Paragraph) -> bool {
    let has_anchor = p.runs.first().is_some_and(|r| r.props.link.as_deref().is_some_and(|u| u.starts_with('#')));
    if !has_anchor {
        return false;
    }
    p.props.tabs.as_deref().is_some_and(|ts| ts.iter().any(|t| t.leader == TabLeader::Dot))
        || p.runs.iter().all(|r| r.props.link.as_deref().is_some_and(|u| u.starts_with('#')))
}

/// Inserts a table of contents: one linked paragraph per heading, optionally with dot leaders and
/// right-aligned page numbers.
fn insert_toc(s: &mut App, with_page_numbers: bool) {
    let blocks = toc_blocks(s, with_page_numbers);
    if blocks.is_empty() {
        s.toast("Add headings (Format → Paragraph styles) to build a table of contents.");
        return;
    }
    s.ed.checkpoint(EditKind::Other);
    s.ed.paste_blocks(blocks);
}

/// Refreshes the table of contents around the caret (or the first TOC block in the document).
fn update_toc(s: &mut App) {
    let body = &s.ed.doc.body;
    let caret_i = if s.ed.sel.focus.story == Story::Body && s.ed.sel.focus.path.len() == 1 {
        Some(s.ed.sel.focus.path[0] as usize)
    } else {
        None
    };
    let anchor = caret_i
        .filter(|&i| body.get(i).and_then(Block::as_para).is_some_and(is_toc_para))
        .or_else(|| body.iter().position(|b| b.as_para().is_some_and(is_toc_para)));
    let Some(mid) = anchor else {
        insert_toc(s, true);
        return;
    };
    let mut start = mid;
    while start > 0 && body[start - 1].as_para().is_some_and(is_toc_para) {
        start -= 1;
    }
    let mut end = mid + 1;
    while end < body.len() && body[end].as_para().is_some_and(is_toc_para) {
        end += 1;
    }
    let with_pages = body[start].as_para().is_some_and(|p| p.props.tabs.as_deref().is_some_and(|ts| ts.iter().any(|t| t.leader == TabLeader::Dot)));
    let blocks = toc_blocks(s, with_pages);
    if blocks.is_empty() {
        s.toast("No headings found to update table of contents.");
        return;
    }
    s.ed.checkpoint(EditKind::Other);
    s.ed.doc.body.splice(start..end, blocks);
    s.ed.sel = Selection::caret(Pos { story: Story::Body, path: [start as u32].into_iter().collect(), offset: 0 });
    s.toast("Table of contents updated");
}

/// The selected table cells: table path, and the (row, grid column) corners, ordered.
fn cell_rect(s: &App) -> Option<(Story, Path, (usize, usize), (usize, usize))> {
    let (a, b) = (s.ed.sel.start().clone(), s.ed.sel.end().clone());
    let (ta, ra, ca) = Document::enclosing_table(&a.path)?;
    let (tb, rb, cb) = Document::enclosing_table(&b.path).filter(|(t, _, _)| *t == ta).unwrap_or((ta.clone(), ra, ca));
    let t = s.ed.doc.table(a.story, &ta)?;
    let ga = *t.cell_cols(ra).get(ca)?;
    let gb = *t.cell_cols(rb).get(cb)?;
    let gb_end = gb + t.rows[rb].cells.get(cb).map_or(1, |c| c.span()) - 1;
    Some((a.story, tb, (ra.min(rb), ga.min(gb)), (ra.max(rb), gb_end.max(ga))))
}

/// Merges the selected cells into one (spanning columns, and rows by vertical merge).
fn merge_cells(s: &mut App) {
    let Some((story, tpath, (r0, g0), (r1, g1))) = cell_rect(s) else {
        s.toast("Select cells in a table to merge them.");
        return;
    };
    if r0 == r1 && g0 == g1 {
        s.toast("Select more than one cell to merge.");
        return;
    }
    s.ed.checkpoint(EditKind::Other);
    if let Some(p) = s.ed.doc.merge_cells(story, &tpath, (r0, g0), (r1, g1)) {
        s.ed.sel = Selection::caret(p);
    }
}

/// Splits the merged cell at the caret back into single cells.
fn unmerge_cells(s: &mut App) {
    let pos = s.ed.sel.focus.clone();
    let Some((tpath, r, c)) = Document::enclosing_table(&pos.path) else { return };
    s.ed.checkpoint(EditKind::Other);
    s.ed.doc.unmerge_cell(pos.story, &tpath, r, c);
}

/// The grid column widths (twips) of a table, from the file or as laid out.
pub fn table_grid(s: &App, story: Story, tpath: &Path) -> Vec<i32> {
    let Some(t) = s.ed.doc.table(story, tpath) else { return Vec::new() };
    let ncols = t.rows.iter().map(|r| r.cells.iter().map(|c| c.span()).sum::<usize>()).max().unwrap_or(0);
    if t.grid.len() == ncols {
        return t.grid.clone();
    }
    s.layout.tables.iter().find(|tb| &tb.path == tpath).map(|tb| tb.widths()).unwrap_or_default()
}

fn open_table_dialog(s: &mut App, tx: &mut Tx) {
    let Some((story, tpath, (r0, g0), (r1, g1))) = cell_rect(s) else {
        s.toast("Put the cursor in a table first.");
        return;
    };
    let grid = table_grid(s, story, &tpath);
    let Some(t) = s.ed.doc.table(story, &tpath) else { return };
    // A value shared by all the selected items, or blank.
    fn same<T: PartialEq + Copy>(mut it: impl Iterator<Item = T>) -> Option<T> {
        let first = it.next()?;
        it.all(|v| v == first).then_some(first)
    }
    let inches = |tw: i32| format!("{:.2}", tw as f32 / 1440.0);
    let col_w = same(grid.iter().skip(g0).take(g1 + 1 - g0).copied()).map(inches).unwrap_or_default();
    let row_h = same((r0..=r1).map(|r| t.rows[r].props.height.map(|h| h.0))).flatten().map(inches).unwrap_or_default();
    let m = &t.props.cell_margins;
    let pad = m.left.or(m.top).map(|v| format!("{}", units::twips_to_pt(v))).unwrap_or_else(|| "5.4".into());
    let indent = inches(t.props.indent.unwrap_or(0));
    let mut cells = Vec::new();
    for r in r0..=r1 {
        for (i, &g) in t.cell_cols(r).iter().enumerate() {
            if g >= g0 && g <= g1 {
                cells.push(t.rows[r].cells[i].props.v_align);
            }
        }
    }
    let b = t.props.borders.as_ref().and_then(|b| b.top.or(b.left));
    let border = b.map(|b| (if b.style == BorderStyle::None { 0 } else { b.size }, b.color));
    let v_align = same(cells.into_iter());
    let initial = [col_w, row_h, pad, indent];
    s.table_dialog = crate::state::TableDialog {
        fields: initial.clone().map(TextEdit::new),
        initial,
        border,
        border_set: false,
        v_align,
        initial_v_align: v_align,
        align: Some(t.props.align.unwrap_or(Align::Left)),
    };
    s.dialog = Some(Dialog::TableProps);
    tx.focus("tp-col", true);
}

/// Applies the table properties dialog to the selected cells and their table.
pub fn apply_table_dialog(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
    tx.blur();
    let Some((story, tpath, (r0, g0), (r1, g1))) = cell_rect(s) else { return };
    let d = s.table_dialog.clone();
    let changed = |i: usize| d.fields[i].text.trim() != d.initial[i].trim();
    let num = |i: usize, max: f32| d.fields[i].text.trim().trim_end_matches(['"', 'i', 'n', 'p', 't']).trim().parse::<f32>().ok().filter(|v| (0.0..=max).contains(v));
    let tw = |inches: f32| (inches * 1440.0).round() as i32;
    let mut grid = table_grid(s, story, &tpath);
    let text_w = s.ed.doc.final_section.text_width();
    s.ed.now = s.now;
    s.ed.checkpoint(EditKind::Other);
    let Some(t) = s.ed.doc.table_mut(story, &tpath) else { return };
    if changed(0)
        && let Some(w) = num(0, 22.0).filter(|w| *w >= 0.1)
        && !grid.is_empty()
    {
        let old_total: i32 = grid.iter().sum();
        for g in g0..=g1.min(grid.len() - 1) {
            grid[g] = tw(w);
        }
        // A table growing past the text width takes the excess from the other columns.
        let limit = old_total.max(text_w);
        let excess = grid.iter().sum::<i32>() - limit;
        let others: i32 = grid.iter().enumerate().filter(|(g, _)| *g < g0 || *g > g1).map(|(_, w)| *w).sum();
        if excess > 0 && others > 0 {
            let k = ((others - excess) as f32 / others as f32).max(0.0);
            for (g, gw) in grid.iter_mut().enumerate() {
                if g < g0 || g > g1 {
                    *gw = ((*gw as f32 * k).round() as i32).max(432);
                }
            }
        }
        t.grid = grid.clone();
        // Cell widths follow the grid; a fixed-width table its total.
        sync_cell_widths(t);
        if matches!(t.props.width.kind, WidthType::Dxa | WidthType::Pct) {
            t.props.width = TblWidth { w: grid.iter().sum(), kind: WidthType::Dxa };
        }
    }
    if changed(1) {
        let h = num(1, 22.0).filter(|h| *h > 0.0).map(|h| (tw(h), HeightRule::AtLeast));
        for r in r0..=r1.min(t.rows.len() - 1) {
            t.rows[r].props.height = h;
        }
    }
    if changed(2)
        && let Some(p) = num(2, 72.0)
    {
        let v = Some(units::pt_to_twips(p));
        t.props.cell_margins = Margins { top: v, left: v, bottom: v, right: v };
    }
    if changed(3)
        && let Some(i) = num(3, 22.0)
    {
        t.props.indent = Some(tw(i));
    }
    if d.align != Some(t.props.align.unwrap_or(Align::Left)) {
        t.props.align = d.align;
    }
    if d.border_set
        && let Some((w, c)) = d.border
    {
        let b = if w == 0 { Border { style: BorderStyle::None, size: 0, space: 0, color: Color::Auto } } else { Border { color: c, ..Border::single(w, Rgb(0)) } };
        t.props.borders = Some(Borders { top: Some(b), left: Some(b), bottom: Some(b), right: Some(b), between: Some(b), inside_v: Some(b), ..Default::default() });
        for row in &mut t.rows {
            for cell in &mut row.cells {
                cell.props.borders = Borders::default();
            }
        }
    }
    if let Some(v) = d.v_align.filter(|_| d.v_align != d.initial_v_align) {
        for r in r0..=r1.min(t.rows.len() - 1) {
            let cols = t.cell_cols(r);
            for (i, &g) in cols.iter().enumerate() {
                if g >= g0 && g <= g1 {
                    let p = &mut t.rows[r].cells[i].props;
                    (p.v_align, p.own_top) = (v, v == VAlign::Top);
                }
            }
        }
    }
    t.touch();
    s.after_edit(tx);
}

/// Applies Header & footer options to the caret's section (and odd/even to the document). Odd
/// and even pages start with an empty even header and footer when the section has none.
pub fn apply_hf_dialog(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
    tx.blur();
    let d = s.hf_dialog.clone();
    let parse = |t: &TextEdit| t.text.trim().trim_end_matches(['"', 'i', 'n']).trim().parse::<f32>().ok().filter(|v| (0.0..=5.0).contains(v)).map(|v| (v * 1440.0).round() as i32);
    let (head, foot) = (parse(&d.margins[0]), parse(&d.margins[1]));
    s.ed.now = s.now;
    s.ed.checkpoint(EditKind::Other);
    let i = s.ed.sel.focus.path.first().copied().unwrap_or(0) as usize;
    let mut new_even: (Option<u32>, Option<u32>) = (None, None);
    if d.odd_even && !s.ed.doc.settings.even_and_odd_headers {
        let sect = s.ed.doc.section_at(i.min(s.ed.doc.body.len().saturating_sub(1))).clone();
        let hfs = Arc::make_mut(&mut s.ed.doc.header_footers);
        if sect.headers.even.is_none() && sect.headers.default.is_some() {
            hfs.push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(Paragraph::default())] });
            new_even.0 = Some((hfs.len() - 1) as u32);
        }
        if sect.footers.even.is_none() && sect.footers.default.is_some() {
            hfs.push(HeaderFooter { kind: HfKind::Footer, blocks: vec![Block::para(Paragraph::default())] });
            new_even.1 = Some((hfs.len() - 1) as u32);
        }
    }
    crate::chrome::set_section(s, i, |sect| {
        if let Some(h) = head {
            sect.header_dist = h;
        }
        if let Some(f) = foot {
            sect.footer_dist = f;
        }
        sect.title_page = d.first;
        if new_even.0.is_some() {
            sect.headers.even = new_even.0;
        }
        if new_even.1.is_some() {
            sect.footers.even = new_even.1;
        }
    });
    Arc::make_mut(&mut s.ed.doc.settings).even_and_odd_headers = d.odd_even;
    s.after_edit(tx);
}

fn is_math(o: &Inline) -> bool {
    matches!(o, Inline::Opaque(x) if x.starts_with("<m:oMath"))
}

/// The equation selected, or right beside the caret: its object's position.
pub fn equation_at(s: &App) -> Option<Pos> {
    let (a, b) = (s.ed.sel.start(), s.ed.sel.end());
    let p = s.ed.doc.para_at(a)?;
    let at = |off: usize| p.object_index(off).and_then(|i| p.objects.get(i)).is_some_and(is_math).then(|| a.at(off));
    if a.path == b.path && b.off() == a.off() + OBJ.len_utf8() {
        return at(a.off());
    }
    if !s.ed.sel.is_collapsed() {
        return None;
    }
    let off = a.off();
    at(off).or_else(|| p.text[..off].chars().next_back().filter(|c| *c == OBJ).and_then(|c| at(off - c.len_utf8())))
}

/// Inserts the typed equation, or puts it in place of the one being edited.
pub fn apply_equation(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
    tx.blur();
    let src = s.equation.text.trim().to_owned();
    if src.is_empty() {
        return;
    }
    let xml: Arc<str> = quire_formats::omml::from_latex(&src).into();
    s.ed.now = s.now;
    match s.equation_target.take() {
        Some(pos) => {
            s.ed.checkpoint(EditKind::Other);
            if let Some(p) = s.ed.doc.para_mut(pos.story, &pos.path)
                && let Some(i) = p.object_index(pos.off())
                && let Some(o) = p.objects.get_mut(i)
            {
                *o = Inline::Opaque(xml);
                p.touch();
            }
        }
        None => s.ed.insert_inline(Inline::Opaque(xml)),
    }
    s.after_edit(tx);
}

/// Opens the shape/text box editor dialog for the shape at `(pos, part_idx)`.
pub fn edit_shape_text(s: &mut App, pos: Pos, part_idx: usize, tx: &mut Tx) {
    // Double-clicking a chart opens the chart data editor instead of plain text box editing.
    let chart_data = s
        .ed
        .doc
        .para_at(&pos)
        .and_then(|p| p.object_index(pos.off()).and_then(|i| p.objects.get(i)))
        .and_then(|o| match o {
            Inline::Shape(d) => d.chart_data.clone(),
            _ => None,
        });
    if let Some(cd) = chart_data {
        let kind = match &*cd.kind {
            "bar" => 1,
            "line" => 2,
            "pie" => 3,
            _ => 0,
        };
        let fmt_ser = |idx: usize| -> (TextEdit, TextEdit) {
            match cd.series.get(idx) {
                Some((n, vals)) => {
                    let vs: Vec<String> = vals.iter().map(|v| format!("{v}")).collect();
                    (TextEdit::new(n.clone()), TextEdit::new(vs.join(", ")))
                }
                None => (TextEdit::new(""), TextEdit::new("")),
            }
        };
        s.chart_target = Some(pos);
        s.chart_dialog = crate::state::ChartDialog {
            kind,
            title: TextEdit::new(cd.title),
            categories: TextEdit::new(cd.categories.join(", ")),
            series: [fmt_ser(0), fmt_ser(1), fmt_ser(2)],
        };
        s.dialog = Some(Dialog::InsertChart);
        tx.focus("chart-title", true);
        return;
    }
    let existing = s
        .ed
        .doc
        .para_at(&pos)
        .and_then(|p| p.object_index(pos.off()).and_then(|i| p.objects.get(i)))
        .and_then(|o| match o {
            Inline::Shape(d) => d.parts.get(part_idx).map(|part| {
                part.text
                    .iter()
                    .filter_map(|b| b.as_para().map(|p| p.plain_text()))
                    .collect::<Vec<_>>()
                    .join("\n")
            }),
            _ => None,
        })
        .unwrap_or_default();
    s.ed.select_object(&pos);
    s.shape_text = TextEdit::new(existing);
    s.shape_target = Some((pos, part_idx));
    s.inline_shape_edit = true;
    s.dialog = None;
    tx.focus("inline-shape-edit", true);
}

/// Cancels direct on-canvas shape text editing without modifying the shape.
pub fn cancel_shape_edit(s: &mut App, tx: &mut Tx) {
    s.inline_shape_edit = false;
    s.shape_target = None;
    s.dialog = None;
    tx.blur();
}

/// Applies the edited text to the target shape/text box, or inserts a new text box.
pub fn apply_insert_shape(s: &mut App, tx: &mut Tx) {
    const PRSTS: &[&str] = &["rect", "roundRect", "ellipse", "diamond", "rightArrow", "star5", "wedgeRoundRectCallout", "line"];
    let d = &s.shape_dialog;
    let prst = PRSTS.get(d.kind).copied().unwrap_or("rect");
    let w_pt = (d.width.text.trim().parse::<f32>().unwrap_or(2.5).clamp(0.3, 8.0)) * 72.0;
    let h_pt = (d.height.text.trim().parse::<f32>().unwrap_or(1.2).clamp(0.2, 8.0)) * 72.0;
    let shape = quire_formats::docx::preset_shape(prst, d.label.text.trim(), w_pt, h_pt, d.fill, d.stroke, 1.0);
    s.ed.now = s.now;
    s.ed.insert_inline(Inline::Shape(Arc::new(shape)));
    s.dialog = None;
    tx.blur();
    s.after_edit(tx);
}

pub fn apply_insert_chart(s: &mut App, tx: &mut Tx) {
    const KINDS: &[&str] = &["col", "bar", "line", "pie"];
    let d = &s.chart_dialog;
    let kind = KINDS.get(d.kind).copied().unwrap_or("col");
    let cats: Vec<String> = d.categories.text.split(',').map(|c| c.trim().to_owned()).filter(|c| !c.is_empty()).collect();
    let cats = if cats.is_empty() { vec!["A".into(), "B".into(), "C".into()] } else { cats };
    let mut series: Vec<(String, Vec<f64>)> = Vec::new();
    for (i, (name, vals)) in d.series.iter().enumerate() {
        let nums: Vec<f64> = vals.text.split(',').filter_map(|v| v.trim().parse::<f64>().ok()).collect();
        if !nums.is_empty() {
            let n = name.text.trim();
            series.push((if n.is_empty() { format!("Series {}", i + 1) } else { n.to_owned() }, nums));
        }
    }
    if series.is_empty() {
        series.push(("Series 1".into(), vec![10.0, 20.0, 15.0]));
    }
    let title = d.title.text.trim().to_owned();
    s.ed.now = s.now;
    if let Some(pos) = s.chart_target.take() {
        s.ed.update_shape(&pos, |dr| {
            quire_formats::docx::update_chart_drawing(dr, kind, &title, &cats, &series);
        });
    } else {
        let chart = quire_formats::docx::chart_drawing(kind, &title, &cats, &series, 380.0, 220.0);
        s.ed.insert_inline(Inline::Shape(Arc::new(chart)));
    }
    s.dialog = None;
    tx.blur();
    s.after_edit(tx);
}

pub fn apply_shape_text(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
    s.inline_shape_edit = false;
    tx.blur();
    let txt = s.shape_text.text.clone();
    s.ed.now = s.now;
    match s.shape_target.take() {
        Some((pos, part_idx)) => {
            s.ed.update_shape(&pos, |d| {
                quire_formats::docx::set_shape_text(d, part_idx, &txt);
            });
            s.ed.select_object(&pos);
        }
        None => {
            let trimmed = txt.trim();
            if trimmed.is_empty() {
                return;
            }
            let lines = trimmed.lines().count().max(1) as f32;
            let h = (lines * 18.0 + 18.0).max(48.0);
            let tb = quire_formats::docx::text_box(trimmed, 216.0, h);
            s.ed.insert_inline(Inline::Shape(Arc::new(tb)));
        }
    }
    s.after_edit(tx);
}

/// Where the document's watermarks are: their object positions in the headers.
pub fn watermarks(doc: &Document) -> Vec<Pos> {
    let mut out = Vec::new();
    for i in 0..doc.header_footers.len() {
        let story = Story::HeaderFooter(i as u32);
        for path in doc.para_paths(story) {
            let Some(p) = doc.para(story, &path) else { continue };
            for ((off, _), o) in p.text.match_indices(OBJ).zip(p.objects.iter()) {
                if let Inline::Shape(d) = o
                    && quire_formats::docx::is_watermark(d)
                {
                    out.push(Pos::new(story, path.clone(), off));
                }
            }
        }
    }
    out
}

/// Replaces the document's watermark with the dialog's (none when its text is empty): in every
/// header of the document's last section, making a default header if it has none.
pub fn apply_watermark(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
    tx.blur();
    let d = s.watermark_dialog.clone();
    s.ed.now = s.now;
    s.ed.checkpoint(EditKind::Other);
    for pos in watermarks(&s.ed.doc).into_iter().rev() {
        let end = pos.at(pos.off() + OBJ.len_utf8());
        s.ed.doc.delete_range(&pos, &end);
    }
    let text = d.text.text.trim().to_owned();
    if !text.is_empty() {
        let width = units::twips_to_pt(s.ed.doc.final_section.text_width()) * if d.diagonal { 1.0 } else { 0.9 };
        if let Some(mark) = quire_formats::docx::watermark(&text, "Calibri", d.color.unwrap_or(Rgb(0xC0C0C0)).0, d.opacity, d.diagonal, width) {
            let mark = Arc::new(mark);
            if s.ed.doc.final_section.headers.default.is_none() {
                let hfs = Arc::make_mut(&mut s.ed.doc.header_footers);
                hfs.push(HeaderFooter { kind: HfKind::Header, blocks: vec![Block::para(Paragraph::default())] });
                let i = (hfs.len() - 1) as u32;
                Arc::make_mut(&mut s.ed.doc.final_section).headers.default = Some(i);
            }
            let h = &s.ed.doc.final_section.headers;
            let mut ids: Vec<u32> = [h.default, h.first, h.even].into_iter().flatten().collect();
            ids.dedup();
            for i in ids {
                let pos = s.ed.doc.story_start(Story::HeaderFooter(i));
                let props = s.ed.doc.para_at(&pos).map(|p| p.props_at(0)).unwrap_or_default();
                s.ed.doc.insert_inline(&pos, Inline::Shape(mark.clone()), &props);
            }
        }
    }
    // The caret stays where it was, but may now be off by the removed objects.
    let start = s.ed.doc.story_start(Story::Body);
    if !matches!(s.ed.sel.focus.story, Story::Body) || s.ed.doc.para_at(&s.ed.sel.focus).is_none() {
        s.ed.sel = Selection::caret(start);
    }
    s.after_edit(tx);
}

/// Each cell's width from the grid columns it spans.
fn sync_cell_widths(t: &mut Table) {
    let grid = t.grid.clone();
    for r in 0..t.rows.len() {
        let cols = t.cell_cols(r);
        for (ci, &c0) in cols.iter().enumerate() {
            let span = t.rows[r].cells[ci].span();
            let w: i32 = grid[c0.min(grid.len())..(c0 + span).min(grid.len())].iter().sum();
            t.rows[r].cells[ci].props.width = TblWidth { w, kind: WidthType::Dxa };
        }
    }
}

/// Discovers CUPS printer queues via `lpstat -a` and the default queue via `lpstat -d`.
fn list_printers() -> (Vec<String>, Option<String>) {
    let mut printers = Vec::new();
    if let Ok(out) = std::process::Command::new("lpstat").arg("-a").output()
        && out.status.success()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some(name) = line.split_whitespace().next()
                && !name.is_empty()
            {
                printers.push(name.to_owned());
            }
        }
    }
    let default = std::process::Command::new("lpstat")
        .arg("-d")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .find_map(|l| l.split_once(':').map(|(_, v)| v.trim().to_owned()))
                .filter(|s| !s.is_empty())
        });
    (printers, default)
}

/// Parses a 1-based page range like `"1-3, 5, 8-10"` into 0-based page indices.
pub fn parse_page_range(spec: &str, total: usize) -> Result<Vec<usize>, String> {
    if total == 0 {
        return Err("Document has no pages.".into());
    }
    let mut out = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((a, b)) = part.split_once('-') {
            let lo: usize = a.trim().parse().map_err(|_| format!("Invalid page number “{}”.", a.trim()))?;
            let hi: usize = b.trim().parse().map_err(|_| format!("Invalid page number “{}”.", b.trim()))?;
            if lo == 0 || hi == 0 || lo > hi || hi > total {
                return Err(format!("Page range “{part}” is outside 1–{total}."));
            }
            for p in lo..=hi {
                out.push(p - 1);
            }
        } else {
            let p: usize = part.parse().map_err(|_| format!("Invalid page number “{part}”."))?;
            if p == 0 || p > total {
                return Err(format!("Page {p} is outside 1–{total}."));
            }
            out.push(p - 1);
        }
    }
    if out.is_empty() {
        return Err("Enter at least one page number.".into());
    }
    Ok(out)
}

/// Runs the Print dialog's action: submits to a CUPS printer via `lpr`, saves as PDF, or opens
/// in the system PDF viewer.
pub fn execute_print(s: &mut App, tx: &mut Tx) {
    use crate::state::{PrintDuplex, PrintPages};
    let total = s.layout.pages.len();
    let pages: Option<Vec<usize>> = match s.print_dialog.pages {
        PrintPages::All => None,
        PrintPages::Current => {
            let cur = s.layout.caret(&s.ed.sel.focus, s.caret_page).map_or(0, |(p, _, _, _)| p as usize);
            Some(vec![cur.min(total.saturating_sub(1))])
        }
        PrintPages::Custom => match parse_page_range(&s.print_dialog.range.text, total) {
            Ok(v) => Some(v),
            Err(e) => {
                s.toast(e);
                return;
            }
        },
    };
    let copies: u32 = s.print_dialog.copies.text.trim().parse().unwrap_or(1).clamp(1, 99);
    let dest = s.print_dialog.dest;
    let n_printers = s.print_dialog.printers.len();
    let duplex = s.print_dialog.duplex;
    s.dialog = None;

    if dest == n_printers {
        // Save as PDF.
        let mut opts = FileDialogOptions::new().filter("PDF", &["pdf"]);
        opts.file_name = Some(format!("{}.pdf", s.title.text.trim().replace(['/', '\\'], "-")));
        opts.directory = s.path.as_ref().and_then(|p| p.parent()).map(PathBuf::from);
        tx.save_file(opts, move |s: &mut App, r, _| {
            if let Ok(Some(path)) = r {
                match s.export_pdf_pages(&path, pages.as_deref()) {
                    Ok(()) => s.toast(format!("Exported {}", path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())),
                    Err(e) => s.dialog = Some(Dialog::Error(e)),
                }
            }
        });
        return;
    }

    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let name: String = s.title.text.trim().chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
    let path = dir.join(format!("{}.pdf", if name.is_empty() { "document" } else { &name }));
    if let Err(e) = s.export_pdf_pages(&path, pages.as_deref()) {
        s.dialog = Some(Dialog::Error(e));
        return;
    }

    if dest > n_printers {
        // Open in PDF viewer.
        if tx.open_path(&path).is_err() {
            s.dialog = Some(Dialog::Error(format!("Saved {} but couldn't open a viewer to print it.", path.display())));
        }
        return;
    }

    // Print directly via CUPS `lpr`.
    let printer = s.print_dialog.printers[dest].clone();
    let mut cmd = std::process::Command::new("lpr");
    cmd.arg("-P").arg(&printer).arg("-#").arg(copies.to_string());
    let sides = match duplex {
        PrintDuplex::OneSided => "one-sided",
        PrintDuplex::LongEdge => "two-sided-long-edge",
        PrintDuplex::ShortEdge => "two-sided-short-edge",
    };
    cmd.arg("-o").arg(format!("sides={sides}"));
    const CUPS_MEDIA: &[Option<&str>] = &[None, Some("Letter"), Some("Legal"), Some("A4"), Some("A5")];
    if let Some(Some(m)) = CUPS_MEDIA.get(s.print_dialog.media) {
        cmd.arg("-o").arg(format!("media={m}"));
    }
    cmd.arg(&path);
    match cmd.output() {
        Ok(o) if o.status.success() => {
            let count = pages.as_ref().map_or(total, Vec::len);
            s.toast(format!("Sent {count} page{} to {printer}", if count == 1 { "" } else { "s" }));
        }
        Ok(o) => {
            let msg = String::from_utf8_lossy(&o.stderr).trim().to_owned();
            s.dialog = Some(Dialog::Error(if msg.is_empty() { format!("Printing to {printer} failed.") } else { msg }));
        }
        Err(e) => {
            s.dialog = Some(Dialog::Error(format!("Couldn't run lpr: {e}")));
        }
    }
}

/// Sets the background of the selected cells (or the caret's).
fn cell_color(s: &mut App, color: Option<Rgb>) {
    let Some((story, tpath, (r0, g0), (r1, g1))) = cell_rect(s) else {
        s.toast("Put the cursor in a table first.");
        return;
    };
    s.ed.checkpoint(EditKind::Other);
    let Some(t) = s.ed.doc.table_mut(story, &tpath) else { return };
    for r in r0..=r1 {
        let cols = t.cell_cols(r);
        for (i, &g) in cols.iter().enumerate() {
            if g >= g0 && g <= g1 {
                t.rows[r].cells[i].props.shading = Some(color);
                t.rows[r].cells[i].props.shade_pattern = None;
                without_shading(&mut t.rows[r].cells[i].props.extra);
            }
        }
    }
    t.touch();
}

/// Applies picked-up formatting (paint format) to the selection, or the word at the caret.
/// The formatting at the caret (or the selection's first character) and its paragraph style.
fn caret_format(s: &App) -> (Arc<CharProps>, Option<Arc<str>>) {
    let props = s.ed.doc.para_at(s.ed.sel.start()).map(|p| p.props_at(if s.ed.sel.is_collapsed() { s.ed.sel.focus.off() } else { s.ed.sel.start().off() + 1 }.min(p.len()))).unwrap_or_default();
    let style = s.ed.doc.para_at(s.ed.sel.start()).and_then(|p| p.props.style.clone());
    (props, style)
}

/// Writes the document to `path` without making it the document's file.
pub fn save_copy(s: &App, path: &std::path::Path) -> Result<(), String> {
    let fmt = quire_formats::SaveFormat::from_name(&path.to_string_lossy()).unwrap_or(quire_formats::SaveFormat::Docx);
    let bytes = quire_formats::save(&s.ed.doc, fmt).map_err(|e| format!("Couldn't save: {e}"))?;
    std::fs::write(path, bytes).map_err(|e| format!("Couldn't write {}: {e}", path.display()))
}

/// Swaps the selected image's picture for the one in `path`, keeping its width and placement.
pub fn replace_image_file(s: &mut App, path: &std::path::Path) -> Result<(), String> {
    let (pos, _) = s.ed.selected_image().ok_or("Select an image first.")?;
    let bytes = std::fs::read(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_else(|| "png".into());
    let (w, h) = if ext == "svg" { svg_size(&bytes) } else { image_size(&bytes) }.ok_or("That file isn't a picture Quire can read.")?;
    let (ext, mime) = image_mime(&ext);
    let media = s.ed.doc.add_media(ext, mime, bytes.into());
    s.ed.checkpoint(EditKind::Other);
    s.ed.update_image(&pos, |img| {
        let cy = (img.cx as f64 * h as f64 / w.max(1) as f64).round() as quire_model::units::Emu;
        img.set_size(img.cx, cy);
        img.media = media;
        img.set_crop([0.0; 4]);
        img.source_xml = None;
    });
    s.preload_images();
    Ok(())
}

/// Splits the caret's cell into two columns: a new grid column beside it, which every other row
/// spans.
fn split_cell(s: &mut App) {
    let pos = s.ed.sel.focus.clone();
    let Some((tpath, r, c)) = Document::enclosing_table(&pos.path) else {
        s.toast("Put the cursor in a table first.");
        return;
    };
    let story = pos.story;
    let grid = table_grid(s, story, &tpath);
    let Some(t) = s.ed.doc.table(story, &tpath) else { return };
    let cols = t.cell_cols(r);
    let Some(&g) = cols.get(c) else { return };
    let span = t.rows[r].cells.get(c).map_or(1, |cell| cell.span());
    // The new grid column goes after the cell's last one.
    let last = g + span - 1;
    let rows = t.rows.len();
    s.ed.checkpoint(EditKind::Other);
    s.ed.doc.insert_column(story, &tpath, last, true);
    if let Some(t) = s.ed.doc.table_mut(story, &tpath) {
        if grid.len() > last {
            let w = grid[last];
            let mut g2 = grid.clone();
            g2[last] = w / 2;
            g2.insert(last + 1, w - w / 2);
            t.grid = g2;
            sync_cell_widths(t);
        }
        t.touch();
    }
    for row in 0..rows {
        if row != r {
            let _ = s.ed.doc.merge_cells(story, &tpath, (row, last), (row, last + 1));
        }
    }
    s.ed.sel = Selection::caret(s.ed.doc.clamp(&pos));
}

/// Selects the next misspelled word after the selection (wrapping to the top once), for the
/// spelling dialog; `None` in `spell_word` when there are none left.
pub fn next_misspelling(s: &mut App) {
    let paths = s.ed.doc.para_paths(Story::Body);
    let start = if s.ed.sel.focus.story == Story::Body { s.ed.sel.end().clone() } else { s.ed.doc.story_start(Story::Body) };
    let from = paths.iter().position(|p| *p == start.path).unwrap_or(0);
    let order = (from..paths.len()).chain(0..=from.min(paths.len().saturating_sub(1)));
    for (n, i) in order.enumerate() {
        let path = &paths[i];
        let Some(p) = s.ed.doc.para(Story::Body, path) else { continue };
        let min = if n == 0 { start.off() } else { 0 };
        let wrapped = n > 0 && i == from;
        // Spelling and grammar issues of the paragraph, in order.
        let mut found: Vec<(usize, usize, Option<crate::proof::Issue>)> = crate::proof::misspelled(&p.text, Some(p)).iter().map(|&(a, b)| (a, b, None)).collect();
        if s.prefs.grammar && checks_grammar(s, Story::Body, path) {
            found.extend(crate::proof::grammar_now(&p.text).iter().filter(|i| !p.crosses_field(i.start, i.end)).map(|i| (i.start, i.end, Some(i.clone()))));
        }
        found.sort_by_key(|f| (f.0, f.1));
        for (a, b, issue) in found {
            if (n == 0 && a < min) || (wrapped && a >= start.off()) {
                continue;
            }
            let word = p.text[a..b].to_owned();
            let skip = match &issue {
                None => s.spell_ignored.contains(&word),
                Some(i) => s.grammar_ignored.contains(&(word.clone(), i.message.clone())),
            };
            if skip {
                continue;
            }
            let at = Pos::new(Story::Body, path.clone(), a);
            s.ed.sel = Selection { anchor: at.clone(), focus: at.at(b) };
            s.spell_word = Some(word);
            s.spell_issue = issue;
            return;
        }
    }
    s.spell_word = None;
    s.spell_issue = None;
}

pub fn apply_paint(s: &mut App, tx: &mut Tx) {
    let Some((props, style)) = s.paint_format.take() else { return };
    s.ed.now = s.now;
    if s.ed.sel.is_collapsed() {
        let p = s.ed.sel.focus.clone();
        s.ed.select_word(&p);
    }
    if !s.ed.sel.is_collapsed() {
        let props = (*props).clone();
        s.ed.format(move |c| c.take_format(&props));
        if let Some(st) = style {
            s.ed.set_style(&st);
        }
        s.ed.break_group();
    }
    s.after_edit(tx);
}

#[cfg(test)]
#[path = "row_tests.rs"]
mod row_tests;

fn move_rows(s: &mut App, down: bool) {
    if !s.ed.move_table_rows(down) {
        s.toast("Move rows within one table, without crossing pinned or vertically merged cells.");
    }
}

fn distribute_rows(s: &mut App) {
    let Some((story, path, (first, _), (last, _))) = cell_rect(s) else {
        s.toast("Put the cursor in a table first.");
        return;
    };
    let end = s.ed.sel.end();
    if end.story != story || Document::enclosing_table(&end.path).is_none_or(|(other, _, _)| other != path) {
        s.toast("Select rows in a single table.");
        return;
    }
    let Some(table) = s.ed.doc.table(story, &path) else { return };
    let Some(rows) = s.layout.table_rows.get(&path).filter(|rows| story == Story::Body && rows.len() == table.rows.len()) else {
        s.toast("Can't distribute rows in this table.");
        return;
    };
    let range = if first == last { 0..rows.len() } else { first..last + 1 };
    let rows = &rows[range.clone()];
    if rows.len() < 2 {
        return;
    }
    if table.rows[range.clone()].iter().any(|r| r.cells.iter().any(|c| c.props.v_merge != VMerge::None)) {
        s.toast("Can't distribute rows containing vertically merged cells.");
        return;
    }
    // Keep the overall height unless doing so would clip a tall cell.
    let average = rows.iter().map(|r| r.height).sum::<f32>() / rows.len() as f32;
    let height = rows.iter().map(|r| r.natural).fold(average, f32::max);
    if rows.iter().all(|r| (r.height - height).abs() < 0.05) {
        return;
    }
    s.ed.checkpoint(EditKind::Other);
    if let Some(table) = s.ed.doc.table_mut(story, &path) {
        for (row, size) in table.rows[range].iter_mut().zip(rows) {
            row.props.height = Some((units::pt_to_twips((height - size.inset).max(0.0)), HeightRule::AtLeast));
        }
    }
}

fn table_cmd(s: &mut App, cmd: &Cmd) {
    let pos = s.ed.sel.focus.clone();
    let Some((tpath, r, c)) = Document::enclosing_table(&pos.path) else {
        s.toast("Put the cursor in a table first.");
        return;
    };
    s.ed.checkpoint(EditKind::Other);
    let col = s.ed.doc.table(pos.story, &tpath).map_or(c, |t| t.cell_cols(r).get(c).copied().unwrap_or(c));
    let story = pos.story;
    let grid = if *cmd == Cmd::DistributeColumns { table_grid(s, story, &tpath) } else { Vec::new() };
    match cmd {
        Cmd::PinHeaderRows => {
            if let Some(t) = s.ed.doc.table_mut(story, &tpath) {
                let pinned = t.rows.get(r).is_some_and(|row| row.props.header);
                for (i, row) in t.rows.iter_mut().enumerate() {
                    row.props.header = !pinned && i <= r;
                }
                t.touch();
            }
        }
        Cmd::DistributeColumns => {
            if let Some(t) = s.ed.doc.table_mut(story, &tpath)
                && !grid.is_empty()
            {
                let each = grid.iter().sum::<i32>() / grid.len() as i32;
                t.grid = vec![each; grid.len()];
                sync_cell_widths(t);
                t.touch();
            }
        }
        Cmd::SortTable(asc) => {
            let asc = *asc;
            let Some(t) = s.ed.doc.table_mut(story, &tpath) else { return };
            let head = t.rows.iter().take_while(|r| r.props.header).count();
            if t.rows.iter().skip(head).any(|row| row.cells.iter().any(|c| c.props.v_merge != VMerge::None)) {
                s.toast("Tables with vertically merged cells can't be sorted.");
                return;
            }
            // The text of each row's cell in the caret's column.
            let key = |t: &Table, r: usize| -> String {
                let cols = t.cell_cols(r);
                let i = cols.iter().rposition(|&c0| c0 <= col).unwrap_or(0);
                t.rows[r].cells.get(i).map(|c| c.blocks.iter().filter_map(|b| b.as_para()).map(|p| p.plain_text()).collect::<Vec<_>>().join(" ")).unwrap_or_default()
            };
            let mut body: Vec<(String, Row)> = (head..t.rows.len()).map(|r| (key(t, r), t.rows[r].clone())).collect();
            body.sort_by(|a, b| {
                let (x, y) = (a.0.trim(), b.0.trim());
                let o = match (x.replace(',', "").parse::<f64>(), y.replace(',', "").parse::<f64>()) {
                    (Ok(p), Ok(q)) => p.total_cmp(&q),
                    _ => x.to_lowercase().cmp(&y.to_lowercase()),
                };
                if asc { o } else { o.reverse() }
            });
            t.rows.truncate(head);
            t.rows.extend(body.into_iter().map(|(_, row)| row));
            t.touch();
        }
        Cmd::RowAbove => s.ed.doc.insert_row(story, &tpath, r, false),
        Cmd::RowBelow => s.ed.doc.insert_row(story, &tpath, r, true),
        Cmd::ColLeft => s.ed.doc.insert_column(story, &tpath, col, false),
        Cmd::ColRight => s.ed.doc.insert_column(story, &tpath, col, true),
        Cmd::DeleteRow => {
            s.ed.doc.delete_row(story, &tpath, r);
        }
        Cmd::DeleteCol => {
            s.ed.doc.delete_column(story, &tpath, col);
        }
        Cmd::DeleteTable => {
            s.ed.doc.delete_table(story, &tpath);
        }
        _ => {}
    }
    let p = s.ed.doc.clamp(&pos);
    s.ed.sel = Selection::caret(p);
}

fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    date_at(secs)
}

pub(crate) fn date_at(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {}, {}", MONTHS[(m - 1) as usize], d, y)
}

fn now_time() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    time_at(secs)
}

pub(crate) fn time_at(secs: i64) -> String {
    let tod = secs.rem_euclid(86_400);
    let h = tod / 3600;
    let m = (tod % 3600) / 60;
    format!("{h:02}:{m:02} UTC")
}

/// The misspelled word around the caret, as a byte range in its paragraph.
pub fn misspelled_at_caret(s: &App) -> Option<(usize, usize)> {
    let pos = &s.ed.sel.focus;
    let p = s.ed.doc.para_at(pos)?;
    let at = if s.ed.sel.is_collapsed() { pos.off() } else { s.ed.sel.start().off() };
    crate::proof::misspelled(&p.text, Some(p)).iter().copied().find(|&(a, b)| a <= at && at <= b)
}

/// Whether a paragraph gets grammar checks: English, by its language or else the system's.
pub fn checks_grammar(s: &App, story: Story, path: &[u32]) -> bool {
    let Some(p) = s.ed.doc.para(story, path) else { return false };
    let lang = p.runs.first().and_then(|r| r.props.lang.clone()).or_else(|| p.mark.lang.clone());
    match lang {
        Some(l) => l.to_ascii_lowercase().starts_with("en"),
        None => system_english(),
    }
}

fn system_english() -> bool {
    static EN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *EN.get_or_init(|| {
        let lang = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty())).unwrap_or_default();
        lang.is_empty() || lang.starts_with("en") || lang == "C" || lang.starts_with("C.") || lang == "POSIX"
    })
}

/// The grammar issue the caret (or the selection's start) is in, with its paragraph's position.
pub fn grammar_at_caret(s: &App) -> Option<(Pos, crate::proof::Issue)> {
    if !s.prefs.grammar {
        return None;
    }
    let pos = s.ed.sel.start().clone();
    let p = s.ed.doc.para_at(&pos)?;
    let at = pos.off();
    let issues = crate::proof::grammar(&p.text);
    let i = issues.iter().find(|i| i.start <= at && at <= i.end && !p.crosses_field(i.start, i.end) && !s.grammar_ignored.contains(&(p.text[i.start..i.end].to_owned(), i.message.clone())))?;
    Some((pos, i.clone()))
}

/// Removes `<name …>…</name>` or `<name …/>` elements from an XML fragment.
fn strip_element(xml: &str, name: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    let open = format!("<{name}");
    while let Some(i) = rest.find(&open) {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let gt = after.find('>').unwrap_or(after.len() - 1);
        if after[..=gt].ends_with("/>") {
            rest = &after[gt + 1..];
        } else {
            let close = format!("</{name}>");
            rest = after.find(&close).map_or("", |c| &after[c + close.len()..]);
        }
    }
    out.push_str(rest);
    out
}
