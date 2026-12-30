//! Application state and the actions menus, toolbar and keys run.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use quire_layout::{DocLayout, Engine};
use quire_model::*;
use rune::{Image, ImageCache, TextEdit, Tx};

/// Points (1/72") to logical pixels at 100% zoom: documents use print sizes, screens 96 dpi.
pub const PT_TO_PX: f32 = 96.0 / 72.0;
/// Gap between pages, in logical pixels.
pub const PAGE_GAP: f32 = 16.0;
pub const DOC_SCROLL: &str = "doc-scroll";

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    FindReplace,
    WordCount,
    PageSetup,
    Link,
    /// Alt text for the selected image (edited in `link_edit`).
    AltText,
    About,
    Shortcuts,
    /// Ask before discarding unsaved changes; then do this.
    Unsaved(AfterSave),
    Details,
    /// Special characters, on a category tab.
    SpecialChars(usize),
    /// Custom line and paragraph spacing.
    Spacing,
    /// Table properties for the table at the caret.
    TableProps,
    /// Borders and shading for the selected paragraphs.
    ParaBorders,
    /// A text watermark on every page.
    Watermark,
    /// Header and footer margins and layout.
    HeaderFooterOptions,
    /// Saved versions of the document (listed in `App::versions`).
    VersionHistory,
    /// An equation typed in the LaTeX-like syntax (`App::equation`), new or replacing one.
    Equation,
    /// Insert > Drawing… (basic DrawingML preset shapes).
    InsertShape,
    /// Insert > Chart… (mini-sheet chart creator).
    InsertChart,
    /// Colour adjustments of the selected picture (applied as they're chosen).
    ImageOptions,
    /// Native print dialog (CUPS printers, Save as PDF, page ranges, copies, duplex).
    Print,
    /// Format > Columns > More options…
    Columns,
    /// Tools > Preferences… (General & Substitutions).
    Preferences,
    /// Offer to recover an autosaved crash-recovery snapshot.
    Recover,
    /// Insert > Page numbers > More options.
    PageNumbers,
    /// Tools > Spelling and grammar check, on `App::spell_word`.
    Spelling,
    /// Font menu > More fonts: every family, filtered by `link_edit`.
    Fonts,
    /// A custom colour (hex) for text, highlight or a cell, typed in `link_edit`.
    CustomColor(crate::chrome::Pick),
    Error(String),
}

#[derive(Clone, Debug, Default)]
pub struct PrefsDialog {
    pub tab: usize,
    pub author: TextEdit,
    pub smart_quotes: bool,
    pub auto_lists: bool,
    pub auto_capitalize: bool,
    pub auto_substitute: bool,
    pub spellcheck: bool,
    pub grammar: bool,
    pub word_count_chip: bool,
    pub subs: Vec<(String, String)>,
    pub new_from: TextEdit,
    pub new_to: TextEdit,
}

/// Page number options: show on the first page, restart at `start`.
#[derive(Clone, Debug, Default)]
pub struct PageNumDialog {
    pub first_page: bool,
    pub restart: bool,
    pub start: TextEdit,
}

#[derive(Clone, Debug, Default)]
pub struct ColumnsDialog {
    pub count: u16,
    pub spacing: TextEdit,
    pub sep: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ShapeDialog {
    /// Index into preset list (Rectangle, Rounded, Ellipse, Diamond, Arrow, Star, Callout, Line Arrow).
    pub kind: usize,
    pub label: TextEdit,
    pub width: TextEdit,
    pub height: TextEdit,
    pub fill: Option<Rgb>,
    pub stroke: Option<Rgb>,
}

#[derive(Clone, Debug, Default)]
pub struct ChartDialog {
    /// 0 = Column, 1 = Bar, 2 = Line, 3 = Pie.
    pub kind: usize,
    pub title: TextEdit,
    /// Comma-separated category labels (e.g. `Q1, Q2, Q3, Q4`).
    pub categories: TextEdit,
    /// Up to 3 series `(name, comma-separated numbers)`.
    pub series: [(TextEdit, TextEdit); 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintPages {
    #[default]
    All,
    Current,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrintDuplex {
    #[default]
    OneSided,
    LongEdge,
    ShortEdge,
}

/// The print dialog: destination (CUPS printers + Save as PDF + Open in PDF viewer), page range,
/// copies and two-sided mode.
#[derive(Clone, Debug, Default)]
pub struct PrintDialog {
    pub printers: Vec<String>,
    /// `0..printers.len()` = CUPS printer, `printers.len()` = Save as PDF, `printers.len() + 1` = Open in PDF viewer.
    pub dest: usize,
    pub pages: PrintPages,
    pub range: TextEdit,
    pub copies: TextEdit,
    pub duplex: PrintDuplex,
    /// CUPS media/paper size index (`0` = Auto, `1` = Letter, `2` = Legal, `3` = A4, `4` = A5).
    pub media: usize,
    /// Currently previewed 0-based page index in the thumbnail pane.
    pub preview_page: usize,
}

/// The table properties dialog: column width, minimum row height, cell padding and left indent
/// (as typed, with what they started as, so untouched fields leave mixed values alone), border
/// width (eighths of a point) and colour, cell vertical alignment and table alignment.
#[derive(Clone, Debug, Default)]
pub struct TableDialog {
    pub fields: [TextEdit; 4],
    pub initial: [String; 4],
    pub border: Option<(u16, Color)>,
    pub border_set: bool,
    pub v_align: Option<VAlign>,
    pub initial_v_align: Option<VAlign>,
    pub align: Option<Align>,
}

/// The borders and shading dialog: which sides (top, bottom, left, right, between), border
/// width (eighths of a point), dash and colour, background colour and padding (points).
#[derive(Clone, Debug, Default)]
pub struct BorderDialog {
    pub sides: [bool; 5],
    pub width: u16,
    pub style: BorderStyle,
    pub color: Option<Color>,
    pub shading: Option<Rgb>,
    pub shading_changed: bool,
    pub padding: TextEdit,
    /// The borders it opened with, and whether the style gives any.
    pub initial: Option<Border>,
    pub initial_sides: [bool; 5],
    pub styled: bool,
}

impl BorderDialog {
    /// The border it describes.
    pub fn border(&self) -> Border {
        let space = self.padding.text.trim().trim_end_matches("pt").trim().parse::<f32>().ok().map_or(1, |v| v.clamp(0.0, 31.0).round() as u16);
        Border { style: self.style, size: self.width, space, color: self.color.unwrap_or(Color::Rgb(Rgb(0))) }
    }

    /// The borders to give a paragraph, if they were changed.
    pub fn borders(&self) -> Option<Option<Borders>> {
        let b = self.border();
        if self.sides == self.initial_sides && self.initial.is_none_or(|i| i == b) {
            return None;
        }
        // (Off, it takes the place of the style's.)
        let side = |i: usize| Some(if self.sides[i] { b } else { Border::NONE });
        let any = self.styled || self.sides.contains(&true);
        Some(any.then(|| Borders { top: side(0), bottom: side(1), left: side(2), right: side(3), between: side(4), ..Default::default() }))
    }

    pub fn set_shading(&mut self, color: Option<Rgb>) {
        self.shading = color;
        self.shading_changed = true;
    }

    pub fn apply_shading(&self, p: &mut ParaProps) {
        // Border-only edits must preserve each paragraph's inheritance and pattern.
        if self.shading_changed {
            p.shading = Some(self.shading);
            p.shade_pattern = None;
            quire_model::without_shading(&mut p.extra);
        }
    }
}

#[test]
fn paragraph_background_distinguishes_inheritance_from_clear() {
    let mut d = BorderDialog::default();
    let mut p = ParaProps::default();
    d.apply_shading(&mut p);
    assert_eq!(p.shading, None);
    p.shading = Some(None);
    d.apply_shading(&mut p);
    assert_eq!(p.shading, Some(None));
    d.set_shading(Some(Rgb::WHITE));
    d.apply_shading(&mut p);
    assert_eq!(p.shading, Some(Some(Rgb::WHITE)));
    d.set_shading(None);
    d.apply_shading(&mut p);
    assert_eq!(p.shading, Some(None));
}

/// Header & footer options: the header's and footer's distance from the page edge (inches, as
/// typed), different first page, different odd and even pages.
#[derive(Clone, Debug, Default)]
pub struct HfDialog {
    pub margins: [TextEdit; 2],
    pub first: bool,
    pub odd_even: bool,
}

/// The watermark dialog: text, diagonal or horizontal, colour and how see-through.
#[derive(Clone, Debug, Default)]
pub struct WatermarkDialog {
    pub text: TextEdit,
    pub diagonal: bool,
    pub color: Option<Rgb>,
    pub opacity: f32,
    /// Whether the document has one now.
    pub existing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AfterSave {
    New,
    Open,
    /// Open `App::pending_open` (a recent file).
    OpenPath,
    Quit,
}

#[derive(Default)]
pub struct Find {
    pub query: TextEdit,
    pub replace: TextEdit,
    pub match_case: bool,
    /// The query is a regular expression (replacements may use `$1`, `${name}`).
    pub regex: bool,
    /// Why the regular expression didn't compile.
    pub error: Option<String>,
    /// Matches as (path, byte range) in the body.
    pub matches: Vec<(Path_, std::ops::Range<usize>)>,
    pub current: usize,
    /// The query `matches` were found for (poll re-runs find when the field changes).
    pub searched: String,
    pub searched_case: bool,
    pub searched_regex: bool,
}

pub type Path_ = quire_model::Path;

/// An image being resized (handles 0–7, clockwise from top-left) or moved (8), with its
/// starting box, the pointer's start (page points), and the preview box. A crop drag moves
/// an edge of the kept part instead.
#[derive(Clone, Debug)]
pub struct ImgDrag {
    pub pos: Pos,
    pub handle: u8,
    pub crop: bool,
    pub is_shape: bool,
    pub start: quire_layout::ImageBox,
    pub from: (f32, f32),
    pub cur: (f32, f32, f32, f32),
}

pub struct App {
    pub ed: Editor,
    pub engine: Engine,
    pub layout: Arc<DocLayout>,
    /// Cumulative top of each page in the scroll content (logical px), and the total height.
    pub page_tops: Vec<f32>,
    pub content_h: f32,
    pub path: Option<PathBuf>,
    pub title: TextEdit,
    pub zoom: f32,
    pub prefs: crate::prefs::Prefs,
    /// Title and menus shown (Ctrl+Shift+F hides them).
    pub show_chrome: bool,
    /// The find bar (Ctrl+F) is open.
    pub find_bar: bool,
    /// Format painter: formatting picked up, applied to the next selection.
    pub paint_format: Option<(Arc<CharProps>, Option<Arc<str>>)>,
    /// Custom spacing fields: line spacing, before, after (points).
    pub spacing_fields: [TextEdit; 3],
    pub table_dialog: TableDialog,
    pub border_dialog: BorderDialog,
    pub watermark_dialog: WatermarkDialog,
    pub hf_dialog: HfDialog,
    pub print_dialog: PrintDialog,
    pub columns_dialog: ColumnsDialog,
    pub prefs_dialog: PrefsDialog,
    pub versions: Vec<crate::history::Version>,
    pub version_preview: Option<crate::history::Preview>,
    /// The equation being typed, active palette tab, and the one it replaces (its object's position).
    pub equation: TextEdit,
    pub equation_tab: usize,
    pub equation_target: Option<Pos>,
    /// Text being edited for a shape/text box, and the target `(object pos, part index)` (`None` = insert new).
    pub shape_text: TextEdit,
    pub shape_target: Option<(Pos, usize)>,
    /// When true, `shape_text` is edited directly on canvas over the target shape instead of a modal dialog.
    pub inline_shape_edit: bool,
    pub shape_dialog: ShapeDialog,
    pub chart_dialog: ChartDialog,
    /// Position of an existing chart being edited (`None` = insert new).
    pub chart_target: Option<Pos>,
    /// Collapsed heading block indices in the outline sidebar.
    pub outline_collapsed: std::collections::HashSet<usize>,
    /// Which menubar menu is open.
    pub menu: Option<String>,
    /// Which toolbar dropdown is open.
    pub dropdown: Option<&'static str>,
    pub dialog: Option<Dialog>,
    pub find: Find,
    pub link_edit: TextEdit,
    /// Page setup fields (inches).
    pub setup_fields: [TextEdit; 4],
    pub setup_landscape: bool,
    /// Index into `chrome::PAPERS`.
    pub setup_paper: usize,
    pub setup_color: Option<Rgb>,
    pub pageless: bool,
    pub setup_pageless: bool,
    /// Remembered x for Up/Down runs (page points).
    pub goal_x: Option<f32>,
    /// The page the caret was last placed on (for repeated headers/footers).
    pub caret_page: Option<u32>,
    /// The document viewport's scroll offset, height and width (written by the scroll observer).
    pub scroll: std::rc::Rc<std::cell::Cell<[f32; 3]>>,
    pub images: Option<ImageCache>,
    pub decoded: HashMap<Arc<str>, Image>,
    /// Wakes the window from worker threads.
    pub waker: Option<rune::Waker>,
    /// Pictures the image decoders can't read (WMF/EMF), rasterized off-thread.
    pub raster_tx: std::sync::mpsc::Sender<(Arc<str>, Option<(u32, u32, Vec<u8>)>)>,
    pub raster_rx: std::sync::mpsc::Receiver<(Arc<str>, Option<(u32, u32, Vec<u8>)>)>,
    pub rastering: std::collections::HashSet<Arc<str>>,
    pub raster_failed: std::collections::HashSet<Arc<str>>,
    /// Recoloured pictures drawing asked for and didn't have yet (decoded by `poll`).
    pub want_adjusted: std::cell::RefCell<Vec<(Arc<str>, ImageAdjust)>>,
    pub want_media: std::cell::RefCell<Vec<Arc<str>>>,
    pub images_ready: usize,
    pub fonts: Vec<String>,
    /// Input-method composition shown at the caret, plus optional cursor byte range inside it.
    pub preedit: String,
    pub preedit_cursor: Option<(usize, usize)>,
    pub toast: Option<(String, f64)>,
    pub now: f64,
    /// Caret blink phase reset time.
    pub blink_epoch: f64,
    pub drag_anchor: Option<Pos>,
    /// Drag-and-drop move of selected text: `(press_pos, press_xy, drop_target)`.
    pub text_drag: Option<(Pos, (f32, f32), Option<Pos>)>,
    pub img_drag: Option<ImgDrag>,
    /// The image being cropped (its handles crop rather than resize).
    pub crop_mode: Option<Pos>,
    pub image_angle: TextEdit,
    /// Clockwise degrees while dragging the rotation handle.
    pub image_turn: Option<f32>,
    /// A table column edge being dragged: the table's grid, which edge, and where it is now.
    pub col_drag: Option<(quire_layout::TableBox, usize, f32)>,
    /// The comment box being typed in.
    pub comment_draft: Option<crate::comments::Draft>,
    /// The comment thread picked in the rail (else the one at the caret is active).
    pub active_comment: Option<u32>,
    /// Open comment threads' ranges, found at each layout.
    pub comment_ranges: Vec<(u32, Pos, Pos)>,
    /// Tracked changes (suggestions), found at each layout, and the one picked in the rail.
    pub changes: Vec<Change>,
    pub active_change: Option<u32>,
    /// A file to open once unsaved changes are dealt with.
    pub pending_open: Option<PathBuf>,
    /// Insert-table grid hover (rows, columns).
    pub table_hover: (usize, usize),
    /// A ruler marker being dragged, and where to (page points).
    pub ruler_drag: Option<(crate::chrome::RulerMark, f32)>,
    pub quit_after_save: bool,
    /// What we last copied: (plain text, blocks) for lossless paste back into Quire.
    pub clip: Option<(String, Vec<Block>, Arc<Vec<HeaderFooter>>)>,
    pub paste_plain_next: bool,
    /// Where the right-click menu opened.
    pub ctx_menu: Option<rune::PointerPress>,
    /// The window title last set.
    pub shown_title: String,
    /// Each initial layout gets its own channel. Opening another file drops
    /// the receiver; edits can reuse the worker's caches but not stale pages.
    pagination: Option<std::sync::mpsc::Receiver<(u64, Engine, DocLayout)>>,
    /// Last autosave timestamp (app seconds) and editor version saved.
    pub last_autosave: f64,
    pub autosave_version: u64,
    /// Pending crash-recovery snapshot awaiting user decision.
    pub recovery_prompt: Option<crate::history::Recovery>,
    pub full_screen: bool,
    /// Formatting copied with Ctrl+Alt+C.
    pub copied_format: Option<(Arc<CharProps>, Option<Arc<str>>)>,
    /// The spelling dialog's word, and words it was told to ignore.
    pub spell_word: Option<String>,
    pub spell_ignored: std::collections::HashSet<String>,
    /// The spelling dialog's issue when it's grammar (else `spell_word` is misspelled).
    pub spell_issue: Option<crate::proof::Issue>,
    pub page_num_dialog: PageNumDialog,
    /// Open submenus of the open menu, by label.
    pub open_subs: std::collections::HashSet<String>,
    /// Whether the dictionaries were in at the last frame.
    pub spell_shown: bool,
    /// Grammar issues set aside with Ignore (flagged text and message).
    pub grammar_ignored: std::collections::HashSet<(String, String)>,
}

impl Default for App {
    fn default() -> Self {
        Self::with_document(Document::default(), None)
    }
}

impl App {
    pub fn with_document(doc: Document, path: Option<PathBuf>) -> App {
        Self::with_document_and_engine(doc, path, Engine::new())
    }

    pub fn with_document_and_engine(doc: Document, path: Option<PathBuf>, engine: Engine) -> App {
        let title = doc
            .title
            .as_deref()
            .map(str::to_owned)
            .or_else(|| path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Untitled document".into());
        let (tx, rx) = std::sync::mpsc::channel();
        let mut app = App {
            ed: Editor::new(doc),
            engine,
            layout: Arc::default(),
            page_tops: Vec::new(),
            content_h: 0.0,
            path,
            title: TextEdit::new(title),
            zoom: 1.0,
            prefs: crate::prefs::Prefs::default(),
            show_chrome: true,
            find_bar: false,
            paint_format: None,
            spacing_fields: Default::default(),
            table_dialog: Default::default(),
            border_dialog: Default::default(),
            watermark_dialog: Default::default(),
            hf_dialog: Default::default(),
            print_dialog: Default::default(),
            columns_dialog: Default::default(),
            prefs_dialog: Default::default(),
            versions: Vec::new(),
            version_preview: None,
            equation: TextEdit::default(),
            equation_tab: 0,
            equation_target: None,
            shape_text: TextEdit::default(),
            shape_target: None,
            inline_shape_edit: false,
            shape_dialog: ShapeDialog::default(),
            chart_dialog: ChartDialog::default(),
            chart_target: None,
            outline_collapsed: Default::default(),
            menu: None,
            dropdown: None,
            dialog: None,
            find: Find::default(),
            link_edit: TextEdit::new(""),
            setup_fields: Default::default(),
            setup_landscape: false,
            setup_paper: 0,
            setup_color: None,
            pageless: false,
            setup_pageless: false,
            goal_x: None,
            caret_page: None,
            scroll: std::rc::Rc::new(std::cell::Cell::new([0.0, 800.0, 1200.0])),
            images: None,
            decoded: HashMap::new(),
            waker: None,
            raster_tx: tx,
            raster_rx: rx,
            rastering: Default::default(),
            raster_failed: Default::default(),
            want_adjusted: Default::default(),
            want_media: Default::default(),
            images_ready: 0,
            fonts: Vec::new(),
            preedit: String::new(),
            preedit_cursor: None,
            toast: None,
            now: 0.0,
            blink_epoch: 0.0,
            drag_anchor: None,
            text_drag: None,
            img_drag: None,
            crop_mode: None,
            image_angle: TextEdit::default(),
            image_turn: None,
            col_drag: None,
            pending_open: None,
            comment_draft: None,
            active_comment: None,
            comment_ranges: Vec::new(),
            changes: Vec::new(),
            active_change: None,
            table_hover: (0, 0),
            ruler_drag: None,
            quit_after_save: false,
            clip: None,
            paste_plain_next: false,
            ctx_menu: None,
            shown_title: String::new(),
            pagination: None,
            last_autosave: 0.0,
            autosave_version: 0,
            recovery_prompt: None,
            full_screen: false,
            copied_format: None,
            spell_word: None,
            spell_ignored: Default::default(),
            spell_issue: None,
            page_num_dialog: Default::default(),
            open_subs: Default::default(),
            spell_shown: false,
            grammar_ignored: Default::default(),
        };
        app.relayout_initial();
        app
    }

    /// Scale from document points to logical pixels.
    pub fn k(&self) -> f32 {
        self.zoom * PT_TO_PX
    }

    /// Fast initial layout on file open: for large documents (>80 blocks), lays out only the first
    /// 6 pages for the first frame. The window finishes pagination in the background.
    pub fn relayout_initial(&mut self) {
        self.pagination = None;
        if !self.pageless && self.ed.doc.body.len() > 80 {
            self.layout = Arc::new(self.engine.layout_upto(&self.ed.doc, 6));
            self.finish_relayout();
        } else {
            self.relayout();
        }
    }

    /// Keep the first pages interactive while the rest are being shaped.
    pub fn poll_pagination(&mut self) -> bool {
        use std::sync::mpsc::{TryRecvError, channel};
        if self.layout.complete {
            return false;
        }
        if let Some(rx) = &self.pagination {
            match rx.try_recv() {
                Ok((version, engine, layout)) if !self.pageless => {
                    self.pagination = None;
                    self.engine = engine;
                    if self.ed.version != version {
                        self.relayout();
                        return true;
                    }
                    self.layout = Arc::new(layout);
                    self.recompute_page_tops();
                    return true;
                }
                Err(TryRecvError::Empty) => return false,
                _ => {}
            }
        } else if let Some(wake) = self.waker.clone() {
            let (tx, rx) = channel();
            let mut engine = self.engine.for_background_layout();
            let doc = self.ed.doc.clone();
            let version = self.ed.version;
            if std::thread::Builder::new().name("pagination".into()).spawn(move || {
                let layout = engine.layout(&doc);
                if tx.send((version, engine, layout)).is_ok() {
                    wake();
                }
            }).is_ok() {
                self.pagination = Some(rx);
                return false;
            }
        }
        // No window, failed worker, or a changed document.
        self.relayout();
        true
    }

    pub fn relayout(&mut self) {
        self.pagination = None;
        self.layout = Arc::new(if self.pageless {
            let vw = self.scroll.get()[2];
            let w_pt = if vw > 100.0 {
                (vw / self.k()).clamp(540.0, 840.0)
            } else {
                720.0
            };
            self.engine.layout_pageless(&self.ed.doc, w_pt)
        } else {
            self.engine.layout(&self.ed.doc)
        });
        self.finish_relayout();
    }

    fn finish_relayout(&mut self) {
        self.comment_ranges = crate::comments::ranges(&self.ed.doc);
        self.changes = self.ed.doc.changes();
        self.recompute_page_tops();
    }

    fn recompute_page_tops(&mut self) {
        let k = self.k();
        let gap = if self.pageless { 0.0 } else { PAGE_GAP };
        let mut y = gap;
        self.page_tops = self
            .layout
            .pages
            .iter()
            .map(|p| {
                let top = y;
                y += p.h * k + gap;
                top
            })
            .collect();
        self.content_h = y;
    }

    pub fn set_zoom(&mut self, z: f32) {
        self.zoom = z.clamp(0.25, 4.0);
        if self.pageless {
            self.relayout();
        } else {
            self.recompute_page_tops();
        }
    }

    pub fn fit_width_zoom(&self) -> f32 {
        let pw = self.layout.pages.first().map_or(612.0, |p| p.w);
        ((self.scroll.get()[2] - 48.0) / (pw * PT_TO_PX)).clamp(0.25, 4.0)
    }

    /// The page containing content y (logical px).
    pub fn page_at_y(&self, y: f32) -> usize {
        self.page_tops.partition_point(|&t| t <= y).saturating_sub(1)
    }

    /// Keep one worker in flight during typing. Its full paragraph cache
    /// lets us catch up with intervening edits when it returns.
    pub(super) fn layout_after_edit(&mut self) {
        if !self.layout.complete && !self.pageless && self.waker.is_some() {
            self.layout = Arc::new(self.engine.layout_upto(&self.ed.doc, 6));
            if self.layout.complete {
                self.pagination = None;
            }
            if self.layout.caret(&self.ed.sel.focus, self.caret_page).is_some() {
                self.finish_relayout();
                return;
            }
        }
        self.relayout();
    }

    /// Call after any edit: lays out again and keeps the caret in view.
    pub fn after_edit(&mut self, tx: &mut Tx) {
        self.layout_after_edit();
        self.goal_x = None;
        self.reveal_caret(tx);
        self.blink_epoch = self.now;
    }

    /// After caret movement (keeps `goal_x`).
    pub fn after_move(&mut self, tx: &mut Tx) {
        self.reveal_caret(tx);
        self.blink_epoch = self.now;
    }

    /// Scrolls so the caret is on screen.
    pub fn reveal_caret(&mut self, tx: &mut Tx) {
        let Some((page, _x, y, h)) = self.layout.caret(&self.ed.sel.focus, self.caret_page) else { return };
        let k = self.k();
        let top = self.page_tops.get(page as usize).copied().unwrap_or(0.0) + y * k;
        let bottom = top + h * k;
        let margin = 48.0;
        let [scroll_y, view_h, view_w] = self.scroll.get();
        let view_h = view_h.max(100.0);
        let target = if top < scroll_y + margin {
            Some((top - margin).max(0.0))
        } else if bottom > scroll_y + view_h - margin {
            Some(bottom - view_h + margin)
        } else {
            None
        };
        if let Some(t) = target {
            self.scroll.set([t, view_h, view_w]);
            tx.scroll_to_instant(DOC_SCROLL, 0.0, t);
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), self.now + 2.5));
    }

    pub fn display_name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or_else(|| self.title.text.clone(), |n| n.to_string_lossy().into_owned())
    }

    // ---- files ------------------------------------------------------------------------------

    pub fn open_path(&mut self, path: &Path) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
        let name = path.to_string_lossy();
        let doc = quire_formats::open(&bytes, &name).map_err(|e| format!("Couldn't open {}: {e}", path.display()))?;
        self.load_doc(doc, Some(path.to_path_buf()));
        Ok(())
    }

    /// Registers the bundled fonts and the active document's embedded fonts with Rune's text renderer (each once).
    pub fn register_embedded_fonts(&mut self) {
        quire_rune::register_fonts(&self.ed.doc, &mut self.engine.shaper.fonts);
    }

    /// Replaces the open document (keeping the window's state and warm font engine), as `path`
    /// when it has one.
    pub fn load_doc(&mut self, doc: Document, path: Option<PathBuf>) {
        let title = doc
            .title
            .as_deref()
            .map(str::to_owned)
            .or_else(|| path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "Untitled document".into());
        self.engine.clear_cache();
        self.ed = Editor::new(doc);
        self.register_embedded_fonts();
        self.path = path.clone();
        self.title = TextEdit::new(title);
        self.find_bar = false;
        self.paint_format = None;
        self.versions.clear();
        self.version_preview = None;
        self.equation = TextEdit::default();
        self.equation_target = None;
        self.shape_text = TextEdit::default();
        self.shape_target = None;
        self.inline_shape_edit = false;
        self.menu = None;
        self.dropdown = None;
        self.dialog = None;
        self.find = Find::default();
        self.link_edit = TextEdit::new("");
        self.goal_x = None;
        self.caret_page = None;
        self.decoded.clear();
        self.rastering.clear();
        self.raster_failed.clear();
        self.want_adjusted.borrow_mut().clear();
        self.want_media.borrow_mut().clear();
        self.images_ready = 0;
        self.preedit.clear();
        self.preedit_cursor = None;
        self.toast = None;
        self.drag_anchor = None;
        self.text_drag = None;
        self.img_drag = None;
        self.image_turn = None;
        self.crop_mode = None;
        self.col_drag = None;
        self.comment_draft = None;
        self.active_comment = None;
        self.active_change = None;
        self.pending_open = None;
        self.ruler_drag = None;
        self.ctx_menu = None;
        self.shown_title.clear();
        if let Some(path) = &path {
            self.prefs.add_recent(path);
            self.prefs.save();
        }
        let s = self.scroll.get();
        self.scroll.set([0.0, s[1], s[2]]);
        self.relayout_initial();
    }

    /// Saves to `path` in the format its extension names; `.doc` saves as DOCX beside it.
    pub fn save_to(&mut self, path: &Path) -> Result<PathBuf, String> {
        let mut path = path.to_path_buf();
        let fmt = match quire_formats::SaveFormat::from_name(&path.to_string_lossy()) {
            Some(f) => f,
            None => {
                path.set_extension("docx");
                quire_formats::SaveFormat::Docx
            }
        };
        let mut doc = self.ed.doc.clone();
        let t = self.title.text.trim();
        if !t.is_empty() && t != "Untitled document" {
            doc.title = Some(t.into());
        }
        let bytes = quire_formats::save(&doc, fmt).map_err(|e| format!("Couldn't save: {e}"))?;
        // The file as it was before its first save here stays in the version history.
        crate::history::keep_original(&path);
        // Write to a temporary file and rename, so a failed save never truncates the original.
        let tmp = path.with_extension(format!("{}.quire-tmp", fmt.extension()));
        std::fs::write(&tmp, &bytes).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("Couldn't write {}: {e}", path.display()))?;
        crate::history::record_at(&path, &bytes, crate::history::now_ms());
        crate::history::clear_recovery(self.path.as_deref());
        crate::history::clear_recovery(Some(&path));
        self.ed.mark_saved();
        self.autosave_version = self.ed.version;
        self.last_autosave = self.now;
        self.path = Some(path.clone());
        self.prefs.add_recent(&path);
        self.prefs.save();
        Ok(path)
    }

    /// Writes the document as a PDF of its current layout (doesn't change the document's path).
    pub fn export_pdf(&mut self, path: &Path) -> Result<(), String> {
        self.export_pdf_pages(path, None)
    }

    /// Writes selected 0-based pages (`None` = all) as a PDF.
    pub fn export_pdf_pages(&mut self, path: &Path, pages: Option<&[usize]>) -> Result<(), String> {
        let layout = self.layout.clone();
        let bytes = quire_pdf::export_pages(&self.ed.doc, &layout, &mut self.engine, pages)?;
        std::fs::write(path, bytes).map_err(|e| format!("Couldn't write {}: {e}", path.display()))
    }

    /// The path Save writes to without asking (only formats we write losslessly enough).
    pub fn save_target(&self) -> Option<PathBuf> {
        let p = self.path.as_ref()?;
        let ext = p.extension()?.to_string_lossy().to_ascii_lowercase();
        matches!(ext.as_str(), "docx" | "odt" | "md" | "txt").then(|| p.clone())
    }

    // ---- images -------------------------------------------------------------------------------

    pub fn image(&mut self, media: &Arc<str>) -> Option<Image> {
        if let Some(i) = self.decoded.get(media) {
            return Some(i.clone());
        }
        let cache = self.images.as_ref()?;
        let m = self.ed.doc.media(media)?;
        if quire_formats::metafile::is_metafile(&m.data) {
            // Metafiles become SVG and are rasterized on a worker; `poll` collects them.
            if self.rastering.insert(media.clone()) {
                let (data, name, tx, waker) = (m.data.clone(), media.clone(), self.raster_tx.clone(), self.waker.clone());
                std::thread::spawn(move || {
                    let px = quire_formats::metafile::raster_fallback(&data, 3.0, 2400);
                    let _ = tx.send((name, px));
                    if let Some(w) = waker {
                        w();
                    }
                });
            }
            return None;
        }
        let img = cache.load(m.data.as_arc());
        self.decoded.insert(media.clone(), img.clone());
        Some(img)
    }

    /// The decoded-image key of a picture with colour adjustments.
    pub fn adjusted_key(media: &Arc<str>, adjust: &ImageAdjust) -> Arc<str> {
        format!("{media}#{}", adjust.key()).into()
    }

    /// Starts decoding the recoloured pictures drawing asked for, on workers.
    pub fn make_adjusted(&mut self) {
        let wanted = std::mem::take(&mut *self.want_adjusted.borrow_mut());
        for (media, adjust) in wanted {
            let key = Self::adjusted_key(&media, &adjust);
            if self.decoded.contains_key(&key) || self.raster_failed.contains(&key) || !self.rastering.insert(key.clone()) {
                continue;
            }
            let Some(m) = self.ed.doc.media(&media) else { continue };
            let (data, tx, waker) = (m.data.clone(), self.raster_tx.clone(), self.waker.clone());
            std::thread::spawn(move || {
                let raw = if quire_formats::metafile::is_metafile(&data) {
                    quire_formats::metafile::raster_fallback(&data, 3.0, 2400)
                } else if data.windows(4).take(512).any(|w| w == b"<svg") {
                    quire_formats::metafile::rasterize(&data, 3.0, 2400)
                } else {
                    quire_formats::metafile::decode_raster(&data)
                };
                // With a background the blip becomes transparent before compositing.
                let px = raw.map(|(w, h, mut px)| {
                    adjust.apply(&mut px, adjust.background.is_some());
                    quire_layout::geom::picture_pixels(&adjust, w, h, px)
                });
                let _ = tx.send((key, px));
                if let Some(w) = waker {
                    w();
                }
            });
        }
    }

    /// Takes rasterized pictures finished by workers; returns whether any arrived.
    pub fn collect_rasters(&mut self) -> bool {
        let mut any = false;
        while let Ok((name, px)) = self.raster_rx.try_recv() {
            any = true;
            match (px, self.images.as_ref()) {
                (Some((w, h, px)), Some(cache)) => {
                    let img = cache.rgba(w, h, px);
                    self.decoded.insert(name, img);
                }
                _ => {
                    self.raster_failed.insert(name);
                }
            }
        }
        any
    }

    /// Decodes every image the document uses (off-thread; the cache wakes the window).
    /// Decodes only images appearing on the first two pages for instant startup; remaining
    /// pages decode on demand when scrolled into view (`want_media`).
    pub fn preload_images(&mut self) {
        let mut names: Vec<Arc<str>> = Vec::new();
        for page in self.layout.pages.iter().take(2) {
            for it in page.items.iter().chain(page.hf_items.iter()) {
                match it {
                    quire_layout::Item::Image { media, .. } => names.push(media.clone()),
                    quire_layout::Item::Para(pp) => {
                        for o in &pp.layout.shaped.objects {
                            if let quire_layout::ObjBox::Image { media, .. } = o {
                                names.push(media.clone());
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        names.sort();
        names.dedup();
        for n in names {
            let _ = self.image(&n);
        }
    }

    /// Loads any visible images requested during the last draw pass.
    pub fn load_wanted_media(&mut self) -> bool {
        let wanted = std::mem::take(&mut *self.want_media.borrow_mut());
        let mut loaded = false;
        for name in wanted {
            if !self.decoded.contains_key(&name) && !self.rastering.contains(&name) && !self.raster_failed.contains(&name) {
                let _ = self.image(&name);
                loaded = true;
            }
        }
        loaded
    }

    // ---- vertical caret movement --------------------------------------------------------------

    /// The position one line up/down from the caret (or a screen up/down for pages).
    pub fn vertical_target(&mut self, down: bool, page: bool) -> Option<Pos> {
        let focus = self.ed.sel.focus.clone();
        let (pg, x, y, h) = self.layout.caret(&focus, self.caret_page)?;
        let goal = *self.goal_x.get_or_insert(x);
        let k = self.k();
        let in_hf = !matches!(focus.story, Story::Body);
        if page {
            let dy = (self.scroll.get()[1] / k).max(100.0);
            let global = self.page_tops[pg as usize] / k + y + if down { dy } else { -dy };
            let mut p = self.page_at_y(global * k);
            p = p.min(self.layout.pages.len() - 1);
            let local = global - self.page_tops[p] / k;
            return self.layout.hit(p as u32, goal, local, in_hf);
        }
        // Probe just past this line, crossing to the next/previous page when needed.
        let probe = if down { y + h + 2.0 } else { y - 2.0 };
        let page_h = self.layout.pages.get(pg as usize)?.h;
        let (p, py) = if !down && probe < 0.0 {
            if pg == 0 {
                return Some(focus.at(0));
            }
            (pg - 1, self.layout.pages[pg as usize - 1].h)
        } else if down && probe > page_h {
            if pg as usize + 1 >= self.layout.pages.len() {
                return Some(self.ed.doc.story_end(focus.story));
            }
            (pg + 1, 0.0)
        } else {
            (pg, probe)
        };
        // Search for the nearest line in the right direction.
        let cand = self.layout.hit(p, goal, py, in_hf)?;
        if cand.story != focus.story {
            return Some(focus);
        }
        if let Some((_, _, cy, _)) = self.layout.caret(&cand, Some(p))
            && cand.same_para(&focus)
            && (cy - y).abs() < 0.5
            && cand == focus
        {
            // The hit landed on the same line (the next line is further than the probe): step past it.
            let next = if down { self.ed.doc.next_para(focus.story, &focus.path) } else { self.ed.doc.prev_para(focus.story, &focus.path) };
            return next.map(|path| Pos { story: focus.story, path, offset: 0 });
        }
        Some(cand)
    }

    /// Line start/end positions for Home/End.
    pub fn line_edge(&self, end: bool) -> Option<Pos> {
        let focus = &self.ed.sel.focus;
        let (_, pp, li) = self.layout.locate(focus, self.caret_page)?;
        let l = &pp.layout.lines[li];
        let mut off = if end { l.bytes.end as usize } else { l.bytes.start as usize };
        if end {
            let para = self.ed.doc.para_at(focus)?;
            // Before a trailing space or break, unless it's the paragraph end.
            let text = &para.text[..off.min(para.len())];
            if off < para.len() || text.ends_with(['\n', PAGE_BREAK, COLUMN_BREAK]) {
                let trimmed = text.trim_end_matches([' ', '\n', PAGE_BREAK, COLUMN_BREAK]);
                if li + 1 < pp.layout.lines.len() || text.ends_with(['\n', PAGE_BREAK, COLUMN_BREAK]) {
                    off = trimmed.len().max(l.bytes.start as usize);
                }
            }
        }
        Some(focus.at(off))
    }

    // ---- find -------------------------------------------------------------------------------

    pub fn run_find(&mut self) {
        let q = self.find.query.text.clone();
        self.find.searched = q.clone();
        self.find.searched_case = self.find.match_case;
        self.find.searched_regex = self.find.regex;
        self.find.matches.clear();
        self.find.error = None;
        if q.is_empty() {
            return;
        }
        let case = self.find.match_case;
        if self.find.regex {
            match self.find_regex() {
                Ok(re) => {
                    for path in self.ed.doc.para_paths(Story::Body) {
                        let Some(p) = self.ed.doc.para(Story::Body, &path) else { continue };
                        for m in re.find_iter(&p.text).filter(|m| !m.is_empty() && !p.crosses_field(m.start(), m.end())) {
                            self.find.matches.push((path.clone(), m.range()));
                        }
                    }
                }
                Err(e) => self.find.error = Some(e),
            }
            let caret = self.ed.sel.start().clone();
            self.find.current = self.find.matches.iter().position(|(p, r)| Pos { story: Story::Body, path: p.clone(), offset: r.start as u32 } >= caret).unwrap_or(0);
            return;
        }
        let needle = if case { q.clone() } else { q.to_lowercase() };
        for path in self.ed.doc.para_paths(Story::Body) {
            let Some(p) = self.ed.doc.para(Story::Body, &path) else { continue };
            let hay = if case { p.text.clone() } else { p.text.to_lowercase() };
            // Lowercasing can change byte lengths; only search when it didn't.
            if hay.len() != p.text.len() {
                continue;
            }
            let mut start = 0;
            while let Some(i) = hay[start..].find(&needle) {
                let a = start + i;
                // (Word doesn't find what's partly in a field.)
                if !p.crosses_field(a, a + needle.len()) {
                    self.find.matches.push((path.clone(), a..a + needle.len()));
                }
                start = a + needle.len().max(1);
            }
        }
        // Start at the first match after the caret.
        let caret = self.ed.sel.start().clone();
        self.find.current = self
            .find
            .matches
            .iter()
            .position(|(p, r)| Pos { story: Story::Body, path: p.clone(), offset: r.start as u32 } >= caret)
            .unwrap_or(0);
    }

    /// The query as a regular expression (case-insensitive unless Match case).
    fn find_regex(&self) -> Result<regex::Regex, String> {
        regex::RegexBuilder::new(&self.find.query.text).case_insensitive(!self.find.match_case).build().map_err(|e| e.to_string().lines().last().unwrap_or("Invalid pattern").trim().to_owned())
    }

    /// What a match is replaced with: the replacement text, with `$1`… filled in for a regular
    /// expression.
    fn replacement(&self, path: &Path_, r: &std::ops::Range<usize>) -> String {
        let rep = self.find.replace.text.clone();
        if !self.find.regex {
            return rep;
        }
        let (Ok(re), Some(p)) = (self.find_regex(), self.ed.doc.para(Story::Body, path)) else { return rep };
        match re.captures_at(&p.text, r.start).filter(|c| c.get(0).is_some_and(|m| m.range() == *r)) {
            Some(c) => {
                let mut out = String::new();
                c.expand(&rep, &mut out);
                out
            }
            None => rep,
        }
    }

    pub fn select_match(&mut self, tx: &mut Tx) {
        if let Some((path, r)) = self.find.matches.get(self.find.current).cloned() {
            self.ed.sel = Selection { anchor: Pos::new(Story::Body, path.clone(), r.start), focus: Pos::new(Story::Body, path, r.end) };
            self.after_move(tx);
        }
    }

    pub fn find_step(&mut self, forward: bool, tx: &mut Tx) {
        if self.find.matches.is_empty() {
            self.run_find();
            if self.find.matches.is_empty() {
                return;
            }
        } else {
            let n = self.find.matches.len();
            self.find.current = if forward { (self.find.current + 1) % n } else { (self.find.current + n - 1) % n };
        }
        self.select_match(tx);
    }

    pub fn replace_one(&mut self, tx: &mut Tx) {
        let Some((path, r)) = self.find.matches.get(self.find.current).cloned() else {
            self.find_step(true, tx);
            return;
        };
        let rep = self.replacement(&path, &r);
        self.ed.sel = Selection { anchor: Pos::new(Story::Body, path.clone(), r.start), focus: Pos::new(Story::Body, path, r.end) };
        self.ed.type_text(&rep);
        self.ed.break_group();
        self.after_edit(tx);
        self.run_find();
        self.select_match(tx);
    }

    pub fn replace_all(&mut self, tx: &mut Tx) -> usize {
        self.run_find();
        let matches = std::mem::take(&mut self.find.matches);
        if matches.is_empty() {
            return 0;
        }
        let reps: Vec<String> = matches.iter().map(|(p, r)| self.replacement(p, r)).collect();
        self.ed.checkpoint(EditKind::Other);
        // Replace from the end so earlier ranges stay valid.
        for ((path, r), rep) in matches.iter().zip(&reps).rev() {
            let a = Pos::new(Story::Body, path.clone(), r.start);
            let b = Pos::new(Story::Body, path.clone(), r.end);
            let props = self.ed.doc.para_at(&a).map(|p| p.props_at(r.start + 1)).unwrap_or_default();
            self.ed.doc.replace_text(&a, &b, rep, &props);
        }
        self.ed.break_group();
        self.after_edit(tx);
        matches.len()
    }
}
