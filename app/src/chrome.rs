//! The window chrome: title and menu bar, toolbar, outline, ruler, dialogs and toasts.

use quire_model::numbering::ListKind;
use quire_model::*;
use rune::text::Icon;
use rune::tok::TextStyle;
use rune::{Color, El, TextEdit, Tx, col, el, icon, row, spacer, text, text_input};
use rune_kit::{Kit, Menu, MenuEntry, MenuItem, Menubar, MenubarMenu};

use crate::cmd::{self, Cmd};
use crate::icons as ic;
use crate::state::{AfterSave, App, Dialog};
use crate::theme;

/// Docs' menu rows keep icons and check marks in one 18 pt column, 12 pt in, so every label
/// starts 38 pt in whether its row has an icon, a check or neither.
const GUTTER: f32 = 18.0;

fn gutter(i: Option<&'static Icon>) -> El {
    let e = el().key("gutter").size(GUTTER, GUTTER).center().a11y_hidden();
    match i {
        Some(i) => e.child(icon(i, GUTTER).color(theme::icon())),
        None => e,
    }
}

/// Menu rows drawn Docs' way (see [`GUTTER`]).
trait DocsItem {
    /// An icon in the gutter.
    fn ico(self, i: &'static Icon) -> Self;
    /// A checkbox row: its check mark in the gutter (the kit's own mark is hidden, but the row
    /// still reads as checked to assistive technology and agents).
    fn check(self, on: bool) -> Self;
    /// A checkbox row with something drawn in place of the label (a font or style preview).
    fn check_lead(self, on: bool, lead: El) -> Self;
}

impl DocsItem for MenuItem {
    fn ico(self, i: &'static Icon) -> Self {
        self.lead(gutter(Some(i)))
    }
    fn check(self, on: bool) -> Self {
        self.checked(on).lead(gutter(on.then_some(&ic::CHECK)))
    }
    fn check_lead(self, on: bool, lead: El) -> Self {
        self.checked(on).lead(row().gap(8.0).center_y().child(gutter(on.then_some(&ic::CHECK))).child(lead))
    }
}

/// A menu row with an empty gutter.
fn mi(label: &str) -> MenuItem {
    MenuItem::new(label).lead(gutter(None))
}

/// Docs' 6 pt above the first row and below the last.
fn menu_pad() -> El {
    el().h(6.0).a11y_hidden()
}

/// `entries` with Docs' padding above and below (left alone when they're one custom panel,
/// like the table grid or a palette).
fn padded(mut entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    if entries.iter().any(|e| matches!(e, MenuEntry::Item(_))) {
        entries.insert(0, MenuEntry::Custom(menu_pad()));
        entries.push(MenuEntry::Custom(menu_pad()));
    }
    entries
}

fn item(label: &str, cmd: Cmd) -> MenuItem {
    mi(label).on_select_tx(move |s: &mut App, tx: &mut Tx| cmd::run(s, cmd.clone(), tx))
}

/// A row without the icon gutter, for menus that never have icons or checks (zoom).
fn plain_item(label: &str, cmd: Cmd) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut App, tx: &mut Tx| cmd::run(s, cmd.clone(), tx))
}

fn entry(label: &str, cmd: Cmd) -> MenuEntry {
    MenuEntry::item(item(label, cmd))
}

thread_local! {
    /// The submenus open this frame (`App::open_subs`, by label), for the menu builders below.
    static OPEN_SUBS: std::cell::RefCell<std::collections::HashSet<String>> = Default::default();
}

/// Call before building menus.
pub fn sync_open_subs(s: &App) {
    OPEN_SUBS.with(|o| *o.borrow_mut() = s.open_subs.clone());
}

/// `item` with a submenu the menu opens and closes (hover, click, Right/Return, assistive
/// Expand), remembered in `App::open_subs` under `key`.
fn with_sub(item: MenuItem, key: &str, entries: Vec<MenuEntry>) -> MenuItem {
    let open = OPEN_SUBS.with(|o| o.borrow().contains(key));
    let key = key.to_owned();
    // No padding here, so a submenu's first row lines up with the row that opened it.
    item.submenu(entries, open).on_submenu(move |s: &mut App, open: bool| {
        if open {
            s.open_subs.insert(key.clone());
        } else {
            s.open_subs.remove(&key);
        }
    })
}

fn sub(label: &str, entries: Vec<MenuEntry>) -> MenuItem {
    with_sub(mi(label), label, entries)
}

fn icon_item(label: &str, i: &'static Icon, cmd: Cmd) -> MenuItem {
    item(label, cmd).ico(i)
}

/// A menu bar or toolbar menu with Docs' padding above its first row and below its last.
fn menu(key: &str) -> Menu {
    Menu::new(key).custom(menu_pad())
}

/// The menu bar under the title, Google Docs' File / Edit / View / Insert / Format / Tools / Help.
fn menubar(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let recent: Vec<MenuEntry> = if s.prefs.recent.is_empty() {
        vec![MenuEntry::item(mi("No recent documents"))]
    } else {
        s.prefs
            .recent
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
                let home = std::env::var("HOME").unwrap_or_default();
                let dir = if !home.is_empty() && dir.starts_with(&home) { format!("~{}", &dir[home.len()..]) } else { dir };
                MenuEntry::item(item(&name, Cmd::OpenRecent(i)).description(dir))
            })
            .collect()
    };
    let file = menu("m-file")
        .item(icon_item("New", &ic::NOTE_ADD, Cmd::New).shortcut("Ctrl+N"))
        .item(icon_item("New window", &ic::NEW_WINDOW, Cmd::NewWindow).shortcut("Ctrl+Shift+N"))
        .item(icon_item("Open…", &ic::FOLDER_OPEN, Cmd::Open).shortcut("Ctrl+O"))
        .item(sub("Open recent", recent).ico(&ic::HISTORY))
        .separator()
        .item(icon_item("Save", &ic::SAVE, Cmd::Save).shortcut("Ctrl+S"))
        .item(item("Save as…", Cmd::SaveAs).shortcut("Ctrl+Shift+S"))
        .item(icon_item("Make a copy", &ic::CONTENT_COPY, Cmd::MakeCopy))
        .item(
            sub(
                "Download",
                vec![
                    entry("Microsoft Word (.docx)", Cmd::Download("docx")),
                    entry("OpenDocument Format (.odt)", Cmd::Download("odt")),
                    entry("Rich Text Format (.rtf)", Cmd::Download("rtf")),
                    entry("PDF document (.pdf)", Cmd::Download("pdf")),
                    entry("Plain text (.txt)", Cmd::Download("txt")),
                    entry("Web page (.html)", Cmd::Download("html")),
                    entry("EPUB Publication (.epub)", Cmd::Download("epub")),
                    entry("Markdown (.md)", Cmd::Download("md")),
                ],
            )
            .ico(&ic::DOWNLOAD),
        )
        .item(icon_item("Rename", &ic::EDIT, Cmd::Rename))
        .separator()
        .item(icon_item("Version history", &ic::HISTORY, Cmd::VersionHistory).shortcut("Ctrl+Alt+Shift+H"))
        .item(icon_item("Details", &ic::INFO, Cmd::Details))
        .item(icon_item("Page setup", &ic::DESCRIPTION, Cmd::PageSetup))
        .item(icon_item("Print", &ic::PRINT, Cmd::Print).shortcut("Ctrl+P"))
        .separator()
        .item(item("Quit", Cmd::Quit).shortcut("Ctrl+Q"));
    let edit = menu("m-edit")
        .item(icon_item("Undo", &ic::UNDO, Cmd::Undo).shortcut("Ctrl+Z"))
        .item(icon_item("Redo", &ic::REDO, Cmd::Redo).shortcut("Ctrl+Y"))
        .separator()
        .item(icon_item("Cut", &ic::CONTENT_CUT, Cmd::Cut).shortcut("Ctrl+X"))
        .item(icon_item("Copy", &ic::CONTENT_COPY, Cmd::Copy).shortcut("Ctrl+C"))
        .item(icon_item("Paste", &ic::CONTENT_PASTE, Cmd::Paste).shortcut("Ctrl+V"))
        .item(item("Paste without formatting", Cmd::PastePlain).shortcut("Ctrl+Shift+V"))
        .separator()
        .item(icon_item("Select all", &ic::SELECT_ALL, Cmd::SelectAll).shortcut("Ctrl+A"))
        .item(item("Select all matching text", Cmd::SelectMatching))
        .item(icon_item("Delete", &ic::DELETE, Cmd::Delete))
        .separator()
        .item(icon_item("Find and replace", &ic::FIND_REPLACE, Cmd::FindReplace).shortcut("Ctrl+H"));
    let zooms: Vec<MenuEntry> = [50, 75, 90, 100, 125, 150, 200]
        .iter()
        .map(|&z| MenuEntry::item(item(&format!("{z}%"), Cmd::Zoom(z as f32 / 100.0)).check((s.zoom * 100.0).round() as i32 == z)))
        .chain([MenuEntry::Separator, MenuEntry::item(item("Zoom in", Cmd::ZoomIn).shortcut("Ctrl+=")), MenuEntry::item(item("Zoom out", Cmd::ZoomOut).shortcut("Ctrl+-")), MenuEntry::item(item("Fit to width", Cmd::ZoomFit))])
        .collect();
    let suggesting = s.ed.suggesting.is_some();
    let view = menu("m-view")
        .item(
            sub(
                "Mode",
                vec![
                    MenuEntry::item(item("Editing", Cmd::Suggesting(false)).check(!suggesting).description("Edit document directly").shortcut("Ctrl+Alt+Shift+Z")),
                    MenuEntry::item(item("Suggesting", Cmd::Suggesting(true)).check(suggesting).description("Edits become suggestions").shortcut("Ctrl+Alt+Shift+X")),
                ],
            )
            .ico(&ic::EDIT),
        )
        .item(item("Show outline", Cmd::ToggleOutline).check(s.prefs.show_outline).shortcut("Ctrl+Alt+A"))
        .item(item("Show comments", Cmd::ToggleComments).check(s.prefs.show_comments))
        .separator()
        .item(item("Show print layout", Cmd::TogglePageless).check(!s.pageless))
        .item(item("Show ruler", Cmd::ToggleRuler).check(s.prefs.show_ruler))
        .item(item("Show non-printing characters", Cmd::ToggleNonPrinting).check(s.prefs.nonprinting).shortcut("Ctrl+Shift+P"))
        .item(item("Show word count", Cmd::ToggleWordCountChip).check(s.prefs.word_count_chip))
        .separator()
        .item(sub(
            "Theme",
            vec![
                MenuEntry::item(item("Light", Cmd::Theme(0)).check(!s.prefs.dark_mode).description("Light window, white pages")),
                MenuEntry::item(item("Dark", Cmd::Theme(1)).check(s.prefs.dark_mode && !s.prefs.dark_pages).description("Dark window, white pages")),
                MenuEntry::item(item("Dark with dark pages", Cmd::Theme(2)).check(s.prefs.dark_mode && s.prefs.dark_pages).description("Pages dark on screen; printing and PDFs stay as they are")),
            ],
        ).ico(&ic::DARK_MODE))
        .item(sub("Zoom", zooms).ico(&ic::ZOOM_IN))
        .separator()
        .item(item("Compact mode", Cmd::ToggleChrome).check(!s.show_chrome).shortcut("Ctrl+Shift+F"))
        .item(icon_item("Full screen", &ic::FULLSCREEN, Cmd::ToggleFullScreen).checked(s.full_screen).shortcut("F11"));
    // Docs' Insert menu: objects, then breaks and page elements, then a comment.
    let insert = menu("m-insert")
        .item(icon_item("Image…", &ic::IMAGE, Cmd::InsertImage))
        .item(with_sub(mi("Table").ico(&ic::TABLE), "Insert table", vec![MenuEntry::Custom(table_grid(s))]))
        .item(icon_item("Link", &ic::LINK, Cmd::Link).shortcut("Ctrl+K"))
        .item(icon_item("Drawing…", &ic::DRAW, Cmd::InsertShape))
        .item(icon_item("Chart…", &ic::TABLE_CHART, Cmd::InsertChart))
        .item(sub("Symbols", vec![MenuEntry::item(icon_item("Emoji", &ic::MOOD, Cmd::Emoji)), MenuEntry::item(icon_item("Special characters", &ic::SPECIAL_CHARACTER, Cmd::SpecialChars))]).ico(&ic::MOOD))
        .item(icon_item("Equation", &ic::FUNCTIONS, Cmd::Equation))
        .item(icon_item("Text box", &ic::SHORT_TEXT, Cmd::InsertTextBox))
        .item(sub("Date & time", vec![entry("Date", Cmd::InsertDate), entry("Time", Cmd::InsertTime)]).ico(&ic::CALENDAR_TODAY))
        .separator()
        .item(icon_item("Horizontal line", &ic::HORIZONTAL_RULE, Cmd::InsertHr))
        .item(
            sub(
                "Break",
                vec![
                    MenuEntry::item(item("Page break", Cmd::PageBreak).shortcut("Ctrl+Enter")),
                    entry("Column break", Cmd::ColumnBreak),
                    entry("Section break (next page)", Cmd::SectionBreak(true)),
                    entry("Section break (continuous)", Cmd::SectionBreak(false)),
                ],
            )
            .ico(&ic::INSERT_PAGE_BREAK),
        )
        .item(icon_item("Bookmark", &ic::BOOKMARK, Cmd::Bookmark))
        .item(
            sub(
                "Page elements",
                vec![
                    MenuEntry::item(
                        sub(
                            "Table of contents",
                            vec![
                                entry("With page numbers", Cmd::InsertToc(true)),
                                entry("With blue links", Cmd::InsertToc(false)),
                                MenuEntry::Separator,
                                entry("Update table of contents", Cmd::UpdateToc),
                            ],
                        )
                        .ico(&ic::TOC),
                    ),
                    MenuEntry::item(icon_item("Header", &ic::PAGE_HEADER, Cmd::Header)),
                    MenuEntry::item(icon_item("Footer", &ic::PAGE_FOOTER, Cmd::Footer)),
                    MenuEntry::item(item("Watermark…", Cmd::Watermark).ico(&ic::BRANDING_WATERMARK)),
                    MenuEntry::item(
                        sub(
                            "Page numbers",
                            vec![
                                entry("In the header", Cmd::PageNumbers(false)),
                                entry("In the footer", Cmd::PageNumbers(true)),
                                MenuEntry::Separator,
                                entry("Page X of Y (header)", Cmd::PageXofY(false)),
                                entry("Page X of Y (footer)", Cmd::PageXofY(true)),
                                MenuEntry::Separator,
                                entry("Page count", Cmd::InsertPageCount),
                                entry("More options…", Cmd::PageNumberOptions),
                            ],
                        )
                        .ico(&ic::NUMBERS),
                    ),
                    MenuEntry::item(icon_item("Footnote", &ic::FORMAT_QUOTE, Cmd::Footnote).shortcut("Ctrl+Alt+F")),
                    MenuEntry::item(icon_item("Endnote", &ic::FORMAT_QUOTE, Cmd::Endnote).shortcut("Ctrl+Alt+D")),
                ],
            )
            .ico(&ic::PAGE_HEADER),
        )
        .separator()
        .item(icon_item("Comment", &ic::ADD_COMMENT, Cmd::AddComment).shortcut("Ctrl+Alt+M"));
    let styles: Vec<MenuEntry> = STYLES
        .iter()
        .map(|(id, name)| {
            MenuEntry::item(with_sub(
                mi(*name),
                name,
                vec![
                    entry(&format!("Apply '{name}'"), Cmd::Style(id)),
                    entry(&format!("Update '{name}' to match"), Cmd::UpdateStyle(id)),
                ],
            ))
        })
        .collect();
    let in_table = Document::enclosing_table(&s.ed.sel.focus.path).is_some();
    let format = menu("m-format")
        .item(
            sub(
                "Text",
                vec![
                    MenuEntry::item(icon_item("Bold", &ic::FORMAT_BOLD, Cmd::Bold).shortcut("Ctrl+B")),
                    MenuEntry::item(icon_item("Italic", &ic::FORMAT_ITALIC, Cmd::Italic).shortcut("Ctrl+I")),
                    MenuEntry::item(icon_item("Underline", &ic::FORMAT_UNDERLINED, Cmd::Underline).shortcut("Ctrl+U")),
                    MenuEntry::item(icon_item("Strikethrough", &ic::STRIKETHROUGH_S, Cmd::Strike).shortcut("Alt+Shift+5")),
                    MenuEntry::item(item("Small caps", Cmd::SmallCaps).shortcut("Alt+Shift+K")),
                    MenuEntry::item(icon_item("Superscript", &ic::SUPERSCRIPT, Cmd::Superscript).shortcut("Ctrl+.")),
                    MenuEntry::item(icon_item("Subscript", &ic::SUBSCRIPT, Cmd::Subscript).shortcut("Ctrl+,")),
                    MenuEntry::Separator,
                    MenuEntry::item(with_sub(icon_item("Size", &ic::FORMAT_SIZE, Cmd::SizeUp), "Size", vec![entry("Increase font size", Cmd::SizeUp), entry("Decrease font size", Cmd::SizeDown)])),
                    MenuEntry::item(sub("Capitalization", vec![entry("lowercase", Cmd::Case(0)), entry("UPPERCASE", Cmd::Case(1)), entry("Title Case", Cmd::Case(2))]).ico(&ic::TEXT_FIELDS)),
                ],
            )
            .ico(&ic::TEXT_FORMAT),
        )
        .item(sub("Paragraph styles", styles).ico(&ic::TITLE))
        .item(
            sub(
                "Align & indent",
                vec![
                    MenuEntry::item(icon_item("Left", &ic::FORMAT_ALIGN_LEFT, Cmd::Align(Align::Left)).shortcut("Ctrl+Shift+L")),
                    MenuEntry::item(icon_item("Center", &ic::FORMAT_ALIGN_CENTER, Cmd::Align(Align::Center)).shortcut("Ctrl+Shift+E")),
                    MenuEntry::item(icon_item("Right", &ic::FORMAT_ALIGN_RIGHT, Cmd::Align(Align::Right)).shortcut("Ctrl+Shift+R")),
                    MenuEntry::item(icon_item("Justified", &ic::FORMAT_ALIGN_JUSTIFY, Cmd::Align(Align::Justify)).shortcut("Ctrl+Shift+J")),
                    MenuEntry::Separator,
                    MenuEntry::item(icon_item("Increase indent", &ic::FORMAT_INDENT_INCREASE, Cmd::Indent(true)).shortcut("Ctrl+]")),
                    MenuEntry::item(icon_item("Decrease indent", &ic::FORMAT_INDENT_DECREASE, Cmd::Indent(false)).shortcut("Ctrl+[")),
                ],
            )
            .ico(&ic::FORMAT_ALIGN_LEFT),
        )
        .item(sub("Line & paragraph spacing", spacing_entries(s)).ico(&ic::FORMAT_LINE_SPACING))
        .item(
            sub(
                "Columns",
                {
                    let sect = cmd::caret_section(s);
                    vec![
                        MenuEntry::item(item("One column", Cmd::Columns(1)).check(sect.columns <= 1)),
                        MenuEntry::item(item("Two columns", Cmd::Columns(2)).check(sect.columns == 2)),
                        MenuEntry::item(item("Three columns", Cmd::Columns(3)).check(sect.columns == 3)),
                        MenuEntry::Separator,
                        MenuEntry::item(item("Line between columns", Cmd::ToggleColumnSep).check(sect.column_sep)),
                        entry("More options…", Cmd::ColumnsOptions),
                    ]
                },
            )
            .ico(&ic::VIEW_COLUMN),
        )
        .item(
            sub(
                "Bullets & numbering",
                vec![
                    MenuEntry::item(icon_item("Bulleted list", &ic::FORMAT_LIST_BULLETED, Cmd::List(ListKind::Bullet)).shortcut("Ctrl+Shift+8")),
                    MenuEntry::item(icon_item("Numbered list", &ic::FORMAT_LIST_NUMBERED, Cmd::List(ListKind::Numbered)).shortcut("Ctrl+Shift+7")),
                    MenuEntry::item(icon_item("Checklist", &ic::CHECKLIST, Cmd::List(ListKind::Check)).shortcut("Ctrl+Shift+9")),
                    MenuEntry::Separator,
                    MenuEntry::item(sub("Bullet style", BULLET_PRESETS.iter().enumerate().map(|(i, p)| entry(&p.join("  "), Cmd::ListPreset(ListKind::Bullet, i as u8))).collect())),
                    MenuEntry::item(sub("Numbering style", NUMBER_PRESETS.iter().enumerate().map(|(i, p)| entry(&p.join("  "), Cmd::ListPreset(ListKind::Numbered, i as u8))).collect())),
                    MenuEntry::Separator,
                    entry("Restart numbering", Cmd::RestartNumbering),
                    entry("Continue previous numbering", Cmd::ContinueNumbering),
                ],
            )
            .ico(&ic::FORMAT_LIST_BULLETED),
        )
        .item(sub("Drop cap", {
            let cur = s.ed.doc.para_at(&s.ed.sel.focus).and_then(|p| p.props.drop_cap);
            vec![
                MenuEntry::item(item("None", Cmd::DropCap(None)).check(cur.is_none())),
                MenuEntry::item(item("Dropped (3 lines)", Cmd::DropCap(Some(DropCap { kind: DropCapKind::Drop, lines: 3, h_space: None }))).check(cur.is_some_and(|d| d.kind == DropCapKind::Drop))),
                MenuEntry::item(item("In margin", Cmd::DropCap(Some(DropCap { kind: DropCapKind::Margin, lines: 3, h_space: None }))).check(cur.is_some_and(|d| d.kind == DropCapKind::Margin))),
            ]
        }).ico(&ic::FORMAT_SIZE))
        .separator()
        .item(icon_item("Headers & footers", &ic::PAGE_HEADER, Cmd::HeaderFooterOptions))
        .item(icon_item("Page numbers", &ic::NUMBERS, Cmd::PageNumberOptions))
        .item(sub("Page orientation", vec![MenuEntry::item(item("Portrait", Cmd::Orientation(false)).check(!landscape(s))), MenuEntry::item(item("Landscape", Cmd::Orientation(true)).check(landscape(s)))]).ico(&ic::ARTICLE))
        .item(icon_item(if s.pageless { "Switch to Pages format" } else { "Switch to Pageless format" }, &ic::DESCRIPTION, Cmd::TogglePageless))
        .separator()
        .item(
            sub(
                "Table",
                vec![
                    entry("Insert row above", Cmd::RowAbove),
                    entry("Insert row below", Cmd::RowBelow),
                    entry("Insert column left", Cmd::ColLeft),
                    entry("Insert column right", Cmd::ColRight),
                    entry("Move row up", Cmd::MoveRowUp),
                    entry("Move row down", Cmd::MoveRowDown),
                    MenuEntry::Separator,
                    entry("Merge cells", Cmd::MergeCells),
                    entry("Unmerge cells", Cmd::UnmergeCells),
                    entry("Split cell", Cmd::SplitCell),
                    MenuEntry::item(with_sub(mi("Cell background color"), "Cell background color", vec![MenuEntry::Custom(palette(s, Pick::Cell))])),
                    entry("Distribute columns", Cmd::DistributeColumns),
                    entry("Distribute rows", Cmd::DistributeRows),
                    entry(&pin_label(s), Cmd::PinHeaderRows),
                    entry("Sort table A → Z", Cmd::SortTable(true)),
                    entry("Sort table Z → A", Cmd::SortTable(false)),
                    entry("Table properties…", Cmd::TableProperties),
                    MenuEntry::Separator,
                    entry("Delete row", Cmd::DeleteRow),
                    entry("Delete column", Cmd::DeleteCol),
                    entry("Delete table", Cmd::DeleteTable),
                ],
            )
            .ico(&ic::TABLE)
            .disabled(!in_table),
        )
        .item(
            sub(
                "Image",
                IMAGE_MODES
                    .iter()
                    .enumerate()
                    .map(|(k, l)| MenuEntry::item(item(l, Cmd::ImageWrap(k as u8)).check(s.ed.selected_image().is_some_and(|(_, i)| image_mode(i) == k as u8))))
                    .chain([MenuEntry::Separator, entry("Image options…", Cmd::ImageOptions), entry("Replace image…", Cmd::ReplaceImage), entry("Crop image", Cmd::ImageCrop), entry("Reset crop", Cmd::ImageResetCrop), entry("Alt text…", Cmd::AltText), entry("Reset size", Cmd::ImageResetSize)])
                    .collect(),
            )
            .ico(&ic::IMAGE)
            .disabled(s.ed.selected_image().is_none()),
        )
        .item(icon_item("Borders & shading…", &ic::BORDER_ALL, Cmd::BordersShading))
        .separator()
        .item(icon_item("Clear formatting", &ic::FORMAT_CLEAR, Cmd::ClearFormatting).shortcut("Ctrl+\\"));
    let tools = menu("m-tools")
        .item(
            sub(
                "Spelling and grammar",
                vec![
                    MenuEntry::item(item("Spelling and grammar check", Cmd::SpellingCheck).shortcut("Ctrl+Alt+X")),
                    MenuEntry::item(item("Show spelling suggestions", Cmd::ToggleSpelling).check(s.prefs.spellcheck)),
                    MenuEntry::item(item("Show grammar suggestions", Cmd::ToggleGrammar).check(s.prefs.grammar)),
                ],
            )
            .ico(&ic::SPELLCHECK),
        )
        .item(icon_item("Word count", &ic::TEXT_FIELDS, Cmd::WordCount).shortcut("Ctrl+Shift+C"))
        .item(
            sub(
                "Review suggested edits",
                vec![
                    MenuEntry::item(item("Suggesting mode", Cmd::Suggesting(s.ed.suggesting.is_none())).check(s.ed.suggesting.is_some()).shortcut("Ctrl+Alt+Shift+X")),
                    MenuEntry::Separator,
                    MenuEntry::item(item(&format!("Accept all ({})", s.changes.len()), Cmd::ResolveAll(true)).ico(&ic::CHECK)),
                    MenuEntry::item(item(&format!("Reject all ({})", s.changes.len()), Cmd::ResolveAll(false)).ico(&ic::CLOSE)),
                ],
            )
            .ico(&ic::RATE_REVIEW),
        )
        .item(icon_item("Compare documents…", &ic::ARTICLE, Cmd::CompareDocuments))
        .item(item("Automatic hyphenation", Cmd::ToggleHyphenation).check(s.ed.doc.settings.auto_hyphenation))
        .item(
            sub(
                "Line numbers",
                {
                    let cur = cmd::caret_section(s).line_numbers;
                    vec![
                        MenuEntry::item(
                            item(
                                "Show line numbers",
                                Cmd::LineNumbers(if cur.is_some() { None } else { Some(LineNumberRestart::Continuous) }),
                            )
                            .check(cur.is_some()),
                        ),
                        MenuEntry::Separator,
                        MenuEntry::item(
                            item("Continuous", Cmd::LineNumbers(Some(LineNumberRestart::Continuous)))
                                .check(cur.is_some_and(|l| l.restart == LineNumberRestart::Continuous)),
                        ),
                        MenuEntry::item(
                            item("Restart on each page", Cmd::LineNumbers(Some(LineNumberRestart::NewPage)))
                                .check(cur.is_some_and(|l| l.restart == LineNumberRestart::NewPage)),
                        ),
                        MenuEntry::item(
                            item("Restart on each section", Cmd::LineNumbers(Some(LineNumberRestart::NewSection)))
                                .check(cur.is_some_and(|l| l.restart == LineNumberRestart::NewSection)),
                        ),
                    ]
                },
            )
            .ico(&ic::FORMAT_LIST_NUMBERED),
        )
        .separator()
        .item(icon_item("Preferences…", &ic::SETTINGS, Cmd::Preferences));
    let help = menu("m-help").item(icon_item("Keyboard shortcuts", &ic::KEYBOARD, Cmd::Shortcuts).shortcut("Ctrl+/")).item(icon_item("About Quire", &ic::INFO, Cmd::About));
    Menubar::new("menubar")
        .label("Main menu")
        .gap(0.0)
        .open(s.menu.as_deref())
        .on_open_change(|s: &mut App, open: Option<&str>| {
            s.menu = open.map(str::to_owned);
            s.dropdown = None;
            s.open_subs.clear();
        })
        .menu(MenubarMenu::new("File", file.custom(menu_pad())).trigger(menu_trigger(s, "File", "m-file")))
        .menu(MenubarMenu::new("Edit", edit.custom(menu_pad())).trigger(menu_trigger(s, "Edit", "m-edit")))
        .menu(MenubarMenu::new("View", view.custom(menu_pad())).trigger(menu_trigger(s, "View", "m-view")))
        .menu(MenubarMenu::new("Insert", insert.custom(menu_pad())).trigger(menu_trigger(s, "Insert", "m-insert")))
        .menu(MenubarMenu::new("Format", format.custom(menu_pad())).trigger(menu_trigger(s, "Format", "m-format")))
        .menu(MenubarMenu::new("Tools", tools.custom(menu_pad())).trigger(menu_trigger(s, "Tools", "m-tools")))
        .menu(MenubarMenu::new("Help", help.custom(menu_pad())).trigger(menu_trigger(s, "Help", "m-help")))
        .build(k, layer)
}

/// A menu bar title as Docs draws it: 14 pt text in a 24 pt box, 7 pt either side, grey when
/// hovered or open.
fn menu_trigger(s: &App, label: &'static str, key: &str) -> El {
    let open = s.menu.as_deref() == Some(key);
    row()
        .key(format!("{key}-button"))
        .h(24.0)
        .px(7.0)
        .center_y()
        .radius(4.0)
        .fill(if open { theme::pressed() } else { Color::TRANSPARENT })
        .hover(theme::pressed())
        .child(text(label).font(TextStyle::new(14.0, 400.0)).color(theme::text()))
}

/// A font's name in its own face (Calibri and Cambria as their bundled stand-ins).
fn font_preview(name: &str, size: f32) -> El {
    let family = match name {
        "Calibri" => "Carlito",
        "Cambria" => "Caladea",
        n => quire_layout::intern(n),
    };
    text(name.to_owned()).font(TextStyle::new(size, 400.0).family(rune::tok::Family::Named(family))).color(theme::text())
}

/// A paragraph style's name drawn as the style looks (size, weight, italic, colour, font), at
/// a size that fits a menu.
fn style_preview(s: &App, id: &str, name: &str) -> El {
    let doc = &s.ed.doc;
    let c = doc.styles.resolve_char(Some(id), &CharProps::default());
    let pt = c.size.map_or(11.0, units::half_pt_to_pt);
    let size = (pt * 1.1).clamp(12.0, 26.0);
    let family = match c.fonts.ascii.as_ref() {
        Some(FontRef::Name(n)) => n.to_string(),
        Some(FontRef::Theme(t)) => doc.theme.font(*t).to_owned(),
        None => "Arial".into(),
    };
    let mut ts = TextStyle::new(size, if c.bold == Some(true) { 700.0 } else { 400.0 });
    if c.italic == Some(true) {
        ts = ts.italic();
    }
    let color = match c.color.and_then(quire_model::Color::rgb) {
        Some(rgb) if rgb.0 != 0 => theme::ink(rgb.0),
        _ => theme::text(),
    };
    let el = font_preview(name, size).font(ts.family(rune::tok::Family::Named(match family.as_str() {
        "Calibri" => "Carlito",
        "Cambria" => "Caladea",
        f => quire_layout::intern(f),
    })));
    el.color(color).py(2.0)
}

fn landscape(s: &App) -> bool {
    let sect = &s.ed.doc.final_section;
    sect.landscape || sect.page_w > sect.page_h
}

/// Bullet glyphs for the first three levels of each bullet style.
pub const BULLET_PRESETS: &[[&str; 3]] = &[["●", "○", "■"], ["❖", "➢", "■"], ["➔", "◆", "●"], ["★", "○", "■"], ["✓", "●", "○"], ["–", "–", "–"]];
/// Labels of the first three levels of each numbering style.
pub const NUMBER_PRESETS: &[[&str; 3]] = &[["1.", "a.", "i."], ["1)", "a)", "i)"], ["1.", "1.1.", "1.1.1."], ["A.", "1.", "a."], ["I.", "A.", "1."], ["01.", "a.", "i."]];

/// Insert → Table: a grid to pick rows and columns, as Google Docs shows.
fn table_grid(s: &App) -> El {
    let (hr, hc) = s.table_hover;
    let mut grid = col().gap(3.0).padding(10.0);
    for r in 1..=8usize {
        let mut line = row().gap(3.0);
        for c in 1..=10usize {
            let on = r <= hr && c <= hc;
            line = line.child(
                el().key(format!("tg-{r}-{c}"))
                    .size(18.0, 18.0)
                    .radius(2.0)
                    .fill(if on { theme::active() } else { theme::panel() })
                    .outline(1.0, 0.0, if on { theme::accent() } else { theme::border() })
                    .on_hover(move |s: &mut App| s.table_hover = (r, c))
                    .on_press(move |s: &mut App, tx: &mut Tx| {
                        s.table_hover = (0, 0);
                        cmd::run(s, Cmd::InsertTable(r, c), tx)
                    }),
            );
        }
        grid = grid.child(line);
    }
    let label = if hr > 0 { format!("{hc} × {hr}") } else { "Insert table".into() };
    grid.child(row().w_full().justify_center().pt(4.0).child(text(label).font(theme::UI_SMALL).color(theme::text_dim())))
}

fn spacing_entries(s: &App) -> Vec<MenuEntry> {
    let p = s.ed.doc.para_at(&s.ed.sel.focus).map(|p| s.ed.doc.styles.resolve_para(&p.props, &s.ed.doc.numbering)).unwrap_or_default();
    let line = match p.line {
        Some(LineSpacing::Multiple(m)) => Some(m),
        None => Some(1.0),
        _ => None,
    };
    let spacing = |label: &str, m: f32| MenuEntry::item(item(label, Cmd::LineSpacing(m)).check(line.is_some_and(|l| (l - m).abs() < 0.01)));
    let has_before = p.space_before.unwrap_or(0) > 0;
    let has_after = p.space_after.unwrap_or(0) > 0;
    vec![
        spacing("Single", 1.0),
        spacing("1.15", 1.15),
        spacing("1.5", 1.5),
        spacing("Double", 2.0),
        MenuEntry::Separator,
        entry(if has_before { "Remove space before paragraph" } else { "Add space before paragraph" }, Cmd::ToggleSpaceBefore),
        entry(if has_after { "Remove space after paragraph" } else { "Add space after paragraph" }, Cmd::ToggleSpaceAfter),
        MenuEntry::Separator,
        entry("Custom spacing…", Cmd::CustomSpacing),
        MenuEntry::Separator,
        MenuEntry::item(item("Keep with next", Cmd::ToggleKeepWithNext).check(p.keep_next == Some(true))),
        MenuEntry::item(item("Keep lines together", Cmd::ToggleKeepLines).check(p.keep_lines == Some(true))),
        MenuEntry::item(item("Prevent single lines", Cmd::ToggleWidowControl).check(p.widow_control != Some(false))),
        MenuEntry::item(item("Add page break before", Cmd::TogglePageBreakBefore).check(p.page_break_before == Some(true))),
    ]
}

pub const IMAGE_MODES: [&str; 5] = ["In line", "Wrap text", "Break text", "Behind text", "In front of text"];

/// The wrap mode index of an image (see [`IMAGE_MODES`]).
pub fn image_mode(img: &Image) -> u8 {
    match &img.anchor {
        None => 0,
        Some(a) => match a.wrap {
            Wrap::Square | Wrap::Tight | Wrap::Through => 1,
            Wrap::TopBottom => 2,
            Wrap::None if a.behind => 3,
            Wrap::None => 4,
        },
    }
}

pub const STYLES: &[(&str, &str)] = &[
    ("Normal", "Normal text"),
    ("Title", "Title"),
    ("Subtitle", "Subtitle"),
    ("Heading1", "Heading 1"),
    ("Heading2", "Heading 2"),
    ("Heading3", "Heading 3"),
    ("Heading4", "Heading 4"),
    ("Heading5", "Heading 5"),
    ("Heading6", "Heading 6"),
];

/// The title row: doc icon, editable title with the file's format and save state, menu bar, and
/// the Save button.
pub fn header(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    // The title field fits its text, as Google Docs' does.
    let title_w = (s.title.text.chars().count() as f32 * 9.6 + 16.0).clamp(80.0, 480.0);
    let title = text_input(&s.title, theme::TITLE)
        .key("title")
        .single_line()
        .w(title_w)
        .h(28.0)
        .px(6.0)
        .align_y(rune::Align::Center)
        .radius(4.0)
        .hover(theme::hover())
        .color(theme::text())
        .on_edit(|s: &mut App| &mut s.title)
        .on_submit(|_: &mut App, tx: &mut Tx| tx.blur());
    let ext = s.path.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_ascii_uppercase());
    let badge = ext.filter(|e| e != "DOCX" || true).map(|e| {
        row().h(20.0).px(6.0).center().radius(4.0).outline(1.0, 0.0, theme::outline()).child(text(format!(".{e}")).font(rune::tok::TextStyle::new(11.0, 500.0)).color(theme::text_dim())).help("File format")
    });
    let (status_icon, status) = if s.ed.is_dirty() {
        (&ic::EDIT, "Unsaved changes")
    } else if s.path.is_some() {
        (&ic::CLOUD_DONE, "Saved")
    } else {
        (&ic::EDIT, "Not saved yet")
    };
    let status = row()
        .gap(4.0)
        .center_y()
        .child(icon(status_icon, 18.0).color(theme::text_dim()))
        .child(text(status).font(theme::UI_SMALL).color(theme::text_dim()))
        .help(s.path.as_ref().map_or_else(|| "This document hasn't been saved".to_owned(), |p| p.display().to_string()));
    let save = row()
        .key("save-btn")
        .h(40.0)
        .px(18.0)
        .gap(8.0)
        .center_y()
        .radius(20.0)
        .fill(theme::tonal())
        .hover(theme::tonal_hover())
        .child(icon(&ic::SAVE, 20.0).color(theme::on_tonal()))
        .child(text("Save").font(theme::UI_MEDIUM).color(theme::on_tonal()))
        .role("button")
        .label("Save")
        .help("Save (Ctrl+S)")
        .on_press(|s: &mut App, tx: &mut Tx| cmd::run(s, Cmd::Save, tx));
    row()
        .w_full()
        .px(12.0)
        .pt(8.0)
        .pb(2.0)
        .gap(6.0)
        .center_y()
        .fill(theme::bg())
        .child(icon(&ic::DESCRIPTION, 40.0).color(Color::srgb(0x4285F4)))
        .child(
            col()
                .gap(0.0)
                .child(row().gap(8.0).center_y().child(title).children(badge).child(status))
                .child(menubar(s, k, layer)),
        )
        .child(spacer())
        .child(save)
}

fn tool(key: &'static str, i: &'static Icon, label: &'static str, active: bool, c: Cmd) -> El {
    row()
        .key(key)
        .size(30.0, 30.0)
        .center()
        .radius(4.0)
        .fill(if active { theme::active() } else { Color::TRANSPARENT })
        .hover(if active { theme::active() } else { theme::hover() })
        .child(icon(i, 20.0).color(if active { theme::on_active() } else { theme::icon() }))
        .help(label)
        .label(label)
        .role("button")
        .on_press(move |s: &mut App, tx: &mut Tx| cmd::run(s, c.clone(), tx))
}

fn sep() -> El {
    el().w(1.0).h(20.0).mx(3.0).fill(theme::divider())
}

/// A toolbar dropdown: `trigger` toggles a menu of `entries`.
fn dropdown(s: &App, k: &Kit, layer: &mut Vec<El>, key: &'static str, trigger: El, entries: Vec<MenuEntry>, min_w: f32) -> El {
    let trigger = trigger.key(format!("{key}-btn")).on_press(move |s: &mut App| {
        s.menu = None;
        if key == "dd-font" && s.fonts.is_empty() {
            s.fonts = s.engine.shaper.fonts.families();
        }
        s.dropdown = if s.dropdown == Some(key) { None } else { Some(key) };
        s.open_subs.clear();
    });
    let mut m = Menu::new(key).trigger(trigger).open(s.dropdown == Some(key)).min_width(min_w).on_close(|s: &mut App| {
        s.dropdown = None;
        s.open_subs.clear();
    });
    for e in padded(entries) {
        m = match e {
            MenuEntry::Item(i) => m.item(*i),
            MenuEntry::Custom(c) => m.custom(c),
            MenuEntry::Separator => m.separator(),
            MenuEntry::Label(l) => m.group_label(l),
        };
    }
    m.build(k, layer)
}

/// A toolbar picker (zoom, style, font): its value at 14 pt medium, then a drop-down arrow.
fn label_button(label: String, w: f32) -> El {
    row()
        .h(30.0)
        .w(w)
        .pl(8.0)
        .pr(2.0)
        .center_y()
        .radius(4.0)
        .hover(theme::hover())
        .child(text(label).font(theme::UI_MEDIUM).color(theme::text_dim()).truncate())
        .child(spacer())
        .child(icon(&ic::ARROW_DROP_DOWN, 20.0).color(theme::icon()))
}

const PALETTE: &[u32] = &[
    0x000000, 0x434343, 0x666666, 0x999999, 0xB7B7B7, 0xCCCCCC, 0xD9D9D9, 0xEFEFEF, 0xF3F3F3, 0xFFFFFF, 0x980000, 0xFF0000, 0xFF9900, 0xFFFF00,
    0x00FF00, 0x00FFFF, 0x4A86E8, 0x0000FF, 0x9900FF, 0xFF00FF, 0xE6B8AF, 0xF4CCCC, 0xFCE5CD, 0xFFF2CC, 0xD9EAD3, 0xD0E0E3, 0xC9DAF8, 0xCFE2F3,
    0xD9D2E9, 0xEAD1DC, 0xDD7E6B, 0xEA9999, 0xF9CB9C, 0xFFE599, 0xB6D7A8, 0xA2C4C9, 0xA4C2F4, 0x9FC5E8, 0xB4A7D6, 0xD5A6BD, 0xCC4125, 0xE06666,
    0xF6B26B, 0xFFD966, 0x93C47D, 0x76A5AF, 0x6D9EEB, 0x6FA8DC, 0x8E7CC3, 0xC27BA0, 0xA61C00, 0xCC0000, 0xE69138, 0xF1C232, 0x6AA84F, 0x45818E,
    0x3C78D8, 0x3D85C6, 0x674EA7, 0xA64D79, 0x85200C, 0x990000, 0xB45F06, 0xBF9000, 0x38761D, 0x134F5C, 0x1155CC, 0x0B5394, 0x351C75, 0x741B47,
    0x5B0F00, 0x660000, 0x783F04, 0x7F6000, 0x274E13, 0x0C343D, 0x1C4587, 0x073763, 0x20124D, 0x4C1130,
];

/// What a colour palette sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Text,
    Highlight,
    Cell,
}

fn pick_cmd(p: Pick, c: Option<Rgb>) -> Cmd {
    match p {
        Pick::Text => Cmd::Color(c),
        Pick::Highlight => Cmd::Highlight(c),
        Pick::Cell => Cmd::CellColor(c),
    }
}

/// A colour swatch: a 20 pt circle, ringed when it's near white.
fn swatch(c: u32, on_press: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    let light = (c >> 16 & 255) + (c >> 8 & 255) + (c & 255) > 690;
    el().size(20.0, 20.0)
        .radius(10.0)
        .fill(Color::srgb(c))
        .outline(if light { 1.0 } else { 0.0 }, 0.0, theme::border())
        .hover(Color::srgba_u8(0, 0, 0, 40))
        .help(format!("#{c:06X}"))
        .on_press(on_press)
}

/// Docs' colour menu: reset, the 10 × 8 palette, and custom colours (recent ones, and "+" for a
/// new one by its hex code).
fn palette(s: &App, pick: Pick) -> El {
    let mut grid = col().gap(2.0).padding(10.0);
    let none_label = if pick == Pick::Text { "Reset" } else { "None" };
    grid = grid.child(
        row()
            .h(26.0)
            .px(6.0)
            .center_y()
            .radius(4.0)
            .hover(theme::hover())
            .child(text(none_label).font(theme::UI_SMALL).color(theme::text()))
            .on_press(move |s: &mut App, tx: &mut Tx| cmd::run(s, pick_cmd(pick, None), tx)),
    );
    for chunk in PALETTE.chunks(10) {
        let mut r = row().gap(2.0);
        for &c in chunk {
            r = r.child(swatch(c, move |s: &mut App, tx: &mut Tx| cmd::run(s, pick_cmd(pick, Some(Rgb(c))), tx)));
        }
        grid = grid.child(r);
    }
    let mut custom = row().gap(2.0).center_y();
    for &c in s.prefs.custom_colors.iter().take(9) {
        custom = custom.child(swatch(c, move |s: &mut App, tx: &mut Tx| cmd::run(s, pick_cmd(pick, Some(Rgb(c))), tx)));
    }
    custom = custom.child(
        row()
            .key(format!("custom-color-{pick:?}"))
            .size(20.0, 20.0)
            .center()
            .radius(10.0)
            .outline(1.0, 0.0, theme::outline())
            .hover(theme::hover())
            .child(icon(&ic::ADD, 14.0).color(theme::icon()))
            .help("Custom colour")
            .label("Custom colour")
            .role("button")
            .on_press(move |s: &mut App, tx: &mut Tx| {
                s.menu = None;
                s.dropdown = None;
                s.link_edit = TextEdit::new("#");
                s.dialog = Some(Dialog::CustomColor(pick));
                tx.focus("custom-hex", true);
            }),
    );
    grid.child(text("CUSTOM").font(TextStyle::new(11.0, 500.0)).color(theme::text_dim()).mt(6.0)).child(custom)
}

/// Google Docs' toolbar: a rounded pill of tools.
pub fn toolbar(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let caret = s.ed.resolved_caret();
    let para = s.ed.doc.para_at(&s.ed.sel.focus).map(|p| s.ed.doc.styles.resolve_para(&p.props, &s.ed.doc.numbering)).unwrap_or_default();
    let style_id = s.ed.doc.para_at(&s.ed.sel.focus).and_then(|p| s.ed.doc.styles.para_style_id(&p.props).map(str::to_owned)).unwrap_or_else(|| "Normal".into());
    let style_name = STYLES.iter().find(|(id, _)| *id == style_id).map_or_else(|| s.ed.doc.styles.display_name(&style_id), |(_, n)| (*n).to_owned());
    let font = match caret.fonts.ascii.as_ref() {
        Some(FontRef::Name(n)) => n.to_string(),
        Some(FontRef::Theme(t)) => s.ed.doc.theme.font(*t).to_owned(),
        None => "Arial".into(),
    };
    let size = caret.size.map_or(11.0, units::half_pt_to_pt);
    let list = para.numbering.flatten().and_then(|nr| s.ed.doc.numbering.kind_of(nr.num_id));
    let align = para.align.unwrap_or_default().mirrored(para.bidi == Some(true));

    let zoom_entries = [50, 75, 90, 100, 125, 150, 200]
        .iter()
        .map(|&z| MenuEntry::item(plain_item(&format!("{z}%"), Cmd::Zoom(z as f32 / 100.0))))
        .chain([MenuEntry::item(plain_item("Fit", Cmd::ZoomFit))])
        .collect();
    let style_entries = STYLES
        .iter()
        .map(|(id, n)| {
            MenuEntry::item(with_sub(
                item("", Cmd::Style(id)).a11y_label(*n).check_lead(*id == style_id, style_preview(s, id, n)).wrap(true),
                n,
                vec![
                    entry(&format!("Apply '{n}'"), Cmd::Style(id)),
                    entry(&format!("Update '{n}' to match"), Cmd::UpdateStyle(id)),
                ],
            ))
        })
        .collect();
    // Docs' font menu: More fonts, the recent ones, then the usual families, each in its face.
    let font_entry = |f: &String| MenuEntry::item(item("", Cmd::Font(f.clone())).a11y_label(f.clone()).check_lead(*f == font, font_preview(f, 14.0)));
    let mut font_entries = vec![MenuEntry::item(icon_item("More fonts…", &ic::TEXT_FORMAT, Cmd::MoreFonts)), MenuEntry::Separator];
    if !s.prefs.recent_fonts.is_empty() {
        font_entries.push(MenuEntry::Label("RECENT".into()));
        font_entries.extend(s.prefs.recent_fonts.iter().map(font_entry));
        font_entries.push(MenuEntry::Separator);
    }
    let common: Vec<String> = ["Arial", "Calibri", "Cambria", "Comic Sans MS", "Courier New", "Georgia", "Roboto", "Times New Roman", "Trebuchet MS", "Verdana"].iter().map(|s| s.to_string()).filter(|f| !s.prefs.recent_fonts.contains(f)).collect();
    font_entries.extend(common.iter().map(font_entry));
    let size_entries = [8, 9, 10, 11, 12, 14, 18, 24, 30, 36, 48, 60, 72, 96].iter().map(|&p| MenuEntry::item(item(&p.to_string(), Cmd::Size(p as f32)).check((size - p as f32).abs() < 0.01))).collect();
    let align_entries = vec![
        MenuEntry::item(item("Left", Cmd::Align(Align::Left)).checked(align == Align::Left).selected(align == Align::Left).ico(&ic::FORMAT_ALIGN_LEFT)),
        MenuEntry::item(item("Center", Cmd::Align(Align::Center)).checked(align == Align::Center).selected(align == Align::Center).ico(&ic::FORMAT_ALIGN_CENTER)),
        MenuEntry::item(item("Right", Cmd::Align(Align::Right)).checked(align == Align::Right).selected(align == Align::Right).ico(&ic::FORMAT_ALIGN_RIGHT)),
        MenuEntry::item(item("Justified", Cmd::Align(Align::Justify)).checked(align == Align::Justify).selected(align == Align::Justify).ico(&ic::FORMAT_ALIGN_JUSTIFY)),
    ];
    let align_icon = match align {
        Align::Left => &ic::FORMAT_ALIGN_LEFT,
        Align::Center => &ic::FORMAT_ALIGN_CENTER,
        Align::Right => &ic::FORMAT_ALIGN_RIGHT,
        Align::Justify | Align::Distribute | Align::LowKashida | Align::MediumKashida | Align::HighKashida => &ic::FORMAT_ALIGN_JUSTIFY,
    };
    let icon_btn = |i: &'static Icon, label: &'static str| row().size(30.0, 30.0).center().radius(4.0).hover(theme::hover()).child(icon(i, 20.0).color(theme::icon())).help(label).label(label);
    let color_btn = |i: &'static Icon, label: &'static str, bar: Color| {
        col().size(30.0, 30.0).center().radius(4.0).hover(theme::hover()).help(label).label(label)
            .child(icon(i, 18.0).color(theme::icon()))
            .child(el().w(18.0).h(4.0).mt(-1.0).fill(bar))
    };
    let text_color = match caret.color {
        Some(Color_::Rgb(c)) => Color::srgb(c.0),
        _ => Color::BLACK,
    };
    let hl_color = match caret.highlight {
        Some(Highlight::Rgb(c)) => Color::srgb(c.0),
        _ => Color::TRANSPARENT,
    };
    let caret_btn = |label: &'static str| row().size(12.0, 30.0).center().radius(4.0).hover(theme::hover()).child(icon(&ic::ARROW_DROP_DOWN, 16.0).color(theme::icon())).help(label).label(label);
    let bullet_menu = vec![MenuEntry::Custom(list_presets(ListKind::Bullet))];
    let number_menu = vec![MenuEntry::Custom(list_presets(ListKind::Numbered))];
    // Narrow windows drop the less used groups into an overflow menu: level 0 shows everything,
    // each further level moves another group there.
    let win_w = s.scroll.get()[2] + if s.prefs.show_outline { 240.0 } else { 0.0 };
    let level = if win_w >= 1340.0 {
        0
    } else if win_w >= 1200.0 {
        1
    } else if win_w >= 1010.0 {
        2
    } else {
        3
    };
    let mut more: Vec<MenuEntry> = Vec::new();
    let mut pill = row()
        .key("toolbar")
        .w_full()
        .h(40.0)
        .px(8.0)
        .gap(2.0)
        .center_y()
        .radius(20.0)
        .fill(theme::toolbar())
        .child(tool("t-undo", &ic::UNDO, "Undo (Ctrl+Z)", false, Cmd::Undo))
        .child(tool("t-redo", &ic::REDO, "Redo (Ctrl+Y)", false, Cmd::Redo))
        .child(tool("t-print", &ic::PRINT, "Print (Ctrl+P)", false, Cmd::Print));
    if level == 0 {
        pill = pill
            .child(tool("t-spell", &ic::SPELLCHECK, if s.prefs.spellcheck { "Turn spell check off" } else { "Turn spell check on" }, !s.prefs.spellcheck, Cmd::ToggleSpelling))
            .child(tool("t-paint", &ic::FORMAT_PAINT, "Paint format", s.paint_format.is_some(), Cmd::PaintFormat));
    } else {
        more.push(MenuEntry::item(item("Spell check", Cmd::ToggleSpelling).check(s.prefs.spellcheck)));
        more.push(MenuEntry::item(icon_item("Paint format", &ic::FORMAT_PAINT, Cmd::PaintFormat)));
    }
    pill = pill.child(tool("t-find", &ic::SEARCH, "Find (Ctrl+F)", s.find_bar, Cmd::Find)).child(sep());
    if level < 3 {
        pill = pill.child(dropdown(s, k, layer, "dd-zoom", label_button(format!("{}%", (s.zoom * 100.0).round()), 76.0), zoom_entries, 100.0)).child(sep());
    } else {
        more.push(MenuEntry::item(icon_item("Zoom in", &ic::ZOOM_IN, Cmd::ZoomIn)));
        more.push(MenuEntry::item(icon_item("Zoom out", &ic::ZOOM_OUT, Cmd::ZoomOut)));
    }
    let small = level >= 2;
    pill = pill
        .child(dropdown(s, k, layer, "dd-style", label_button(style_name, if small { 100.0 } else { 122.0 }), style_entries, 240.0))
        .child(sep())
        .child(dropdown(s, k, layer, "dd-font", label_button(font.clone(), if small { 86.0 } else { 104.0 }), font_entries, 240.0))
        .child(sep())
        .child(tool("t-size-down", &ic::REMOVE, "Decrease font size (Ctrl+Shift+,)", false, Cmd::SizeDown))
        .child(dropdown(
            s,
            k,
            layer,
            "dd-size",
            row().h(24.0).w(34.0).mx(2.0).center().radius(4.0).outline(1.0, 0.0, theme::outline()).hover(theme::hover()).child(text(fmt_size(size)).font(theme::UI_MEDIUM).color(theme::text())),
            size_entries,
            70.0,
        ))
        .child(tool("t-size-up", &ic::ADD, "Increase font size (Ctrl+Shift+.)", false, Cmd::SizeUp))
        .child(sep())
        .child(tool("t-bold", &ic::FORMAT_BOLD, "Bold (Ctrl+B)", caret.bold == Some(true), Cmd::Bold))
        .child(tool("t-italic", &ic::FORMAT_ITALIC, "Italic (Ctrl+I)", caret.italic == Some(true), Cmd::Italic))
        .child(tool("t-underline", &ic::FORMAT_UNDERLINED, "Underline (Ctrl+U)", caret.underline.is_some_and(|u| u != Underline::None), Cmd::Underline))
        .child(dropdown(s, k, layer, "dd-color", color_btn(&ic::FORMAT_COLOR_TEXT_A, "Text color", text_color), vec![MenuEntry::Custom(palette(s, Pick::Text))], 240.0));
    if level < 3 {
        pill = pill.child(dropdown(s, k, layer, "dd-highlight", color_btn(&ic::INK_HIGHLIGHTER, "Highlight color", hl_color), vec![MenuEntry::Custom(palette(s, Pick::Highlight))], 240.0));
    }
    pill = pill.child(sep());
    if level < 2 {
        pill = pill
            .child(tool("t-link", &ic::LINK, "Insert link (Ctrl+K)", caret.link.is_some(), Cmd::Link))
            .child(tool("t-comment", &ic::ADD_COMMENT, "Add comment (Ctrl+Alt+M)", false, Cmd::AddComment))
            .child(tool("t-image", &ic::IMAGE, "Insert image", false, Cmd::InsertImage))
            .child(dropdown(s, k, layer, "dd-table", icon_btn(&ic::TABLE, "Insert table"), vec![MenuEntry::Custom(table_grid(s))], 230.0))
            .child(sep());
    } else {
        more.push(MenuEntry::item(icon_item("Insert link", &ic::LINK, Cmd::Link)));
        more.push(MenuEntry::item(icon_item("Add comment", &ic::ADD_COMMENT, Cmd::AddComment)));
        more.push(MenuEntry::item(icon_item("Insert image", &ic::IMAGE, Cmd::InsertImage)));
        more.push(MenuEntry::item(icon_item("Insert table", &ic::TABLE, Cmd::InsertTable(3, 3))));
    }
    pill = pill.child(dropdown(s, k, layer, "dd-align", icon_btn(align_icon, "Align"), align_entries, 150.0));
    if level < 3 {
        pill = pill
            .child(dropdown(s, k, layer, "dd-spacing", icon_btn(&ic::FORMAT_LINE_SPACING, "Line & paragraph spacing"), spacing_entries(s), 280.0))
            .child(tool("t-check", &ic::CHECKLIST, "Checklist (Ctrl+Shift+9)", list == Some(ListKind::Check), Cmd::List(ListKind::Check)))
            .child(tool("t-bullets", &ic::FORMAT_LIST_BULLETED, "Bulleted list (Ctrl+Shift+8)", list == Some(ListKind::Bullet), Cmd::List(ListKind::Bullet)))
            .child(dropdown(s, k, layer, "dd-bullets", caret_btn("Bullet styles"), bullet_menu, 190.0))
            .child(tool("t-numbers", &ic::FORMAT_LIST_NUMBERED, "Numbered list (Ctrl+Shift+7)", list == Some(ListKind::Numbered), Cmd::List(ListKind::Numbered)))
            .child(dropdown(s, k, layer, "dd-numbers", caret_btn("Numbering styles"), number_menu, 190.0));
    } else {
        more.push(MenuEntry::item(icon_item("Checklist", &ic::CHECKLIST, Cmd::List(ListKind::Check))));
        more.push(MenuEntry::item(icon_item("Bulleted list", &ic::FORMAT_LIST_BULLETED, Cmd::List(ListKind::Bullet))));
        more.push(MenuEntry::item(icon_item("Numbered list", &ic::FORMAT_LIST_NUMBERED, Cmd::List(ListKind::Numbered))));
    }
    if level == 0 {
        pill = pill
            .child(tool("t-outdent", &ic::FORMAT_INDENT_DECREASE, "Decrease indent (Ctrl+[)", false, Cmd::Indent(false)))
            .child(tool("t-indent", &ic::FORMAT_INDENT_INCREASE, "Increase indent (Ctrl+])", false, Cmd::Indent(true)))
            .child(sep())
            .child(tool("t-clear", &ic::FORMAT_CLEAR, "Clear formatting (Ctrl+\\)", false, Cmd::ClearFormatting));
    } else {
        more.push(MenuEntry::item(icon_item("Decrease indent", &ic::FORMAT_INDENT_DECREASE, Cmd::Indent(false))));
        more.push(MenuEntry::item(icon_item("Increase indent", &ic::FORMAT_INDENT_INCREASE, Cmd::Indent(true))));
        more.push(MenuEntry::item(icon_item("Clear formatting", &ic::FORMAT_CLEAR, Cmd::ClearFormatting)));
    }
    if !more.is_empty() {
        pill = pill.child(sep()).child(dropdown(s, k, layer, "dd-more", icon_btn(&ic::MORE_VERT, "More"), more, 220.0));
    }
    // Editing / suggesting, at the right as in Google Docs.
    let suggesting = s.ed.suggesting.is_some();
    let mode_btn = row()
        .h(32.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(16.0)
        .fill(if suggesting { Color::srgba_u8(52, 168, 83, 50) } else { Color::TRANSPARENT })
        .hover(theme::hover())
        .child(icon(if suggesting { &ic::RATE_REVIEW } else { &ic::EDIT }, 18.0).color(if suggesting { theme::suggest() } else { theme::icon() }))
        .children((win_w >= 1400.0).then(|| text(if suggesting { "Suggesting" } else { "Editing" }).font(theme::UI_MEDIUM).color(if suggesting { theme::suggest() } else { theme::text() })))
        .child(icon(&ic::ARROW_DROP_DOWN, 18.0).color(theme::icon()))
        .help("Editing mode")
        .label("Editing mode");
    let modes = vec![
        MenuEntry::item(item("Editing", Cmd::Suggesting(false)).ico(&ic::EDIT).description("Edit document directly").checked(!suggesting).selected(!suggesting).shortcut("Ctrl+Alt+Shift+Z")),
        MenuEntry::item(item("Suggesting", Cmd::Suggesting(true)).ico(&ic::RATE_REVIEW).description("Edits become suggestions").checked(suggesting).selected(suggesting).shortcut("Ctrl+Alt+Shift+X")),
    ];
    pill = pill.child(spacer()).child(dropdown(s, k, layer, "dd-mode", mode_btn, modes, 300.0)).child(tool(
        "t-chrome",
        if s.show_chrome { &ic::KEYBOARD_ARROW_UP } else { &ic::KEYBOARD_ARROW_DOWN },
        if s.show_chrome { "Hide the menus (Ctrl+Shift+F)" } else { "Show the menus (Ctrl+Shift+F)" },
        false,
        Cmd::ToggleChrome,
    ));
    row().w_full().px(16.0).pt(if s.show_chrome { 4.0 } else { 8.0 }).pb(8.0).fill(theme::bg()).child(pill.clip_soft(0.0))
}

/// The list style picker: a grid of previews, Google Docs' bullet and numbering menus.
fn list_presets(kind: ListKind) -> El {
    let presets: Vec<[&str; 3]> = match kind {
        ListKind::Bullet => BULLET_PRESETS.to_vec(),
        _ => NUMBER_PRESETS.to_vec(),
    };
    let mut grid = col().gap(6.0).padding(8.0);
    for chunk in presets.chunks(3).enumerate() {
        let (ci, ch) = chunk;
        let mut line = row().gap(6.0);
        for (j, p) in ch.iter().enumerate() {
            let idx = (ci * 3 + j) as u8;
            let mut prev = col().gap(3.0).padding(6.0);
            for (lvl, label) in p.iter().enumerate() {
                prev = prev.child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .pl(lvl as f32 * 8.0)
                        .child(text(label.to_string()).font(rune::tok::TextStyle::new(9.0, 400.0)).color(theme::text()))
                        .child(el().w(22.0 - lvl as f32 * 8.0).h(2.0).fill(Color::srgb(0xC4C7C5))),
                );
            }
            line = line.child(
                prev.w(52.0)
                    .h(56.0)
                    .radius(4.0)
                    .outline(1.0, 0.0, theme::border())
                    .hover(theme::hover())
                    .on_press(move |s: &mut App, tx: &mut Tx| cmd::run(s, Cmd::ListPreset(kind, idx), tx)),
            );
        }
        grid = grid.child(line);
    }
    grid
}

type Color_ = quire_model::Color;

fn fmt_size(p: f32) -> String {
    if (p - p.round()).abs() < 0.01 { format!("{}", p.round() as i32) } else { format!("{p:.1}") }
}

/// The document outline: headings, click to go there.
pub fn outline(s: &App) -> El {
    let mut list = col().w_full();
    // Collect headings first so we know which ones have children (collapsible) and which section the caret is inside.
    let mut headings: Vec<(usize, u8, String)> = Vec::new();
    for (i, b) in s.ed.doc.body.iter().enumerate() {
        let Block::Para(p) = b else { continue };
        let r = s.ed.doc.styles.resolve_para(&p.props, &s.ed.doc.numbering);
        let Some(level) = r.outline_level.filter(|l| *l < 6) else { continue };
        let t = p.plain_text();
        if t.trim().is_empty() {
            continue;
        }
        headings.push((i, level, t.trim().to_owned()));
    }
    let caret_blk = s.ed.sel.focus.path.first().copied().unwrap_or(0) as usize;
    let active_heading = headings.iter().rfind(|(i, _, _)| *i <= caret_blk).map(|(i, _, _)| *i);
    let mut hidden_below: Option<u8> = None;
    for (hi, &(i, level, ref label)) in headings.iter().enumerate() {
        if let Some(hl) = hidden_below {
            if level > hl {
                continue;
            }
            hidden_below = None;
        }
        let has_children = headings.get(hi + 1).is_some_and(|&(_, nl, _)| nl > level);
        let collapsed = has_children && s.outline_collapsed.contains(&i);
        if collapsed {
            hidden_below = Some(level);
        }
        let current = active_heading == Some(i);
        let chev = if has_children {
            row()
                .size(18.0, 18.0)
                .center()
                .radius(9.0)
                .hover(theme::hover())
                .cursor(rune::Cursor::Pointer)
                .child(text(if collapsed { "▸" } else { "▾" }).font(theme::UI_SMALL).color(theme::text_dim()))
                .on_press(move |s: &mut App| {
                    if !s.outline_collapsed.remove(&i) {
                        s.outline_collapsed.insert(i);
                    }
                })
        } else {
            el().size(18.0, 18.0)
        };
        // Docs' outline: a guide line down the left, blue beside the heading the caret is under.
        list = list.child(
            row()
                .w_full()
                .h(36.0)
                .center_y()
                .child(el().w(2.0).h(if current { 16.0 } else { 36.0 }).fill(if current { theme::accent() } else { theme::track() }))
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(32.0)
                        .ml(6.0)
                        .pl(level as f32 * 12.0)
                        .pr(8.0)
                        .gap(2.0)
                        .center_y()
                        .radius(4.0)
                        .hover(theme::hover())
                        .child(chev)
                        .child(text(label.clone()).font(theme::UI).color(if current { theme::accent() } else { theme::text_dim() }).truncate()),
                )
                .on_press(move |s: &mut App, tx: &mut Tx| {
                    let p = Pos::body(&[i as u32], 0);
                    s.ed.move_to(p, false);
                    // Put the heading near the top of the view.
                    if let Some((page, _, y, _)) = s.layout.caret(&s.ed.sel.focus, None) {
                        let k = s.k();
                        let top = s.page_tops.get(page as usize).copied().unwrap_or(0.0) + y * k - 24.0;
                        let [_, vh, vw] = s.scroll.get();
                        s.scroll.set([top.max(0.0), vh, vw]);
                        tx.scroll_to(crate::state::DOC_SCROLL, 0.0, top.max(0.0));
                    }
                }),
        );
    }
    if headings.is_empty() {
        list = list.child(text("Headings you add to the document will appear here.").font(TextStyle::new(13.0, 400.0).lh(16.0)).color(theme::text_dim()).wrap());
    }
    col()
        .w(240.0)
        .h_full()
        .px(16.0)
        .pt(16.0)
        .gap(12.0)
        .fill(theme::bg())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .key("outline-close")
                        .size(32.0, 32.0)
                        .center()
                        .radius(16.0)
                        .hover(theme::hover())
                        .child(icon(&ic::ARROW_BACK, 20.0).color(theme::icon()))
                        .help("Hide the outline")
                        .on_press(|s: &mut App, tx: &mut Tx| cmd::run(s, Cmd::ToggleOutline, tx)),
                )
                .child(text("Outline").font(theme::UI_MEDIUM).color(theme::text_dim())),
        )
        .child(col().w_full().scroll(rune::ScrollSpec::default()).grow(1.0).min_h(0.0).child(list))
}

/// What a ruler drag moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RulerMark {
    First,
    Left,
    Right,
    MarginLeft,
    MarginRight,
}

/// The horizontal ruler over the caret's page: margins shaded, inch numbers, and indent markers
/// (first line, left, right) and margins you drag to change.
pub fn ruler(s: &App) -> El {
    let k = s.k();
    let pi = s.layout.caret(&s.ed.sel.focus, s.caret_page).map_or(0, |c| c.0 as usize);
    let Some(page) = s.layout.pages.get(pi).or(s.layout.pages.first()) else { return el() };
    let w = page.w * k;
    let blue = theme::accent();
    const H: f32 = 20.0;
    let mut r = el().key("ruler").w(w).h(H);
    let (ml, mr) = match s.ruler_drag {
        Some((RulerMark::MarginLeft, x)) => (x, page.margin_right),
        Some((RulerMark::MarginRight, x)) => (page.margin_left, page.w - x),
        _ => (page.margin_left, page.margin_right),
    };
    // Ticks every eighth of an inch, half inches taller, numbers every inch from the margin; as
    // in Docs the margins show only in the ticks' tone (darker outside the text).
    let left = ml;
    let step = 9.0;
    let mut t = -((left / step).floor()) * step;
    while left + t <= page.w + 0.01 {
        let x = (left + t) * k;
        let inch = (t / 72.0).round();
        let is_inch = (t - inch * 72.0).abs() < 0.1;
        let in_margin = left + t < ml - 0.1 || left + t > page.w - mr + 0.1;
        if is_inch && inch != 0.0 {
            let label = format!("{}", (inch as i32).abs());
            r = r.child(text(label).font(TextStyle::new(11.0, 400.0)).color(theme::text_dim()).absolute(x - 3.0, 1.0));
        } else if !is_inch || inch == 0.0 {
            let half = (t / 36.0 - (t / 36.0).round()).abs() < 0.01;
            let h = if half { 8.0 } else { 4.0 };
            r = r.child(el().absolute(x, H - h - 1.0).size(1.0, h).fill(if in_margin { theme::outline() } else { theme::divider() }));
        }
        t += step;
    }
    // Indent markers of the caret's paragraph: a bar for the first line over a triangle for the
    // left indent, and a triangle for the right.
    if let Some((_, pp, _)) = s.layout.locate(&s.ed.sel.focus, s.caret_page) {
        let g = &pp.layout.geom;
        let mut lx = pp.x + g.left;
        let mut fx = pp.x + g.left + g.first;
        let mut rx = pp.x + pp.layout.width - g.right;
        match s.ruler_drag {
            Some((RulerMark::First, x)) => fx = x,
            Some((RulerMark::Left, x)) => {
                fx += x - lx;
                lx = x;
            }
            Some((RulerMark::Right, x)) => rx = x,
            _ => {}
        }
        r = r.child(el().absolute(fx * k - 6.0, 0.0).size(12.0, 4.0).fill(blue).radius(1.0).help("First line indent").cursor(rune::Cursor::ResizeEw));
        r = r.child(icon(&ic::ARROW_DROP_DOWN, 24.0).color(blue).absolute(lx * k - 12.0, -3.0).help("Left indent"));
        r = r.child(icon(&ic::ARROW_DROP_DOWN, 24.0).color(blue).absolute(rx * k - 12.0, -3.0).help("Right indent"));
    }
    if let Some((_, x)) = s.ruler_drag {
        r = r.child(el().absolute(x * k, 0.0).size(1.0, H).fill(blue));
    }
    let r = r.cursor(rune::Cursor::Default).on_drag(move |s: &mut App, d: &mut rune::Drag, tx: &mut Tx| ruler_drag(s, pi, d, tx));
    // Over the page: the same origin the pages use (pages narrower than the widest center).
    let widest = s.layout.pages.iter().map(|p| p.w).fold(0.0, f32::max) * k;
    col()
        .w_full()
        .fill(theme::bg())
        .child(row().w_full().h(H).pl(s.page_origin() + (widest - w) / 2.0).child(r))
        .child(el().w_full().h(1.0).fill(theme::divider()))
}

fn ruler_drag(s: &mut App, pi: usize, d: &mut rune::Drag, tx: &mut Tx) {
    let k = s.k();
    let Some(page) = s.layout.pages.get(pi) else { return };
    let x = (d.x / k).clamp(0.0, page.w);
    match d.phase {
        rune::Phase::Down => {
            // The nearest marker within reach: indents on their rows, margins anywhere else.
            let mut best: Option<(RulerMark, f32)> = None;
            let consider = |m: RulerMark, at: f32, best: &mut Option<(RulerMark, f32)>| {
                let dist = (at - x).abs() * k;
                if dist <= 8.0 && best.is_none_or(|(_, bd)| dist < bd) {
                    *best = Some((m, dist));
                }
            };
            if let Some((_, pp, _)) = s.layout.locate(&s.ed.sel.focus, s.caret_page) {
                let g = &pp.layout.geom;
                if d.y < 5.0 {
                    consider(RulerMark::First, pp.x + g.left + g.first, &mut best);
                } else {
                    consider(RulerMark::Left, pp.x + g.left, &mut best);
                    consider(RulerMark::Right, pp.x + pp.layout.width - g.right, &mut best);
                }
            }
            if best.is_none() {
                consider(RulerMark::MarginLeft, page.margin_left, &mut best);
                consider(RulerMark::MarginRight, page.w - page.margin_right, &mut best);
            }
            s.ruler_drag = best.map(|(m, _)| (m, x));
        }
        rune::Phase::Move => {
            if let Some((m, _)) = s.ruler_drag {
                // Snap to eighths of an inch.
                let snapped = (x / 9.0).round() * 9.0;
                s.ruler_drag = Some((m, snapped));
            }
        }
        rune::Phase::Up => {
            if let Some((m, x)) = s.ruler_drag.take()
                && !d.cancelled()
            {
                apply_ruler(s, m, x, tx);
            }
        }
    }
}

fn apply_ruler(s: &mut App, m: RulerMark, x: f32, tx: &mut Tx) {
    s.ed.now = s.now;
    let tw = |pt: f32| units::pt_to_twips(pt);
    match m {
        RulerMark::MarginLeft | RulerMark::MarginRight => {
            let i = s.ed.sel.focus.path.first().copied().unwrap_or(0) as usize;
            let sect = s.ed.doc.section_at(i.min(s.ed.doc.body.len().saturating_sub(1))).clone();
            let v = if m == RulerMark::MarginLeft { tw(x) } else { sect.page_w - tw(x) };
            let v = v.clamp(0, sect.page_w / 2 - 720);
            s.ed.checkpoint(EditKind::Other);
            set_section(s, i, |sect| {
                if m == RulerMark::MarginLeft {
                    sect.margin_left = v;
                } else {
                    sect.margin_right = v;
                }
            });
        }
        _ => {
            let Some((_, pp, _)) = s.layout.locate(&s.ed.sel.focus, s.caret_page) else { return };
            let g = pp.layout.geom.clone();
            let (col_x, width) = (pp.x, pp.layout.width);
            let (left, first, right) = (g.left, g.first, g.right);
            s.ed.format_para(move |p| match m {
                RulerMark::First => p.indent_first = Some(tw(x - col_x - left)),
                RulerMark::Left => {
                    p.indent_left = Some(tw((x - col_x).max(0.0)));
                    p.indent_first = Some(tw(first));
                }
                RulerMark::Right => p.indent_right = Some(tw((col_x + width - x).max(0.0))),
                _ => {}
            });
            let _ = right;
        }
    }
    s.after_edit(tx);
}

/// Changes the section that block `i` is in.
pub fn set_section(s: &mut App, i: usize, f: impl Fn(&mut Section)) {
    let owner = s.ed.doc.body[i.min(s.ed.doc.body.len())..].iter().position(|b| b.as_para().is_some_and(|p| p.section.is_some())).map(|k| i + k);
    match owner {
        Some(k) => {
            if let Some(p) = s.ed.doc.para_mut(Story::Body, &[k as u32])
                && let Some(sect) = p.section.as_mut()
            {
                f(std::sync::Arc::make_mut(sect));
                p.touch();
            }
        }
        None => f(std::sync::Arc::make_mut(&mut s.ed.doc.final_section)),
    }
}

/// The find bar (Ctrl+F) at the top right of the document.
pub fn find_bar(s: &App) -> Option<El> {
    if !s.find_bar {
        return None;
    }
    let n = s.find.matches.len();
    let status = if s.find.query.text.is_empty() { String::new() } else if n == 0 { "0 of 0".into() } else { format!("{} of {n}", s.find.current.min(n - 1) + 1) };
    let small = |key: &'static str, i: &'static Icon, label: &'static str, f: fn(&mut App, &mut Tx)| {
        row().key(key).size(32.0, 32.0).center().radius(16.0).hover(theme::hover()).child(icon(i, 20.0).color(theme::icon())).help(label).label(label).role("button").on_press(f)
    };
    let input = text_input(&s.find.query, theme::UI)
        .key("find-bar-query")
        .single_line()
        .w(200.0)
        .h(32.0)
        .px(8.0)
        .py(7.0)
        .placeholder("Find in document", theme::text_dim())
        .color(theme::text())
        .on_edit(|s: &mut App| &mut s.find.query)
        .on_submit(|s: &mut App, tx: &mut Tx| s.find_step(true, tx));
    Some(
        row()
            .key("find-bar")
            .h(48.0)
            .px(8.0)
            .gap(4.0)
            .center_y()
            .radius(8.0)
            .fill(theme::panel())
            .shadow(2.0, 10.0, Color::srgba_u8(0, 0, 0, if theme::is_dark() { 110 } else { 40 }))
            .child(input)
            .child(text(status).font(theme::UI_SMALL).color(theme::text_dim()).w(60.0))
            .child(el().w(1.0).h(24.0).fill(theme::divider()))
            .child(small("find-prev", &ic::KEYBOARD_ARROW_UP, "Previous (Shift+Enter)", |s, tx| s.find_step(false, tx)))
            .child(small("find-next", &ic::KEYBOARD_ARROW_DOWN, "Next (Enter)", |s, tx| s.find_step(true, tx)))
            .child(small("find-more", &ic::MORE_VERT, "Find and replace", |s, tx| {
                s.find_bar = false;
                cmd::run(s, Cmd::FindReplace, tx)
            }))
            .child(small("find-close", &ic::CLOSE, "Close (Esc)", |s, tx| {
                s.find_bar = false;
                s.find.matches.clear();
                tx.blur();
            }))
            .on_press(|_: &mut App| {}),
    )
}

/// The word count chip at the bottom left of the document.
pub fn word_chip(s: &App) -> Option<El> {
    if !s.prefs.word_count_chip {
        return None;
    }
    let (w, _, _) = s.ed.counts(false);
    let sel = if s.ed.sel.is_collapsed() { String::new() } else { format!("{} of ", s.ed.selected_text().split_whitespace().count()) };
    Some(
        row()
            .key("word-chip")
            .h(36.0)
            .px(14.0)
            .center_y()
            .radius(8.0)
            .fill(theme::panel())
            .shadow(1.0, 6.0, Color::srgba_u8(60, 64, 67, 60))
            .hover(theme::hover())
            .child(text(format!("{sel}{w} word{}", if w == 1 { "" } else { "s" })).font(theme::UI_MEDIUM).color(theme::text()))
            .help("Word count (Ctrl+Shift+C)")
            .on_press(|s: &mut App, tx: &mut Tx| cmd::run(s, Cmd::WordCount, tx)),
    )
}

/// The button that brings the outline back when it's hidden.
pub fn outline_button() -> El {
    row()
        .key("outline-open")
        .size(40.0, 40.0)
        .center()
        .radius(20.0)
        .fill(theme::panel())
        .shadow(1.0, 4.0, Color::srgba_u8(60, 64, 67, 50))
        .hover(theme::hover())
        .child(icon(&ic::LIST, 22.0).color(theme::icon()))
        .help("Show the outline")
        .on_press(|s: &mut App, tx: &mut Tx| cmd::run(s, Cmd::ToggleOutline, tx))
}

/// A dialog button: a filled pill (primary) or blue text (secondary), 40 pt tall.
fn button(label: &str, primary: bool, f: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    row()
        .h(40.0)
        .px(if primary { 24.0 } else { 12.0 })
        .center()
        .radius(20.0)
        .fill(if primary { theme::accent() } else { Color::TRANSPARENT })
        .hover(if primary { Color::srgba_u8(255, 255, 255, 30) } else { theme::hover() })
        .focus_ring(2.0, 2.0, theme::accent())
        .child(text(label.to_owned()).font(theme::UI_MEDIUM).color(if primary { theme::on_accent() } else { theme::accent() }))
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .on_press(move |s: &mut App, tx: &mut Tx| {
            f(s, tx);
            // A closed dialog hands the keyboard back to the document.
            if s.dialog.is_none() {
                tx.blur();
            }
        })
}

/// An outlined text field (Material 3: 40 pt, 4 pt corners, a blue edge while typing).
fn field(edit: &TextEdit, key: &'static str, placeholder: &str, lens: fn(&mut App) -> &mut TextEdit) -> El {
    text_input(edit, theme::UI)
        .key(key)
        .single_line()
        .w_full()
        .h(40.0)
        .px(14.0)
        .align_y(rune::Align::Center)
        .radius(4.0)
        .outline(1.0, 0.0, theme::outline())
        .focus_ring(2.0, -1.0, theme::accent())
        .focus_ring_always()
        .placeholder(placeholder.to_owned(), theme::text_dim())
        .color(theme::text())
        .on_edit(lens)
}

/// A Material 3 dialog surface: 28 pt corners, a 24 pt title, 24 pt padding.
fn card(title: &str, w: f32, body: El) -> El {
    col()
        .w(w)
        .padding(24.0)
        .gap(16.0)
        .radius(28.0)
        .fill(theme::panel())
        .shadow(4.0, 24.0, Color::srgba_u8(0, 0, 0, if theme::is_dark() { 110 } else { 50 }))
        .child(text(title.to_owned()).font(TextStyle::new(24.0, 400.0).lh(32.0)).color(theme::text()))
        .child(body)
        .on_press(|_: &mut App| {})
}

/// A read-only page and a list of saved versions. No editor input handlers.
pub fn versions(s: &App, (w, h): (f32, f32)) -> El {
    let rail = if w < 800.0 { 204.0 } else { 272.0 };
    let mut top = row().w_full().h(64.0).px(12.0).gap(8.0).center_y().fill(theme::panel())
        .child(button("Back", false, |s, _| s.dialog = None))
        .child(text("Version history").font(theme::UI).color(theme::text()))
        .child(spacer());
    let mut list = col().w_full().gap(4.0).padding(12.0);
    for (i, v) in s.versions.iter().enumerate() {
        let active = s.version_preview.as_ref().is_some_and(|p| p.index == i);
        let secs = (v.ms / 1000) as i64;
        let label = format!("{}{}", cmd::date_at(secs), if i == 0 { " · latest" } else { "" });
        list = list.child(col().w_full().padding(12.0).gap(4.0).radius(10.0)
            .fill(if active { theme::active() } else { Color::TRANSPARENT })
            .hover(theme::hover()).cursor(rune::Cursor::Pointer)
            .child(text(label).font(theme::UI).color(theme::text()))
            .child(text(format!("{} · {}", cmd::time_at(secs), human_size(v.size))).font(theme::UI_SMALL).color(theme::text_dim()))
            .on_press(move |s: &mut App| crate::history::preview(s, i)));
    }
    let mut pane = col().w(w - rail).h(h - 64.0).center().gap(12.0);
    if let Some(p) = &s.version_preview {
        let i = p.index;
        if p.confirming {
            top = top.child(button("Cancel", false, |s, _| {
                if let Some(p) = &mut s.version_preview { p.confirming = false; }
            })).child(button("Confirm restore", true, move |s, tx| cmd::run(s, Cmd::RestoreVersion(i), tx)));
        } else if s.ed.is_dirty() {
            top = top.child(text("Save your changes before opening a copy or restoring.").font(theme::UI_SMALL).color(theme::text_dim()).wrap());
        } else {
            top = top.child(button("Open a copy", false, move |s, tx| cmd::run(s, Cmd::OpenVersion(i), tx)))
                .child(button("Restore this version", true, |s, _| {
                    if let Some(p) = &mut s.version_preview { p.confirming = true; }
                }));
        }
        let pages = &p.view.layout.pages;
        if let Some(page) = pages.get(p.page) {
            let k = ((w - rail - 32.0) / page.w.max(1.0)).min((h - 148.0) / page.h.max(1.0)).max(0.01);
            let mut kids = Vec::new();
            quire_rune::page_content(&*p.view, page, p.view.ed.doc.settings.page_color(), k, false, &mut kids);
            pane = pane.child(el().size(page.w * k, page.h * k).fill(Color::WHITE)
                .outline(1.0, 0.0, theme::border()).clip_soft(0.0).children(kids).inert())
                .child(row().center_y().gap(8.0)
                    .children((p.page > 0).then(|| button("Previous", false, |s, _| crate::history::step(s, -1))))
                    .child(text(format!("Page {} of {}", p.page + 1, pages.len())).font(theme::UI).color(theme::text()))
                    .children((p.page + 1 < pages.len()).then(|| button("Next", false, |s, _| crate::history::step(s, 1)))));
        }
    } else {
        let message = if s.versions.is_empty() { "No saved versions yet. A copy is kept each time you save." } else { "Choose a version to preview." };
        pane = pane.child(text(message).font(theme::UI).color(theme::text_dim()).wrap());
    }
    col().w_full().h_full().fill(theme::bg()).child(top)
        .child(row().w_full().child(pane).child(col().w(rail).h(h - 64.0).fill(theme::panel()).scroll(rune::ScrollSpec::default()).child(list)))
}

/// The open dialog, if any, over a scrim.
pub fn dialog(s: &App) -> Option<El> {
    let d = s.dialog.as_ref()?;
    let body = match d {
        Dialog::FindReplace => {
            let n = s.find.matches.len();
            let status = if s.find.query.text.is_empty() { String::new() } else if n == 0 { "No results".into() } else { format!("{} of {n}", s.find.current.min(n - 1) + 1) };
            card(
                "Find and replace",
                440.0,
                col()
                    .gap(12.0)
                    .w_full()
                    .child(field(&s.find.query, "find-query", "Find", |s| &mut s.find.query).on_submit(|s: &mut App, tx: &mut Tx| s.find_step(true, tx)))
                    .child(field(&s.find.replace, "find-replace", "Replace with", |s| &mut s.find.replace))
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(
                                row()
                                    .gap(6.0)
                                    .center_y()
                                    .child(el().size(16.0, 16.0).radius(3.0).outline(1.5, 0.0, theme::icon()).fill(if s.find.match_case { theme::accent() } else { Color::TRANSPARENT }))
                                    .child(text("Match case").font(theme::UI_SMALL).color(theme::text()))
                                    .on_press(|s: &mut App| {
                                        s.find.match_case = !s.find.match_case;
                                        s.run_find();
                                    }),
                            )
                            .child(
                                row()
                                    .gap(6.0)
                                    .center_y()
                                    .child(el().size(16.0, 16.0).radius(3.0).outline(1.5, 0.0, theme::icon()).fill(if s.find.regex { theme::accent() } else { Color::TRANSPARENT }))
                                    .child(text("Regular expressions").font(theme::UI_SMALL).color(theme::text()))
                                    .help("Patterns like \\d+ or (\\w+)@; use $1 in the replacement")
                                    .on_press(|s: &mut App| {
                                        s.find.regex = !s.find.regex;
                                        s.run_find();
                                    }),
                            )
                            .child(spacer())
                            .child(text(s.find.error.clone().unwrap_or(status)).font(theme::UI_SMALL).color(if s.find.error.is_some() { Color::srgb(0xD93025) } else { theme::text_dim() })),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .child(button("Replace all", false, |s, tx| {
                                let n = s.replace_all(tx);
                                s.toast(format!("Replaced {n} occurrence{}", if n == 1 { "" } else { "s" }));
                            }))
                            .child(button("Replace", false, |s, tx| s.replace_one(tx)))
                            .child(spacer())
                            .child(button("Previous", false, |s, tx| s.find_step(false, tx)))
                            .child(button("Next", true, |s, tx| s.find_step(true, tx))),
                    ),
            )
        }
        Dialog::WordCount => {
            let (w_all, c_all, c_nosp_all, p_all) = s.ed.counts_detailed(true);
            let has_sel = !s.ed.sel.is_collapsed();
            let (w_sel, c_sel, c_nosp_sel, p_sel) = if has_sel {
                s.ed.counts_detailed(false)
            } else {
                (w_all, c_all, c_nosp_all, p_all)
            };
            let fmt = |sel_v: usize, all_v: usize| {
                if has_sel {
                    format!("{sel_v} of {all_v}")
                } else {
                    all_v.to_string()
                }
            };
            let pages = s.layout.pages.len();
            let line = |k: &str, v: String| {
                row()
                    .w_full()
                    .child(text(k.to_owned()).font(theme::UI).color(theme::text()))
                    .child(spacer())
                    .child(text(v).font(theme::UI_MEDIUM).color(theme::text()))
            };
            let show_chip = s.prefs.word_count_chip;
            card(
                "Word count",
                380.0,
                col()
                    .gap(10.0)
                    .w_full()
                    .child(line("Pages", pages.to_string()))
                    .child(line("Words", fmt(w_sel, w_all)))
                    .child(line("Characters", fmt(c_sel, c_all)))
                    .child(line("Characters excluding spaces", fmt(c_nosp_sel, c_nosp_all)))
                    .child(line("Paragraphs", fmt(p_sel, p_all)))
                    .child(el().w_full().h(1.0).fill(theme::divider()).my(2.0))
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .cursor(rune::Cursor::Pointer)
                            .child(
                                checkbox(show_chip),
                            )
                            .child(text("Display word count while typing").font(theme::UI).color(theme::text()))
                            .on_press(|s: &mut App, tx: &mut Tx| cmd::run(s, Cmd::ToggleWordCountChip, tx)),
                    )
                    .child(row().w_full().child(spacer()).child(button("OK", true, |s, _| s.dialog = None))),
            )
        }
        Dialog::Link => card(
            "Link",
            440.0,
            col()
                .gap(12.0)
                .w_full()
                .child(field(&s.link_edit, "link-url", "Paste a link, or search headings and bookmarks", |s| &mut s.link_edit).on_submit(|s: &mut App, tx: &mut Tx| {
                    let url = s.link_edit.text.clone();
                    s.dialog = None;
                    cmd::apply_link(s, &url, tx);
                }))
                .child(link_targets(s))
                .child(
                    row()
                        .gap(8.0)
                        .child(button("Remove link", false, |s, tx| {
                            s.dialog = None;
                            cmd::apply_link(s, "", tx);
                        }))
                        .child(spacer())
                        .child(button("Cancel", false, |s, _| s.dialog = None))
                        .child(button("Apply", true, |s, tx| {
                            let url = s.link_edit.text.clone();
                            s.dialog = None;
                            cmd::apply_link(s, &url, tx);
                        })),
                ),
        ),
        Dialog::Details => {
            let (w, c, p) = s.ed.counts(false);
            let line = |k: &str, v: String| {
                row().w_full().gap(16.0).child(text(k.to_owned()).font(theme::UI_SMALL).color(theme::text_dim()).w(110.0)).child(text(v).font(theme::UI).color(theme::text()).wrap().grow(1.0).min_w(0.0))
            };
            let meta = s.path.as_ref().and_then(|p| std::fs::metadata(p).ok());
            let size = meta.as_ref().map_or_else(|| "—".to_owned(), |m| human_size(m.len()));
            let modified = meta.and_then(|m| m.modified().ok()).map_or_else(|| "—".to_owned(), fmt_time);
            let format = match s.ed.doc.preserved.format {
                SourceFormat::Docx => "Microsoft Word (.docx)",
                SourceFormat::Odt => "OpenDocument Text (.odt)",
                SourceFormat::Doc => "Word 97–2003 (.doc)",
                SourceFormat::Md => "Markdown",
                SourceFormat::Html => "Web page",
                SourceFormat::Txt => "Plain text",
                _ => "New document",
            };
            card(
                "Document details",
                480.0,
                col()
                    .gap(10.0)
                    .w_full()
                    .child(line("Location", s.path.as_ref().map_or_else(|| "Not saved yet".to_owned(), |p| p.display().to_string())))
                    .child(line("Format", format.to_owned()))
                    .child(line("Size", size))
                    .child(line("Modified", modified))
                    .child(line("Pages", s.layout.pages.len().to_string()))
                    .child(line("Words", w.to_string()))
                    .child(line("Characters", c.to_string()))
                    .child(line("Paragraphs", p.to_string()))
                    .child(line("Images", s.ed.doc.media.len().to_string()))
                    .child(row().w_full().child(spacer()).child(button("Close", true, |s, _| s.dialog = None))),
            )
        }
        Dialog::SpecialChars(tab) => {
            let tab = *tab;
            let mut tabs = row().gap(4.0).w_full();
            for (i, (name, _)) in SPECIAL.iter().enumerate() {
                let on = i == tab;
                tabs = tabs.child(
                    row()
                        .h(30.0)
                        .px(12.0)
                        .center_y()
                        .radius(15.0)
                        .fill(if on { theme::active() } else { Color::TRANSPARENT })
                        .hover(theme::hover())
                        .child(text(*name).font(if on { theme::UI_MEDIUM } else { theme::UI_SMALL }).color(theme::text()))
                        .on_press(move |s: &mut App| s.dialog = Some(Dialog::SpecialChars(i))),
                );
            }
            let mut grid = col().gap(4.0);
            let chars: Vec<&'static str> = SPECIAL[tab.min(SPECIAL.len() - 1)].1.split_whitespace().collect();
            for chunk in chars.chunks(12) {
                let mut r = row().gap(4.0);
                for &ch in chunk {
                    let code = ch.chars().next().map_or(0, |c| c as u32);
                    r = r.child(
                        row()
                            .size(40.0, 40.0)
                            .center()
                            .radius(6.0)
                            .outline(1.0, 0.0, theme::border())
                            .hover(theme::hover())
                            .child(text(ch.to_string()).font(rune::tok::TextStyle::new(20.0, 400.0)).color(theme::text()))
                            .help(format!("U+{code:04X}"))
                            .on_press(move |s: &mut App, tx: &mut Tx| {
                                s.ed.now = s.now;
                                s.ed.type_text(&ch.to_string());
                                s.ed.break_group();
                                s.after_edit(tx);
                            }),
                    );
                }
                grid = grid.child(r);
            }
            card(
                "Insert special characters",
                640.0,
                col().gap(14.0).w_full().child(tabs).child(grid).child(row().w_full().child(spacer()).child(button("Done", true, |s, _| s.dialog = None))),
            )
        }
        Dialog::Spacing => {
            let keys = ["sp-line", "sp-before", "sp-after"];
            let labels = ["Line spacing", "Before (pt)", "After (pt)"];
            let lenses: [fn(&mut App) -> &mut TextEdit; 3] = [|s| &mut s.spacing_fields[0], |s| &mut s.spacing_fields[1], |s| &mut s.spacing_fields[2]];
            let mut body = col().gap(10.0).w_full().child(text("Line spacing is a multiple (1.15) or points (14pt).").font(theme::UI_SMALL).color(theme::text_dim()).wrap());
            for i in 0..3 {
                body = body.child(
                    row()
                        .gap(12.0)
                        .center_y()
                        .child(text(labels[i]).font(theme::UI).color(theme::text()).w(110.0))
                        .child(el().w(140.0).child(field(&s.spacing_fields[i], keys[i], "", lenses[i]).on_submit(|s: &mut App, tx: &mut Tx| apply_spacing(s, tx)))),
                );
            }
            card(
                "Custom spacing",
                400.0,
                body.child(row().gap(8.0).child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button("Apply", true, apply_spacing))),
            )
        }
        Dialog::TableProps => table_dialog(s),
        Dialog::ParaBorders => border_dialog(s),
        Dialog::Watermark => watermark_dialog(s),
        Dialog::ImageOptions => image_options(s),
        Dialog::Equation => {
            const TABS: &[(&str, &[(&str, &str)])] = &[
                (
                    "Structures",
                    &[
                        ("a/b", r"\frac{a}{b}"),
                        ("√x", r"\sqrt{x}"),
                        ("ⁿ√x", r"\sqrt[n]{x}"),
                        ("xⁿ", "x^{n}"),
                        ("xᵢ", "x_{i}"),
                        ("Σ", r"\sum_{i=1}^{n} "),
                        ("∫", r"\int_{a}^{b} "),
                        ("lim", r"\lim_{x \to 0} "),
                        ("( )", r"\left( x \right)"),
                        ("[2×2]", r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}"),
                    ],
                ),
                (
                    "Greek",
                    &[
                        ("α", r"\alpha "), ("β", r"\beta "), ("γ", r"\gamma "), ("δ", r"\delta "),
                        ("ε", r"\epsilon "), ("θ", r"\theta "), ("λ", r"\lambda "), ("μ", r"\mu "),
                        ("π", r"\pi "), ("σ", r"\sigma "), ("φ", r"\phi "), ("ω", r"\omega "),
                        ("Δ", r"\Delta "), ("Σ", r"\Sigma "), ("Ω", r"\Omega "),
                    ],
                ),
                (
                    "Operators",
                    &[
                        ("±", r"\pm "), ("×", r"\times "), ("÷", r"\div "), ("·", r"\cdot "),
                        ("≠", r"\ne "), ("≤", r"\le "), ("≥", r"\ge "), ("≈", r"\approx "),
                        ("∞", r"\infty "), ("∂", r"\partial "), ("∇", r"\nabla "), ("∈", r"\in "),
                        ("→", r"\to "), ("⇒", r"\Rightarrow "), ("∀", r"\forall "),
                    ],
                ),
            ];
            let tab_idx = s.equation_tab.min(TABS.len() - 1);
            let mut tabs_row = row().gap(4.0).w_full();
            for (ti, (label, _)) in TABS.iter().enumerate() {
                let on = ti == tab_idx;
                tabs_row = tabs_row.child(
                    row()
                        .h(26.0)
                        .px(10.0)
                        .center_y()
                        .radius(13.0)
                        .fill(if on { theme::active() } else { Color::TRANSPARENT })
                        .hover(theme::hover())
                        .cursor(rune::Cursor::Pointer)
                        .child(text(*label).font(theme::UI_SMALL).color(if on { theme::accent() } else { theme::text() }))
                        .on_press(move |s: &mut App| s.equation_tab = ti),
                );
            }
            let mut grid = col().gap(6.0).w_full();
            for chunk in TABS[tab_idx].1.chunks(5) {
                let mut r = row().gap(6.0).w_full();
                for &(disp, snippet) in chunk {
                    r = r.child(
                        row()
                            .grow(1.0)
                            .h(30.0)
                            .center()
                            .radius(6.0)
                            .fill(theme::toolbar())
                            .hover(theme::hover())
                            .cursor(rune::Cursor::Pointer)
                            .child(text(disp).font(theme::UI_SMALL).color(theme::text()))
                            .on_press(move |s: &mut App, tx: &mut Tx| {
                                let mut next = s.equation.text.clone();
                                next.push_str(snippet);
                                s.equation = TextEdit::new(next);
                                tx.focus("eq-src", false);
                            }),
                    );
                }
                grid = grid.child(r);
            }
            card(
                if s.equation_target.is_some() { "Edit equation" } else { "Insert equation" },
                560.0,
                col()
                    .gap(12.0)
                    .w_full()
                    .child(tabs_row)
                    .child(grid)
                    .child(field(&s.equation, "eq-src", r"x^2 + \frac{a}{b}", |s| &mut s.equation).on_submit(|s: &mut App, tx: &mut Tx| cmd::apply_equation(s, tx)))
                    .child(
                        text(r"LaTeX syntax supported directly or via the palette above: \frac{a}{b}, \sqrt{x}, \sum_{i=1}^{n}, \int_0^1, \alpha \pi \le \infty.")
                            .font(theme::UI_SMALL)
                            .color(theme::text_dim())
                            .wrap(),
                    )
                    .child(row().gap(8.0).child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button(if s.equation_target.is_some() { "Update" } else { "Insert" }, true, cmd::apply_equation))),
            )
        }
        Dialog::InsertShape => {
            const SHAPES: &[&str] = &["Rectangle", "Rounded", "Ellipse", "Diamond", "Arrow", "Star", "Callout", "Line →"];
            const FILLS: &[(&str, Option<Rgb>)] = &[
                ("None", None),
                ("Blue", Some(Rgb(0xD3E3FD))),
                ("Green", Some(Rgb(0xCEEAD6))),
                ("Yellow", Some(Rgb(0xFEF7E0))),
                ("Red", Some(Rgb(0xFAD2CF))),
                ("Gray", Some(Rgb(0xE8EAED))),
            ];
            let d = &s.shape_dialog;
            let mut shape_rows = col().gap(6.0).w_full();
            for (ri, chunk) in SHAPES.chunks(4).enumerate() {
                let mut r = row().gap(6.0).w_full();
                for (ci, &label) in chunk.iter().enumerate() {
                    let idx = ri * 4 + ci;
                    let on = d.kind == idx;
                    r = r.child(
                        row()
                            .grow(1.0)
                            .h(30.0)
                            .center()
                            .radius(6.0)
                            .fill(if on { theme::active() } else { theme::toolbar() })
                            .hover(theme::hover())
                            .cursor(rune::Cursor::Pointer)
                            .child(text(label).font(theme::UI_SMALL).color(if on { theme::accent() } else { theme::text() }))
                            .on_press(move |s: &mut App| s.shape_dialog.kind = idx),
                    );
                }
                shape_rows = shape_rows.child(r);
            }
            let mut fill_row = row().gap(6.0).center_y().w_full().child(text("Fill").font(theme::UI_SMALL).color(theme::text_dim()).w(40.0));
            for &(name, col_opt) in FILLS {
                let on = d.fill == col_opt;
                fill_row = fill_row.child(
                    row()
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(13.0)
                        .fill(if on { theme::active() } else { theme::toolbar() })
                        .hover(theme::hover())
                        .cursor(rune::Cursor::Pointer)
                        .child(text(name).font(theme::UI_SMALL).color(if on { theme::accent() } else { theme::text() }))
                        .on_press(move |s: &mut App| s.shape_dialog.fill = col_opt),
                );
            }
            card(
                "Insert drawing",
                480.0,
                col()
                    .gap(12.0)
                    .w_full()
                    .child(shape_rows)
                    .child(fill_row)
                    .child(field(&d.label, "shape-label", "Optional text inside shape…", |s| &mut s.shape_dialog.label).on_submit(cmd::apply_insert_shape))
                    .child(
                        row()
                            .gap(10.0)
                            .w_full()
                            .center_y()
                            .child(text("Width (in)").font(theme::UI_SMALL).color(theme::text_dim()))
                            .child(el().w(72.0).child(field(&d.width, "shape-w", "2.5", |s| &mut s.shape_dialog.width)))
                            .child(text("Height (in)").font(theme::UI_SMALL).color(theme::text_dim()))
                            .child(el().w(72.0).child(field(&d.height, "shape-h", "1.2", |s| &mut s.shape_dialog.height))),
                    )
                    .child(row().gap(8.0).child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button("Insert", true, cmd::apply_insert_shape))),
            )
        }
        Dialog::InsertChart => {
            const CHARTS: &[&str] = &["Column", "Bar", "Line", "Pie"];
            let d = &s.chart_dialog;
            let mut kind_row = row().gap(6.0).w_full();
            for (idx, &label) in CHARTS.iter().enumerate() {
                let on = d.kind == idx;
                kind_row = kind_row.child(
                    row()
                        .grow(1.0)
                        .h(30.0)
                        .center()
                        .radius(6.0)
                        .fill(if on { theme::active() } else { theme::toolbar() })
                        .hover(theme::hover())
                        .cursor(rune::Cursor::Pointer)
                        .child(text(label).font(theme::UI_SMALL).color(if on { theme::accent() } else { theme::text() }))
                        .on_press(move |s: &mut App| s.chart_dialog.kind = idx),
                );
            }
            card(
                if s.chart_target.is_some() { "Edit chart" } else { "Insert chart" },
                520.0,
                col()
                    .gap(10.0)
                    .w_full()
                    .child(kind_row)
                    .child(field(&d.title, "chart-title", "Chart title", |s| &mut s.chart_dialog.title))
                    .child(field(&d.categories, "chart-cats", "Categories (comma-separated, e.g. Q1, Q2, Q3, Q4)", |s| &mut s.chart_dialog.categories))
                    .child(
                        row()
                            .gap(8.0)
                            .w_full()
                            .child(el().w(120.0).child(field(&d.series[0].0, "ch-s0n", "Series 1", |s| &mut s.chart_dialog.series[0].0)))
                            .child(el().grow(1.0).child(field(&d.series[0].1, "ch-s0v", "12, 18, 15, 22", |s| &mut s.chart_dialog.series[0].1))),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .w_full()
                            .child(el().w(120.0).child(field(&d.series[1].0, "ch-s1n", "Series 2", |s| &mut s.chart_dialog.series[1].0)))
                            .child(el().grow(1.0).child(field(&d.series[1].1, "ch-s1v", "15, 21, 19, 28", |s| &mut s.chart_dialog.series[1].1))),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .w_full()
                            .child(el().w(120.0).child(field(&d.series[2].0, "ch-s2n", "Series 3 (optional)", |s| &mut s.chart_dialog.series[2].0)))
                            .child(el().grow(1.0).child(field(&d.series[2].1, "ch-s2v", "Optional values…", |s| &mut s.chart_dialog.series[2].1))),
                    )
                    .child(row().gap(8.0).child(spacer()).child(button("Cancel", false, |s, _| { s.chart_target = None; s.dialog = None; })).child(button(if s.chart_target.is_some() { "Update" } else { "Insert" }, true, cmd::apply_insert_chart))),
            )
        }
        Dialog::VersionHistory => return None,
        Dialog::HeaderFooterOptions => {
            let d = &s.hf_dialog;
            let lenses: [fn(&mut App) -> &mut TextEdit; 2] = [|s| &mut s.hf_dialog.margins[0], |s| &mut s.hf_dialog.margins[1]];
            let mut margins = col().gap(8.0).w_full().child(text("Margins (inches)").font(theme::UI_MEDIUM).color(theme::text()));
            for (i, (label, key)) in [("Header", "hf-head"), ("Footer", "hf-foot")].into_iter().enumerate() {
                margins = margins.child(row().gap(12.0).center_y().child(text(label).font(theme::UI).color(theme::text()).w(70.0)).child(el().w(120.0).child(field(&d.margins[i], key, "0.5", lenses[i]).on_submit(|s: &mut App, tx: &mut Tx| cmd::apply_hf_dialog(s, tx)))));
            }
            let check = |label: &str, on: bool, f: fn(&mut App)| {
                row()
                    .gap(8.0)
                    .center_y()
                    .cursor(rune::Cursor::Pointer)
                    .child(checkbox(on))
                    .child(text(label.to_owned()).font(theme::UI).color(theme::text()))
                    .on_press(move |s: &mut App| f(s))
            };
            card(
                "Header & footer options",
                420.0,
                col()
                    .gap(14.0)
                    .w_full()
                    .child(margins)
                    .child(text("Layout").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(check("Different first page", d.first, |s| s.hf_dialog.first = !s.hf_dialog.first))
                    .child(check("Different odd & even", d.odd_even, |s| s.hf_dialog.odd_even = !s.hf_dialog.odd_even))
                    .child(row().gap(8.0).child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button("Apply", true, cmd::apply_hf_dialog))),
            )
        }
        Dialog::Preferences => {
            let d = &s.prefs_dialog;
            let check = |label: &'static str, on: bool, f: fn(&mut App)| {
                row()
                    .gap(8.0)
                    .center_y()
                    .cursor(rune::Cursor::Pointer)
                    .child(checkbox(on))
                    .child(text(label).font(theme::UI).color(theme::text()))
                    .on_press(move |s: &mut App| f(s))
            };
            let tab_btn = |idx: usize, label: &'static str, active: bool| {
                row()
                    .h(30.0)
                    .px(14.0)
                    .center()
                    .radius(6.0)
                    .cursor(rune::Cursor::Pointer)
                    .fill(if active { theme::active() } else { Color::TRANSPARENT })
                    .hover(theme::hover())
                    .child(text(label).font(theme::UI_MEDIUM).color(if active { theme::accent() } else { theme::text() }))
                    .on_press(move |s: &mut App| s.prefs_dialog.tab = idx)
            };
            let body = if d.tab == 0 {
                col()
                    .gap(10.0)
                    .w_full()
                    .child(check("Use smart quotes", d.smart_quotes, |s| s.prefs_dialog.smart_quotes = !s.prefs_dialog.smart_quotes))
                    .child(check("Automatically capitalize words", d.auto_capitalize, |s| s.prefs_dialog.auto_capitalize = !s.prefs_dialog.auto_capitalize))
                    .child(check("Automatically detect lists", d.auto_lists, |s| s.prefs_dialog.auto_lists = !s.prefs_dialog.auto_lists))
                    .child(check("Automatic substitution", d.auto_substitute, |s| s.prefs_dialog.auto_substitute = !s.prefs_dialog.auto_substitute))
                    .child(check("Show spelling suggestions", d.spellcheck, |s| s.prefs_dialog.spellcheck = !s.prefs_dialog.spellcheck))
                    .child(check("Show grammar suggestions", d.grammar, |s| s.prefs_dialog.grammar = !s.prefs_dialog.grammar))
                    .child(check("Display word count while typing", d.word_count_chip, |s| s.prefs_dialog.word_count_chip = !s.prefs_dialog.word_count_chip))
                    .child(text("Your name (for comments & suggestions)").font(theme::UI_SMALL).color(theme::text_dim()).pt(4.0))
                    .child(field(&d.author, "pref-author", "Name", |s| &mut s.prefs_dialog.author).on_submit(|s: &mut App, _| cmd::apply_prefs(s)))
            } else {
                let mut list = col().gap(4.0).w_full();
                for (i, (from, to)) in d.subs.iter().enumerate() {
                    list = list.child(
                        row()
                            .w_full()
                            .h(28.0)
                            .px(8.0)
                            .radius(4.0)
                            .center_y()
                            .gap(8.0)
                            .hover(theme::hover())
                            .child(el().w(140.0).child(text(from.clone()).font(theme::UI).color(theme::text())))
                            .child(el().grow(1.0).child(text(to.clone()).font(theme::UI).color(theme::text())))
                            .child(
                                el().size(22.0, 22.0)
                                    .radius(4.0)
                                    .center()
                                    .cursor(rune::Cursor::Pointer)
                                    .hover(theme::hover())
                                    .child(rune::icon(&ic::CLOSE, 14.0).color(theme::icon()))
                                    .on_press(move |s: &mut App| {
                                        if i < s.prefs_dialog.subs.len() {
                                            s.prefs_dialog.subs.remove(i);
                                        }
                                    }),
                            ),
                    );
                }
                col()
                    .gap(10.0)
                    .w_full()
                    .child(check("Automatic substitution", d.auto_substitute, |s| s.prefs_dialog.auto_substitute = !s.prefs_dialog.auto_substitute))
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .child(el().w(140.0).child(field(&d.new_from, "sub-from", "Replace", |s| &mut s.prefs_dialog.new_from).on_submit(|s: &mut App, _| cmd::add_pref_sub(s))))
                            .child(el().grow(1.0).child(field(&d.new_to, "sub-to", "With", |s| &mut s.prefs_dialog.new_to).on_submit(|s: &mut App, _| cmd::add_pref_sub(s))))
                            .child(button("Add", false, |s, _| cmd::add_pref_sub(s))),
                    )
                    .child(
                        el().key("prefs-subs-scroll")
                            .h(210.0)
                            .w_full()
                            .scroll(rune::ScrollSpec::default())
                            .child(list),
                    )
            };
            card(
                "Preferences",
                460.0,
                col()
                    .gap(14.0)
                    .w_full()
                    .child(row().gap(6.0).child(tab_btn(0, "General", d.tab == 0)).child(tab_btn(1, "Substitutions", d.tab == 1)))
                    .child(body)
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .child(spacer())
                            .child(button("Cancel", false, |s, _| s.dialog = None))
                            .child(button("OK", true, |s, _| cmd::apply_prefs(s))),
                    ),
            )
        }
        Dialog::AltText => card(
            "Alt text",
            440.0,
            col()
                .gap(12.0)
                .w_full()
                .child(text("Describe the image for people who use screen readers.").font(theme::UI_SMALL).color(theme::text_dim()).wrap())
                .child(field(&s.link_edit, "alt-text", "Description", |s| &mut s.link_edit).on_submit(|s: &mut App, tx: &mut Tx| apply_alt(s, tx)))
                .child(row().gap(8.0).child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button("OK", true, apply_alt))),
        ),
        Dialog::PageSetup => {
            let tab_btn = |pageless: bool, label: &'static str, active: bool| {
                row()
                    .h(30.0)
                    .px(16.0)
                    .center()
                    .radius(6.0)
                    .cursor(rune::Cursor::Pointer)
                    .fill(if active { theme::active() } else { Color::TRANSPARENT })
                    .hover(theme::hover())
                    .child(text(label).font(theme::UI_MEDIUM).color(if active { theme::accent() } else { theme::text() }))
                    .on_press(move |s: &mut App| s.setup_pageless = pageless)
            };
            let body = if s.setup_pageless {
                col()
                    .gap(12.0)
                    .w_full()
                    .child(text("Scroll continuously without page breaks. Wide tables and images expand to fit your window.").font(theme::UI_SMALL).color(theme::text_dim()).wrap())
                    .child(text("Background color").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(page_colors(s))
            } else {
                let labels = ["Top", "Bottom", "Left", "Right"];
                let keys = ["ps-top", "ps-bottom", "ps-left", "ps-right"];
                let lenses: [fn(&mut App) -> &mut TextEdit; 4] =
                    [|s| &mut s.setup_fields[0], |s| &mut s.setup_fields[1], |s| &mut s.setup_fields[2], |s| &mut s.setup_fields[3]];
                let mut margins = col().gap(8.0).w_full().child(text("Margins (inches)").font(theme::UI_MEDIUM).color(theme::text()));
                for i in 0..4 {
                    margins = margins.child(row().gap(12.0).center_y().child(text(labels[i]).font(theme::UI).color(theme::text()).w(60.0)).child(el().w(120.0).child(field(&s.setup_fields[i], keys[i], "1.0", lenses[i]))));
                }
                let choice = |label: &str, on: bool, f: fn(&mut App)| {
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(el().size(16.0, 16.0).radius(8.0).outline(1.5, 0.0, theme::icon()).fill(if on { theme::accent() } else { Color::TRANSPARENT }))
                        .child(text(label.to_owned()).font(theme::UI).color(theme::text()))
                        .on_press(move |s: &mut App| f(s))
                };
                col()
                    .gap(14.0)
                    .w_full()
                    .child(row().gap(16.0).child(choice("Portrait", !s.setup_landscape, |s| s.setup_landscape = false)).child(choice("Landscape", s.setup_landscape, |s| s.setup_landscape = true)))
                    .child(text("Paper size").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(paper_grid(s))
                    .child(text("Page color").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(page_colors(s))
                    .child(margins)
            };
            card(
                "Page setup",
                460.0,
                col()
                    .gap(14.0)
                    .w_full()
                    .child(row().gap(6.0).child(tab_btn(false, "Pages", !s.setup_pageless)).child(tab_btn(true, "Pageless", s.setup_pageless)))
                    .child(body)
                    .child(row().gap(8.0).child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button("OK", true, apply_page_setup))),
            )
        }
        Dialog::Unsaved(after) => {
            let after = *after;
            card(
                "Save changes?",
                440.0,
                col()
                    .gap(16.0)
                    .w_full()
                    .child(text(format!("“{}” has unsaved changes.", s.display_name())).font(theme::UI).color(theme::text()).wrap())
                    .child(
                        row()
                            .gap(8.0)
                            .child(button("Don't save", false, move |s, tx| {
                                s.dialog = None;
                                crate::history::clear_recovery(s.path.as_deref());
                                s.ed.mark_saved();
                                continue_after(s, after, tx);
                            }))
                            .child(spacer())
                            .child(button("Cancel", false, |s, _| s.dialog = None))
                            .child(button("Save", true, move |s, tx| {
                                s.dialog = None;
                                if after == AfterSave::Quit {
                                    s.quit_after_save = true;
                                }
                                cmd::save(s, tx);
                                if !s.ed.is_dirty() && after != AfterSave::Quit {
                                    continue_after(s, after, tx);
                                }
                            })),
                    ),
            )
        }
        Dialog::Recover => {
            let age = s
                .recovery_prompt
                .as_ref()
                .map(|r| crate::history::age(r.ms, crate::history::now_ms()))
                .unwrap_or_else(|| "recently".into());
            card(
                "Recover unsaved changes?",
                460.0,
                col()
                    .gap(16.0)
                    .w_full()
                    .child(
                        text(format!(
                            "An autosaved copy of “{}” was found ({age}). Would you like to restore those unsaved changes?",
                            s.display_name()
                        ))
                        .font(theme::UI)
                        .color(theme::text())
                        .wrap(),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .child(button("Discard", false, |s, _| {
                                if let Some(r) = s.recovery_prompt.take() {
                                    crate::history::discard_recovery(&r);
                                }
                                s.dialog = None;
                            }))
                            .child(spacer())
                            .child(button("Recover", true, |s, tx| {
                                s.dialog = None;
                                if let Some(r) = s.recovery_prompt.take() {
                                    let orig = r.original.clone().or_else(|| s.path.clone());
                                    match std::fs::read(&r.file)
                                        .map_err(|e| e.to_string())
                                        .and_then(|b| quire_formats::open(&b, "recovery.docx").map_err(|e| e.to_string()))
                                    {
                                        Ok(doc) => {
                                            s.load_doc(doc, orig);
                                            s.ed.version = s.ed.version.wrapping_add(1);
                                            s.autosave_version = s.ed.version;
                                            s.preload_images();
                                            tx.scroll_to_instant(crate::state::DOC_SCROLL, 0.0, 0.0);
                                            s.toast("Recovered unsaved changes — remember to save");
                                        }
                                        Err(e) => s.dialog = Some(Dialog::Error(format!("Couldn't recover document: {e}"))),
                                    }
                                }
                            })),
                    ),
            )
        }
        Dialog::Error(e) => card("Something went wrong", 440.0, col().gap(16.0).w_full().child(text(e.clone()).font(theme::UI).color(theme::text()).wrap()).child(row().w_full().child(spacer()).child(button("OK", true, |s, _| s.dialog = None)))),
        Dialog::Columns => {
            let d = &s.columns_dialog;
            let opt = |n: u16, label: &'static str, on: bool| {
                row()
                    .h(32.0)
                    .px(14.0)
                    .center()
                    .radius(6.0)
                    .cursor(rune::Cursor::Pointer)
                    .fill(if on { theme::active() } else { Color::TRANSPARENT })
                    .outline(1.0, 0.0, if on { theme::accent() } else { theme::border() })
                    .hover(theme::hover())
                    .child(text(label).font(theme::UI_MEDIUM).color(if on { theme::accent() } else { theme::text() }))
                    .on_press(move |s: &mut App| s.columns_dialog.count = n)
            };
            card(
                "Column options",
                360.0,
                col()
                    .gap(14.0)
                    .w_full()
                    .child(text("Number of columns").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(row().gap(8.0).child(opt(1, "1", d.count == 1)).child(opt(2, "2", d.count == 2)).child(opt(3, "3", d.count == 3)))
                    .child(text("Spacing (inches)").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(field(&d.spacing, "col-spacing", "0.50", |s| &mut s.columns_dialog.spacing).on_submit(|s: &mut App, _| cmd::apply_columns(s)))
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .cursor(rune::Cursor::Pointer)
                            .child(checkbox(d.sep))
                            .child(text("Line between columns").font(theme::UI).color(theme::text()))
                            .on_press(|s: &mut App| s.columns_dialog.sep = !s.columns_dialog.sep),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .child(spacer())
                            .child(button("Cancel", false, |s, _| s.dialog = None))
                            .child(button("Apply", true, |s, _| cmd::apply_columns(s))),
                    ),
            )
        }
        Dialog::Fonts => {
            let q = s.link_edit.text.trim().to_lowercase();
            let current = match s.ed.resolved_caret().fonts.ascii.as_ref() {
                Some(FontRef::Name(n)) => n.to_string(),
                Some(FontRef::Theme(t)) => s.ed.doc.theme.font(*t).to_owned(),
                None => "Arial".into(),
            };
            let mut list = col().w_full();
            let mut shown = 0;
            for f in s.fonts.iter().filter(|f| q.is_empty() || f.to_lowercase().contains(&q)).take(300) {
                shown += 1;
                let name = f.clone();
                let on = *f == current;
                list = list.child(
                    row()
                        .w_full()
                        .h(36.0)
                        .px(12.0)
                        .gap(10.0)
                        .center_y()
                        .radius(4.0)
                        .fill(if on { theme::active() } else { Color::TRANSPARENT })
                        .hover(theme::hover())
                        .cursor(rune::Cursor::Pointer)
                        .role("button")
                        .label(f.clone())
                        .child(font_preview(f, 16.0).truncate())
                        .on_press(move |s: &mut App, tx: &mut Tx| {
                            s.dialog = None;
                            tx.blur();
                            cmd::run(s, Cmd::Font(name.clone()), tx);
                        }),
                );
            }
            if shown == 0 {
                list = list.child(text("No fonts match.").font(theme::UI).color(theme::text_dim()).py(8.0));
            }
            card(
                "Fonts",
                440.0,
                col()
                    .gap(12.0)
                    .w_full()
                    .child(field(&s.link_edit, "font-search", "Search fonts", |s| &mut s.link_edit))
                    .child(col().w_full().h(360.0).scroll(rune::ScrollSpec::default()).child(list))
                    .child(row().w_full().child(spacer()).child(button("Close", true, |s, _| s.dialog = None))),
            )
        }
        Dialog::CustomColor(pick) => {
            let pick = *pick;
            let parsed = crate::agent_cmds::parse_color(&s.link_edit.text).ok();
            card(
                "Custom colour",
                340.0,
                col()
                    .gap(16.0)
                    .w_full()
                    .child(
                        row()
                            .gap(12.0)
                            .center_y()
                            .w_full()
                            .child(el().size(40.0, 40.0).radius(20.0).fill(parsed.map_or(Color::TRANSPARENT, |c| Color::srgb(c.0))).outline(1.0, 0.0, theme::border()))
                            .child(el().grow(1.0).child(field(&s.link_edit, "custom-hex", "#RRGGBB", |s| &mut s.link_edit).on_submit(move |s: &mut App, tx: &mut Tx| apply_custom_color(s, pick, tx)))),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .child(spacer())
                            .child(button("Cancel", false, |s, _| s.dialog = None))
                            .child(button("OK", true, move |s, tx| apply_custom_color(s, pick, tx))),
                    ),
            )
        }
        Dialog::PageNumbers => {
            let d = &s.page_num_dialog;
            card(
                "Page numbers",
                360.0,
                col()
                    .gap(14.0)
                    .w_full()
                    .child(check_row("Show on first page", d.first_page, |s| s.page_num_dialog.first_page = !s.page_num_dialog.first_page))
                    .child(text("Numbering").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(radio_row("Continue from previous section", !d.restart, |s| s.page_num_dialog.restart = false))
                    .child(
                        row()
                            .gap(10.0)
                            .center_y()
                            .child(radio_row("Start at", d.restart, |s| s.page_num_dialog.restart = true))
                            .child(el().w(72.0).child(field(&d.start, "pn-start", "1", |s| &mut s.page_num_dialog.start).on_submit(|s: &mut App, tx: &mut Tx| cmd::apply_page_numbers_dialog(s, tx)))),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .child(spacer())
                            .child(button("Cancel", false, |s, _| s.dialog = None))
                            .child(button("Apply", true, cmd::apply_page_numbers_dialog).key("pn-apply")),
                    ),
            )
        }
        Dialog::Spelling => {
            let word = s.spell_word.clone();
            let grammar = s.spell_issue.clone();
            let mut body = col().gap(12.0).w_full();
            match &word {
                None => body = body.child(text("No spelling or grammar issues found.").font(theme::UI).color(theme::text())),
                Some(w) => {
                    let (mark, sugg) = match &grammar {
                        Some(i) => (Color::srgb(0x1A73E8), i.fixes.clone()),
                        None => (Color::srgb(0xD93025), rune::spell::suggest(w)),
                    };
                    body = body.child(text(w.clone()).font(rune::tok::TextStyle::new(18.0, 500.0)).color(mark));
                    if let Some(i) = &grammar {
                        body = body.child(text(i.message.clone()).font(theme::UI).color(theme::text_dim()).wrap());
                    }
                    let mut list = col().gap(2.0).w_full();
                    if sugg.is_empty() {
                        list = list.child(text("No suggestions").font(theme::UI_SMALL).color(theme::text_dim()));
                    }
                    for sg in sugg.iter().take(5) {
                        let sg = sg.to_string();
                        let label = if sg.is_empty() { "Remove".to_owned() } else { sg.clone() };
                        list = list.child(
                            row()
                                .h(32.0)
                                .px(10.0)
                                .w_full()
                                .center_y()
                                .radius(6.0)
                                .hover(theme::hover())
                                .cursor(rune::Cursor::Pointer)
                                .role("button")
                                .label(format!("Change to {label}"))
                                .child(text(label).font(theme::UI).color(theme::text()))
                                .on_press(move |s: &mut App, tx: &mut Tx| {
                                    s.ed.now = s.now;
                                    if sg.is_empty() {
                                        s.ed.backspace(false);
                                    } else {
                                        s.ed.type_text(&sg);
                                    }
                                    s.ed.break_group();
                                    s.after_edit(tx);
                                    cmd::next_misspelling(s);
                                }),
                        );
                    }
                    body = body.child(list);
                }
            }
            let actions = row().w_full().gap(8.0);
            let actions = if word.is_some() {
                actions
                    .child(button("Ignore", false, |s, tx| {
                        if let Some(w) = s.spell_word.clone() {
                            match s.spell_issue.take() {
                                Some(i) => {
                                    s.grammar_ignored.insert((w, i.message));
                                }
                                None => {
                                    s.spell_ignored.insert(w);
                                }
                            }
                        }
                        cmd::next_misspelling(s);
                        s.after_move(tx);
                    }))
                    .children(grammar.is_none().then(|| {
                        button("Add to dictionary", false, |s, tx| {
                            if let Some(w) = s.spell_word.clone() {
                                crate::proof::learn(&w);
                            }
                            cmd::next_misspelling(s);
                            s.after_move(tx);
                        })
                    }))
                    .child(spacer())
                    .child(button("Close", true, |s, _| s.dialog = None))
            } else {
                actions.child(spacer()).child(button("Done", true, |s, _| s.dialog = None))
            };
            card("Spelling and grammar", 400.0, body.child(actions))
        }
        Dialog::About => card(
            "Quire",
            420.0,
            col()
                .gap(12.0)
                .w_full()
                .child(text("A fast, minimal word processor for DOCX and ODT documents. Built with Rust and Rune.").font(theme::UI).color(theme::text()).wrap())
                .child(text("Carlito and Caladea fonts: SIL Open Font License. Icons: Material Symbols, Apache License 2.0. Grammar checking: Harper, Apache License 2.0. US English dictionary: SCOWL, © Kevin Atkinson and others (BSD-style licence).").font(theme::UI_SMALL).color(theme::text_dim()).wrap())
                .child(row().w_full().child(spacer()).child(button("OK", true, |s, _| s.dialog = None))),
        ),
        Dialog::Print => {
            use crate::state::{PrintDuplex, PrintPages};
            let d = &s.print_dialog;
            let n_printers = d.printers.len();
            let total = s.layout.pages.len().max(1);
            let mut dests = col().gap(4.0).w_full();
            let dest_item = |idx: usize, label: String, on: bool| {
                row()
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .cursor(rune::Cursor::Pointer)
                    .fill(if on { theme::active() } else { Color::TRANSPARENT })
                    .hover(theme::hover())
                    .child(radio(on))
                    .child(text(label).font(theme::UI).color(theme::text()))
                    .on_press(move |s: &mut App| s.print_dialog.dest = idx)
            };
            for (i, p) in d.printers.iter().enumerate() {
                dests = dests.child(dest_item(i, p.clone(), d.dest == i));
            }
            dests = dests
                .child(dest_item(n_printers, "Save as PDF".into(), d.dest == n_printers))
                .child(dest_item(n_printers + 1, "Open in PDF viewer".into(), d.dest == n_printers + 1));
            let radio = |label: &str, on: bool, f: fn(&mut App)| {
                row()
                    .gap(6.0)
                    .center_y()
                    .cursor(rune::Cursor::Pointer)
                    .child(radio(on))
                    .child(text(label.to_owned()).font(theme::UI).color(theme::text()))
                    .on_press(move |s: &mut App| f(s))
            };
            let is_printer = d.dest < n_printers;
            let action_label = if d.dest == n_printers {
                "Save PDF"
            } else if d.dest > n_printers {
                "Open"
            } else {
                "Print"
            };
            let mut body = col()
                .gap(12.0)
                .w_full()
                .child(text("Destination").font(theme::UI_MEDIUM).color(theme::text()))
                .child(col().w_full().max_h(160.0).scroll(rune::ScrollSpec::default()).child(dests))
                .child(text(format!("Pages ({total} total)")).font(theme::UI_MEDIUM).color(theme::text()))
                .child(
                    row()
                        .gap(14.0)
                        .child(radio("All", d.pages == PrintPages::All, |s| s.print_dialog.pages = PrintPages::All))
                        .child(radio("Current", d.pages == PrintPages::Current, |s| s.print_dialog.pages = PrintPages::Current))
                        .child(radio("Custom", d.pages == PrintPages::Custom, |s| s.print_dialog.pages = PrintPages::Custom)),
                );
            if d.pages == PrintPages::Custom {
                body = body.child(field(&d.range, "print-range", "e.g. 1-3, 5", |s| &mut s.print_dialog.range).on_submit(|s: &mut App, tx: &mut Tx| cmd::execute_print(s, tx)));
            }
            if is_printer {
                const MEDIA_LABELS: &[&str] = &["Auto", "Letter", "Legal", "A4", "A5"];
                let mut media_row = row().gap(4.0).w_full();
                for (mi, &ml) in MEDIA_LABELS.iter().enumerate() {
                    let on = d.media == mi;
                    media_row = media_row.child(
                        row()
                            .h(26.0)
                            .px(8.0)
                            .center_y()
                            .radius(13.0)
                            .fill(if on { theme::active() } else { theme::toolbar() })
                            .hover(theme::hover())
                            .cursor(rune::Cursor::Pointer)
                            .child(text(ml).font(theme::UI_SMALL).color(if on { theme::accent() } else { theme::text() }))
                            .on_press(move |s: &mut App| s.print_dialog.media = mi),
                    );
                }
                body = body
                    .child(text("Paper size").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(media_row)
                    .child(
                        row()
                            .gap(12.0)
                            .center_y()
                            .child(text("Copies").font(theme::UI_MEDIUM).color(theme::text()).w(70.0))
                            .child(el().w(80.0).child(field(&d.copies, "print-copies", "1", |s| &mut s.print_dialog.copies))),
                    )
                    .child(text("Two-sided").font(theme::UI_MEDIUM).color(theme::text()))
                    .child(
                        row()
                            .gap(14.0)
                            .child(radio("Off", d.duplex == PrintDuplex::OneSided, |s| s.print_dialog.duplex = PrintDuplex::OneSided))
                            .child(radio("Long edge", d.duplex == PrintDuplex::LongEdge, |s| s.print_dialog.duplex = PrintDuplex::LongEdge))
                            .child(radio("Short edge", d.duplex == PrintDuplex::ShortEdge, |s| s.print_dialog.duplex = PrintDuplex::ShortEdge)),
                    );
            }
            // Live miniature page thumbnail preview from DocLayout.
            let pi = d.preview_page.min(total.saturating_sub(1));
            let preview_pane = {
                let mut sheet = el().size(164.0, 212.0).fill(Color::WHITE).outline(1.0, 0.0, theme::border()).shadow(2.0, 8.0, Color::srgba_u8(0, 0, 0, 35));
                if let Some(pg) = s.layout.pages.get(pi) {
                    let scale = (164.0 / pg.w.max(1.0)).min(212.0 / pg.h.max(1.0));
                    let (sw, sh) = (pg.w * scale, pg.h * scale);
                    let mut kids = Vec::new();
                    for it in pg.items.iter().chain(pg.hf_items.iter()).take(180) {
                        match it {
                            quire_layout::Item::Para(pp) => {
                                for li in pp.lines.start as usize..pp.lines.end as usize {
                                    let l = &pp.layout.lines[li];
                                    let lw = (l.right - l.left).max(0.0) * scale;
                                    if lw > 1.0 {
                                        let lx = (pp.x + l.left) * scale;
                                        let ly = (pp.oy + l.top + l.height * 0.35) * scale;
                                        let lh = (l.height * 0.35 * scale).clamp(1.0, 3.0);
                                        kids.push(el().absolute(lx, ly).size(lw, lh).fill(Color::srgb(0x5F6368)));
                                    }
                                }
                            }
                            quire_layout::Item::Rect { x, y, w, h, color, .. } => {
                                kids.push(el().absolute(x * scale, y * scale).size((w * scale).max(0.5), (h * scale).max(0.5)).fill(Color::srgb(color.0)));
                            }
                            quire_layout::Item::Pattern { x, y, w, h, pattern, .. } => {
                                kids.push(el().absolute(x * scale, y * scale).size((w * scale).max(0.5), (h * scale).max(0.5)).fill(Color::srgb(pattern.mean.0)));
                            }
                            quire_layout::Item::Image { x, y, w, h, .. } | quire_layout::Item::Shape { x, y, w, h, .. } => {
                                kids.push(el().absolute(x * scale, y * scale).size((w * scale).max(2.0), (h * scale).max(2.0)).fill(Color::srgb(0xD3E3FD)).outline(0.5, 0.0, Color::srgb(0x8AB4F8)));
                            }
                            _ => {}
                        }
                    }
                    sheet = el().size(sw, sh).fill(Color::WHITE).outline(1.0, 0.0, theme::border()).shadow(2.0, 8.0, Color::srgba_u8(0, 0, 0, 35)).children(kids);
                }
                let nav_btn = |lbl: &'static str, enabled: bool, delta: isize| {
                    let e = row()
                        .size(26.0, 26.0)
                        .center()
                        .radius(13.0)
                        .fill(theme::toolbar())
                        .child(text(lbl).font(theme::UI_SMALL).color(if enabled { theme::text() } else { theme::text_dim() }));
                    if enabled {
                        e.hover(theme::hover()).cursor(rune::Cursor::Pointer).on_press(move |s: &mut App| {
                            let max = s.layout.pages.len().saturating_sub(1) as isize;
                            s.print_dialog.preview_page = (s.print_dialog.preview_page as isize + delta).clamp(0, max) as usize;
                        })
                    } else {
                        e
                    }
                };
                col()
                    .w(184.0)
                    .gap(10.0)
                    .center()
                    .px(10.0)
                    .py(10.0)
                    .radius(8.0)
                    .fill(theme::bg())
                    .child(sheet)
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(nav_btn("‹", pi > 0, -1))
                            .child(text(format!("{} / {total}", pi + 1)).font(theme::UI_SMALL).color(theme::text_dim()))
                            .child(nav_btn("›", pi + 1 < total, 1)),
                    )
            };
            let content = col()
                .gap(14.0)
                .w_full()
                .child(row().gap(18.0).w_full().child(preview_pane).child(body.grow(1.0)))
                .child(row().gap(8.0).w_full().child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button(action_label, true, cmd::execute_print)));
            card("Print", 640.0, content)
        }
        Dialog::Shortcuts => {
            let rows = [
                ("Bold / Italic / Underline", "Ctrl+B / I / U"),
                ("Strikethrough", "Alt+Shift+5"),
                ("Superscript / Subscript", "Ctrl+. / Ctrl+,"),
                ("Bigger / smaller text", "Ctrl+Shift+. / ,"),
                ("Normal text / Heading 1–6", "Ctrl+Alt+0 … 6"),
                ("Numbered / bulleted / checklist", "Ctrl+Shift+7 / 8 / 9"),
                ("Align left / center / right / justify", "Ctrl+Shift+L / E / R / J"),
                ("Indent / outdent", "Ctrl+] / Ctrl+["),
                ("Clear formatting", "Ctrl+\\"),
                ("Link", "Ctrl+K"),
                ("Page break", "Ctrl+Enter"),
                ("Column break", "Ctrl+Shift+Enter"),
                ("Line break", "Shift+Enter"),
                ("Footnote", "Ctrl+Alt+F"),
                ("Endnote", "Ctrl+Alt+D"),
                ("Comment", "Ctrl+Alt+M"),
                ("Find / replace", "Ctrl+F / Ctrl+H"),
                ("Paste without formatting", "Ctrl+Shift+V"),
                ("Copy / paste formatting", "Ctrl+Alt+C / V"),
                ("Spelling and grammar check", "Ctrl+Alt+X"),
                ("Word count", "Ctrl+Shift+C"),
                ("Zoom in / out", "Ctrl+= / Ctrl+-"),
                ("Show outline", "Ctrl+Alt+A"),
                ("Non-printing characters", "Ctrl+Shift+P"),
                ("Compact mode (hide menus)", "Ctrl+Shift+F"),
                ("Full screen", "F11"),
                ("Suggesting / editing mode", "Ctrl+Alt+Shift+X / Z"),
                ("Version history", "Ctrl+Alt+Shift+H"),
                ("Crop the selected image", "Double-click it"),
                ("Lists and headings while typing", "* , 1. , [] , # then space"),
            ];
            let mut list = col().gap(6.0).w_full();
            for (a, b) in rows {
                list = list.child(row().w_full().child(text(a).font(theme::UI_SMALL).color(theme::text())).child(spacer()).child(text(b).font(theme::UI_SMALL).color(theme::text_dim())));
            }
            card("Keyboard shortcuts", 520.0, col().gap(14.0).w_full().child(list).child(row().w_full().child(spacer()).child(button("Close", true, |s, _| s.dialog = None))))
        }
    };
    // Image options sits at the side, the page undimmed, so its changes show as they're made.
    let side = matches!(s.dialog, Some(Dialog::ImageOptions));
    let body = if side { row().w_full().h_full().center_y().pr(24.0).child(spacer()).child(body) } else { body };
    Some(
        col()
            .key("dialog-scrim")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(if side { Color::TRANSPARENT } else { theme::scrim() })
            .child(body)
            .on_press(|s: &mut App| {
                if !matches!(s.dialog, Some(Dialog::Unsaved(_))) {
                    s.dialog = None;
                }
            }),
    )
}

const SPECIAL: &[(&str, &str)] = &[
    ("Symbols", "© ® ™ § ¶ † ‡ • · … ‰ ° ℃ ℉ № ℓ ※ ✓ ✗ ★ ☆ ♠ ♣ ♥ ♦ ☐ ☑ ☒ ✉ ☎ ⌘ ⌥ ⇧ ⏎"),
    ("Punctuation", "– — ‘ ’ “ ” ‚ „ ‹ › « » ¡ ¿ ‽ ⁂ ′ ″ ‴ ‐ ‑ ‒ ― ‖ ¦ ¨ ´ ¸ ˆ ˜ ¯ ˘ ˙ ˚"),
    ("Arrows", "← → ↑ ↓ ↔ ↕ ↖ ↗ ↘ ↙ ⇐ ⇒ ⇑ ⇓ ⇔ ⇕ ➔ ➜ ➝ ➞ ➢ ➤ ↩ ↪ ↺ ↻ ⟵ ⟶ ⟷ ⟸ ⟹ ⟺"),
    ("Math", "± × ÷ − ∓ ≈ ≠ ≡ ≤ ≥ ≪ ≫ ∞ ∝ √ ∛ ∑ ∏ ∫ ∮ ∂ ∇ ∆ ∈ ∉ ⊂ ⊃ ⊆ ⊇ ∪ ∩ ∧ ∨ ¬ ∀ ∃ ∅ ℕ ℤ ℚ ℝ ℂ ½ ⅓ ¼ ¾ ⅛ ² ³ ¹ ⁰ ⁿ"),
    ("Greek", "α β γ δ ε ζ η θ ι κ λ μ ν ξ ο π ρ σ τ υ φ χ ψ ω Α Β Γ Δ Ε Ζ Η Θ Ι Κ Λ Μ Ν Ξ Ο Π Ρ Σ Τ Υ Φ Χ Ψ Ω"),
    ("Currency", "$ ¢ £ ¤ ¥ € ₹ ₽ ₩ ₪ ₫ ₱ ₴ ₸ ₺ ₿ ƒ ฿"),
    ("Latin", "À Á Â Ã Ä Å Æ Ç È É Ê Ë Ì Í Î Ï Ñ Ò Ó Ô Õ Ö Ø Œ Ù Ú Û Ü Ý ß à á â ã ä å æ ç è é ê ë ì í î ï ñ ò ó ô õ ö ø œ ù ú û ü ý ÿ"),
    ("Emoji", "😀 😃 😄 😁 😆 😅 😂 🙂 🙃 😉 😊 😇 🥰 😍 🤩 😘 😋 😛 😜 🤪 🤔 🤨 😐 😑 😶 🙄 😏 😬 😌 😔 😴 😷 🤒 🤯 🥳 😎 🤓 😕 😟 😮 😲 😳 🥺 😢 😭 😱 😤 😡 👍 👎 👌 ✌️ 🤞 👏 🙌 🙏 💪 👋 👀 🧠 ❤️ 🧡 💛 💚 💙 💜 🖤 💔 💯 ✅ ❌ ⚠️ ❓ ❗ ⭐ 🌟 ✨ 🔥 💡 📌 📎 📝 📄 📅 📊 📈 📉 🔍 🔒 🔑 ⏰ ⌛ 🎉 🎁 🏆 🚀 ✈️ 🚗 🏠 🌍 ☀️ 🌧️ ⛄ 🌈 🌸 🌳 🍎 🍕 ☕ 🐶 🐱 🐻 🐼 🦊 🐸"),
];

/// The special characters dialog's emoji tab (Insert > Emoji).
pub const EMOJI_TAB: usize = SPECIAL.len() - 1;

fn human_size(b: u64) -> String {
    match b {
        0..1024 => format!("{b} bytes"),
        1024..1_048_576 => format!("{:.1} KB", b as f64 / 1024.0),
        _ => format!("{:.1} MB", b as f64 / 1_048_576.0),
    }
}

fn fmt_time(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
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
    format!("{y}-{m:02}-{d:02} {:02}:{:02} UTC", tod / 3600, tod / 60 % 60)
}

fn apply_spacing(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
    tx.blur();
    let line_t = s.spacing_fields[0].text.trim().to_owned();
    let pt = |t: &str| t.trim().trim_end_matches("pt").trim().parse::<f32>().ok().filter(|v| (0.0..=1584.0).contains(v));
    let line = if line_t.ends_with("pt") {
        pt(&line_t).map(|v| LineSpacing::AtLeast(units::pt_to_twips(v)))
    } else {
        line_t.parse::<f32>().ok().filter(|v| (0.06..=10.0).contains(v)).map(LineSpacing::Multiple)
    };
    let before = pt(&s.spacing_fields[1].text).map(units::pt_to_twips);
    let after = pt(&s.spacing_fields[2].text).map(units::pt_to_twips);
    s.ed.now = s.now;
    s.ed.format_para(move |p| {
        if let Some(l) = line {
            p.line = Some(l);
        }
        if let Some(b) = before {
            p.space_before = Some(b);
            p.before_auto = None;
        }
        if let Some(a) = after {
            p.space_after = Some(a);
            p.after_auto = None;
        }
    });
    s.after_edit(tx);
}

/// Format > Table > Table properties: dimensions, borders and alignment, as Google Docs lays
/// them out.
fn table_dialog(s: &App) -> El {
    let d = &s.table_dialog;
    let heading = |t: &str| text(t.to_owned()).font(theme::UI_MEDIUM).color(theme::text());
    let lenses: [fn(&mut App) -> &mut TextEdit; 4] = [|s| &mut s.table_dialog.fields[0], |s| &mut s.table_dialog.fields[1], |s| &mut s.table_dialog.fields[2], |s| &mut s.table_dialog.fields[3]];
    let keys = ["tp-col", "tp-row", "tp-pad", "tp-indent"];
    let input = |i: usize, label: &str, unit: &str| {
        row()
            .gap(10.0)
            .center_y()
            .child(text(label.to_owned()).font(theme::UI).color(theme::text()).w(150.0))
            .child(el().w(110.0).child(field(&d.fields[i], keys[i], "", lenses[i]).on_submit(|s: &mut App, tx: &mut Tx| cmd::apply_table_dialog(s, tx))))
            .child(text(unit.to_owned()).font(theme::UI_SMALL).color(theme::text_dim()))
    };
    let chip = |label: &str, on: bool, f: Box<dyn Fn(&mut App)>| {
        row()
            .h(28.0)
            .px(10.0)
            .center_y()
            .radius(14.0)
            .fill(if on { theme::active() } else { Color::TRANSPARENT })
            .outline(1.0, 0.0, if on { theme::accent() } else { theme::border() })
            .cursor(rune::Cursor::Pointer)
            .child(text(label.to_owned()).font(theme::UI_SMALL).color(if on { Color::srgb(0x0B57D0) } else { theme::text() }))
            .on_press(move |s: &mut App| f(s))
    };
    let mut widths = row().gap(6.0).center_y().child(text("Width".to_owned()).font(theme::UI).color(theme::text()).w(70.0));
    for (w, label) in [(0u16, "None"), (4, "½ pt"), (8, "1 pt"), (12, "1½ pt"), (16, "2 pt"), (24, "3 pt")] {
        let on = d.border.map(|b| b.0) == Some(w);
        widths = widths.child(chip(label, on, Box::new(move |s: &mut App| {
            let c = s.table_dialog.border.map_or(quire_model::Color::Rgb(Rgb(0)), |b| b.1);
            s.table_dialog.border = Some((w, c));
            s.table_dialog.border_set = true;
        })));
    }
    let mut colors = row().gap(6.0).center_y().child(text("Color".to_owned()).font(theme::UI).color(theme::text()).w(70.0));
    for c in [0x000000u32, 0x5F6368, 0x9AA0A6, 0xDADCE0, 0x1A73E8, 0x0B8043, 0xD93025, 0xF29900] {
        let on = d.border.is_some_and(|b| b.1.rgb().map_or(0, |x| x.0) == c && b.0 > 0);
        colors = colors.child(
            el().size(24.0, 24.0)
                .radius(12.0)
                .fill(Color::srgb(c))
                .outline(if on { 2.0 } else { 1.0 }, 0.0, if on { theme::accent() } else { theme::border() })
                .cursor(rune::Cursor::Pointer)
                .help(format!("#{c:06X}"))
                .on_press(move |s: &mut App| {
                    let w = s.table_dialog.border.map(|b| b.0).filter(|w| *w > 0).unwrap_or(4);
                    s.table_dialog.border = Some((w, quire_model::Color::Rgb(Rgb(c))));
                    s.table_dialog.border_set = true;
                }),
        );
    }
    let mut valign = row().gap(6.0).center_y().child(text("Cell vertical alignment".to_owned()).font(theme::UI).color(theme::text()).w(170.0));
    for (v, label) in [(VAlign::Top, "Top"), (VAlign::Center, "Middle"), (VAlign::Bottom, "Bottom")] {
        valign = valign.child(chip(label, d.v_align == Some(v), Box::new(move |s: &mut App| s.table_dialog.v_align = Some(v))));
    }
    let mut talign = row().gap(6.0).center_y().child(text("Table alignment".to_owned()).font(theme::UI).color(theme::text()).w(170.0));
    for (a, label) in [(Align::Left, "Left"), (Align::Center, "Center"), (Align::Right, "Right")] {
        talign = talign.child(chip(label, d.align == Some(a), Box::new(move |s: &mut App| s.table_dialog.align = Some(a))));
    }
    card(
        "Table properties",
        520.0,
        col()
            .gap(10.0)
            .w_full()
            .child(heading("Dimensions"))
            .child(input(0, "Column width", "in"))
            .child(input(1, "Minimum row height", "in"))
            .child(input(2, "Cell padding", "pt"))
            .child(el().h(4.0))
            .child(heading("Table border"))
            .child(widths)
            .child(colors)
            .child(el().h(4.0))
            .child(heading("Alignment"))
            .child(valign)
            .child(talign)
            .child(input(3, "Left indent", "in"))
            .child(row().gap(8.0).child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button("OK", true, cmd::apply_table_dialog))),
    )
}

/// The Link dialog's suggestions: headings and bookmarks matching what's typed (nothing for a
/// URL).
fn link_targets(s: &App) -> El {
    let q = s.link_edit.text.trim().to_lowercase();
    let mut list = col().gap(2.0).w_full();
    if q.contains("://") || q.contains('/') || q.starts_with("www.") || q.starts_with('#') || q.contains('@') {
        return list;
    }
    let entry = |icon: &'static rune::text::Icon, label: String, cmd: Cmd| {
        row()
            .w_full()
            .h(30.0)
            .px(8.0)
            .gap(10.0)
            .center_y()
            .radius(4.0)
            .hover(theme::hover())
            .cursor(rune::Cursor::Pointer)
            .child(rune::icon(icon, 16.0).color(theme::text_dim()))
            .child(text(label).font(theme::UI_SMALL).color(theme::text()).truncate())
            .on_press(move |s: &mut App, tx: &mut Tx| cmd::run(s, cmd.clone(), tx))
    };
    let mut headings = Vec::new();
    for (i, b) in s.ed.doc.body.iter().enumerate() {
        let Block::Para(p) = b else { continue };
        if s.ed.doc.styles.resolve_para(&p.props, &s.ed.doc.numbering).outline_level.is_none_or(|l| l >= 6) {
            continue;
        }
        let t = p.plain_text().trim().to_owned();
        if !t.is_empty() && (q.is_empty() || t.to_lowercase().contains(&q)) {
            headings.push(entry(&crate::icons::TITLE, t, Cmd::LinkHeading(i as u32)));
        }
    }
    let marks: Vec<El> = s.ed.bookmarks().into_iter().filter(|(n, _)| !n.starts_with('_') && (q.is_empty() || n.to_lowercase().contains(&q))).map(|(n, _)| entry(&crate::icons::BOOKMARK, n.to_string(), Cmd::LinkBookmark(n.to_string()))).collect();
    if !headings.is_empty() {
        list = list.child(text("Headings").font(theme::UI_SMALL).color(theme::text_dim()).mt(4.0)).children(headings.into_iter().take(6));
    }
    if !marks.is_empty() {
        list = list.child(text("Bookmarks").font(theme::UI_SMALL).color(theme::text_dim()).mt(4.0)).children(marks.into_iter().take(4));
    }
    list
}

/// "Pin header row" for the caret's row, or "Unpin" when it already repeats.
fn pin_label(s: &App) -> String {
    let pos = &s.ed.sel.focus;
    let Some((tpath, r, _)) = Document::enclosing_table(&pos.path) else { return "Pin header row".into() };
    let pinned = s.ed.doc.table(pos.story, &tpath).and_then(|t| t.rows.get(r)).is_some_and(|row| row.props.header);
    match (pinned, r) {
        (true, _) => "Unpin header rows".into(),
        (false, 0) => "Pin header row".into(),
        (false, r) => format!("Pin up to row {}", r + 1),
    }
}

/// A pill-shaped toggle used in the formatting dialogs.
/// A Material 3 checkbox: 18 pt, 2 pt edge, blue with a white tick when on.
fn checkbox(on: bool) -> El {
    el().size(18.0, 18.0)
        .radius(2.0)
        .outline(2.0, 0.0, if on { theme::accent() } else { theme::icon() })
        .fill(if on { theme::accent() } else { Color::TRANSPARENT })
        .center()
        .children(on.then(|| rune::icon(&ic::CHECK, 14.0).color(theme::on_accent())))
}

/// A Material 3 radio button: 20 pt ring, 10 pt dot when on.
fn radio(on: bool) -> El {
    el().size(20.0, 20.0)
        .radius(10.0)
        .outline(2.0, 0.0, if on { theme::accent() } else { theme::icon() })
        .center()
        .children(on.then(|| el().size(10.0, 10.0).radius(5.0).fill(theme::accent())))
}

fn apply_custom_color(s: &mut App, pick: Pick, tx: &mut Tx) {
    let Ok(c) = crate::agent_cmds::parse_color(&s.link_edit.text) else {
        s.toast("Type a colour as #RRGGBB");
        return;
    };
    s.dialog = None;
    s.prefs.custom_colors.retain(|&x| x != c.0);
    s.prefs.custom_colors.insert(0, c.0);
    s.prefs.custom_colors.truncate(9);
    s.prefs.save();
    tx.blur();
    cmd::run(s, pick_cmd(pick, Some(c)), tx);
}

/// A checkbox and its label.
fn check_row(label: &'static str, on: bool, f: fn(&mut App)) -> El {
    row()
        .gap(12.0)
        .center_y()
        .cursor(rune::Cursor::Pointer)
        .role("checkbox")
        .label(label)
        .child(checkbox(on))
        .child(text(label).font(theme::UI).color(theme::text()))
        .on_press(f)
}

/// A radio button and its label.
fn radio_row(label: &'static str, on: bool, f: fn(&mut App)) -> El {
    row()
        .gap(12.0)
        .center_y()
        .cursor(rune::Cursor::Pointer)
        .role("radio")
        .label(label)
        .child(radio(on))
        .child(text(label).font(theme::UI).color(theme::text()))
        .on_press(f)
}

fn chip(label: &str, on: bool, f: impl Fn(&mut App) + 'static) -> El {
    row()
        .h(28.0)
        .px(10.0)
        .center_y()
        .radius(14.0)
        .fill(if on { theme::active() } else { Color::TRANSPARENT })
        .outline(1.0, 0.0, if on { theme::accent() } else { theme::border() })
        .cursor(rune::Cursor::Pointer)
        .child(text(label.to_owned()).font(theme::UI_SMALL).color(if on { Color::srgb(0x0B57D0) } else { theme::text() }))
        .on_press(move |s: &mut App| f(s))
}

/// A row of colour swatches; `none` adds a "no colour" swatch first.
fn swatches(cur: Option<Rgb>, none: bool, f: fn(&mut App, Option<Rgb>)) -> El {
    let mut r = row().gap(6.0).center_y();
    let colors: Vec<Option<u32>> = none.then_some(None).into_iter().chain([0x000000u32, 0x5F6368, 0x9AA0A6, 0xC0C0C0, 0xDADCE0, 0x1A73E8, 0x0B8043, 0xD93025, 0xF29900, 0xE8F0FE, 0xFEF7E0].map(Some)).collect();
    for c in colors {
        let on = cur.map(|x| x.0) == c;
        r = r.child(
            row()
                .size(24.0, 24.0)
                .center()
                .radius(12.0)
                .fill(Color::srgb(c.unwrap_or(0xFFFFFF)))
                .outline(if on { 2.0 } else { 1.0 }, 0.0, if on { theme::accent() } else { theme::border() })
                .children(c.is_none().then(|| el().w(16.0).h(1.5).fill(Color::srgb(0xD93025))))
                .cursor(rune::Cursor::Pointer)
                .help(c.map_or_else(|| "None".to_owned(), |c| format!("#{c:06X}")))
                .on_press(move |s: &mut App| f(s, c.map(Rgb))),
        );
    }
    r
}

/// Format > Paragraph styles > Borders and shading, as Google Docs has it.
fn border_dialog(s: &App) -> El {
    let d = &s.border_dialog;
    let label = |t: &str| text(t.to_owned()).font(theme::UI).color(theme::text()).w(120.0);
    let mut sides = row().gap(6.0).center_y().child(label("Position"));
    for (i, name) in ["Top", "Bottom", "Left", "Right", "Between"].into_iter().enumerate() {
        sides = sides.child(chip(name, d.sides[i], move |s| s.border_dialog.sides[i] = !s.border_dialog.sides[i]));
    }
    let all = d.sides.iter().all(|x| *x);
    sides = sides.child(chip(if all { "None" } else { "All" }, false, move |s| s.border_dialog.sides = [!all; 5]));
    let mut widths = row().gap(6.0).center_y().child(label("Border width"));
    for (w, name) in [(4u16, "½"), (8, "1"), (12, "1½"), (18, "2¼"), (24, "3"), (36, "4½"), (48, "6")] {
        widths = widths.child(chip(&format!("{name} pt"), d.width == w, move |s| s.border_dialog.width = w));
    }
    let mut dash = row().gap(6.0).center_y().child(label("Border dash"));
    for (st, name) in [(BorderStyle::Single, "Solid"), (BorderStyle::Dotted, "Dotted"), (BorderStyle::Dashed, "Dashed")] {
        dash = dash.child(chip(name, d.style == st, move |s| s.border_dialog.style = st));
    }
    card(
        "Borders and shading",
        620.0,
        col()
            .gap(12.0)
            .w_full()
            .child(sides)
            .child(widths)
            .child(dash)
            .child(row().gap(6.0).center_y().child(label("Border color")).child(swatches(Some(d.color.and_then(quire_model::Color::rgb).unwrap_or(Rgb(0))), false, |s, c| s.border_dialog.color = c.map(quire_model::Color::Rgb))))
            .child(row().gap(6.0).center_y().child(label("Background")).child(swatches(d.shading, true, |s, c| s.border_dialog.set_shading(c))))
            .child(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(label("Padding"))
                    .child(el().w(90.0).child(field(&d.padding, "bd-pad", "1", |s| &mut s.border_dialog.padding).on_submit(|s: &mut App, tx: &mut Tx| apply_borders(s, tx))))
                    .child(text("pt").font(theme::UI_SMALL).color(theme::text_dim())),
            )
            .child(
                row()
                    .gap(8.0)
                    .child(button("Reset", false, |s, _| {
                        s.border_dialog.sides = [false; 5];
                        s.border_dialog.set_shading(None);
                    }))
                    .child(spacer())
                    .child(button("Cancel", false, |s, _| s.dialog = None))
                    .child(button("Apply", true, apply_borders)),
            ),
    )
}

/// Changes the selected picture's adjustments and lays the page out again.
fn adjust_image(s: &mut App, tx: &mut Tx, f: impl Fn(&mut ImageAdjust)) {
    let Some(pos) = s.ed.selected_image().map(|(p, _)| p) else { return };
    s.ed.now = s.now;
    s.ed.update_image(&pos, |im| f(&mut im.adjust));
    s.ed.select_object(&pos);
    s.after_edit(tx);
}

pub(crate) fn can_rotate(im: &Image) -> bool {
    !im.media.is_empty() && im.source_xml.as_deref().is_none_or(|x| x.contains("<pic:spPr"))
}

fn rotate_image(s: &mut App, tx: &mut Tx, turn: f32) -> bool {
    let Some(angle) = s.image_angle.text.trim().trim_end_matches('°').trim().parse::<f32>().ok().filter(|a| a.is_finite()) else {
        s.toast("Enter an angle in degrees.");
        return false;
    };
    let angle = (angle.rem_euclid(360.0) + turn).rem_euclid(360.0);
    s.image_angle = TextEdit::new(angle.to_string());
    set_image_angle(s, tx, angle);
    true
}

pub(crate) fn set_image_angle(s: &mut App, tx: &mut Tx, angle: f32) {
    if s.ed.selected_image().is_some_and(|(_, im)| can_rotate(im) && im.adjust.rot.rem_euclid(360.0) != angle) {
        adjust_image(s, tx, |a| a.rot = angle);
    }
}

/// Format > Image > Image options.
fn image_options(s: &App) -> El {
    let a = s.ed.selected_image().map(|(_, im)| im.adjust).unwrap_or_default();
    let label = |t: &str| text(t.to_owned()).font(theme::UI).color(theme::text()).w(110.0);
    let pick = |name: &str, on: bool, f: Box<dyn Fn(&mut ImageAdjust)>| {
        row()
            .h(28.0)
            .px(10.0)
            .center_y()
            .radius(14.0)
            .fill(if on { theme::active() } else { Color::TRANSPARENT })
            .outline(1.0, 0.0, if on { theme::accent() } else { theme::border() })
            .cursor(rune::Cursor::Pointer)
            .child(text(name.to_owned()).font(theme::UI_SMALL).color(if on { Color::srgb(0x0B57D0) } else { theme::text() }))
            .on_press(move |s: &mut App, tx: &mut Tx| adjust_image(s, tx, &f))
    };
    const WASH: (f32, f32) = (0.7, -0.7);
    let presets: [(&str, Option<[u32; 2]>, bool, bool); 5] = [("None", None, false, false), ("Greyscale", None, true, false), ("Washout", None, false, true), ("Sepia", Some([0x4E3B22, 0xF4E7D3]), false, false), ("Blue", Some([0x1F3864, 0xDEEAF6]), false, false)];
    let mut recolor = row().gap(6.0).center_y().child(label("Recolor"));
    for (name, duo, gray, wash) in presets {
        let on = a.duotone.map(|d| [d[0].0, d[1].0]) == duo && a.gray == gray && (!wash || (a.bright, a.contrast) == WASH) && !(name == "None" && (a.bright, a.contrast) == WASH);
        recolor = recolor.child(pick(name, on, Box::new(move |x: &mut ImageAdjust| {
            x.duotone = duo.map(|d| d.map(Rgb));
            x.gray = gray;
            if wash {
                (x.bright, x.contrast) = WASH;
            } else if (x.bright, x.contrast) == WASH {
                (x.bright, x.contrast) = (0.0, 0.0);
            }
        })));
    }
    let steps = |title: &str, cur: f32, vals: &[(f32, &'static str)], set: fn(&mut ImageAdjust, f32)| {
        let mut r = row().gap(6.0).center_y().child(label(title));
        for &(v, name) in vals {
            r = r.child(pick(name, (cur - v).abs() < 0.01, Box::new(move |x: &mut ImageAdjust| set(x, v))));
        }
        r
    };
    let levels = [(-0.4, "−40"), (-0.2, "−20"), (0.0, "0"), (0.2, "+20"), (0.4, "+40")];
    // Legacy VML and missing media retain their original drawing on save.
    let can_rotate = s.ed.selected_image().is_some_and(|(_, im)| can_rotate(im));
    let mut options = col().gap(12.0).w_full();
    if can_rotate {
        options = options.child(row().gap(6.0).center_y()
            .child(label("Angle"))
            .child(el().w(96.0).child(field(&s.image_angle, "image-angle", "0", |s| &mut s.image_angle)
                .on_submit(|s: &mut App, tx: &mut Tx| { rotate_image(s, tx, 0.0); })))
            .child(text("°").font(theme::UI).color(theme::text()))
            .child(button("Rotate 90°", false, |s, tx| { rotate_image(s, tx, 90.0); })));
        options = options.child(row().gap(6.0).center_y()
            .child(label("Flip"))
            .child(pick("Horizontal", a.flip_h, Box::new(|x| x.flip_h = !x.flip_h)))
            .child(pick("Vertical", a.flip_v, Box::new(|x| x.flip_v = !x.flip_v))));
    }
    card(
        "Image options",
        560.0,
        options
            .child(recolor)
            .child(steps("Transparency", a.transparency, &[(0.0, "0%"), (0.25, "25%"), (0.5, "50%"), (0.75, "75%")], |x, v| x.transparency = v))
            .child(steps("Brightness", a.bright, &levels, |x, v| x.bright = v))
            .child(steps("Contrast", a.contrast, &levels, |x, v| x.contrast = v))
            .child(
                row()
                    .gap(8.0)
                    .child(button("Reset", false, move |s, tx| {
                        if can_rotate { s.image_angle = TextEdit::new("0"); }
                        adjust_image(s, tx, |x| {
                            x.bright = 0.0;
                            x.contrast = 0.0;
                            x.transparency = 0.0;
                            x.gray = false;
                            x.duotone = None;
                            if can_rotate {
                                x.rot = 0.0;
                                x.flip_h = false;
                                x.flip_v = false;
                            }
                        });
                    }))
                    .child(spacer())
                    .child(button("Done", true, move |s, tx| {
                        if !can_rotate || rotate_image(s, tx, 0.0) { s.dialog = None; }
                    })),
            ),
    )
}

/// Insert > Watermark: text, layout, colour and transparency.
fn watermark_dialog(s: &App) -> El {
    let d = &s.watermark_dialog;
    let label = |t: &str| text(t.to_owned()).font(theme::UI).color(theme::text()).w(110.0);
    let mut layout = row().gap(6.0).center_y().child(label("Layout"));
    for (diag, name) in [(true, "Diagonal"), (false, "Horizontal")] {
        layout = layout.child(chip(name, d.diagonal == diag, move |s| s.watermark_dialog.diagonal = diag));
    }
    let mut see = row().gap(6.0).center_y().child(label("Transparency"));
    for (o, name) in [(1.0f32, "0%"), (0.75, "25%"), (0.5, "50%"), (0.25, "75%")] {
        see = see.child(chip(name, (d.opacity - o).abs() < 0.01, move |s| s.watermark_dialog.opacity = o));
    }
    let mut buttons = row().gap(8.0);
    if d.existing {
        buttons = buttons.child(button("Remove watermark", false, |s, tx| {
            s.watermark_dialog.text = TextEdit::new("");
            cmd::apply_watermark(s, tx);
        }));
    }
    card(
        "Watermark",
        520.0,
        col()
            .gap(12.0)
            .w_full()
            .child(text("Shown behind the text of every page, in the header.").font(theme::UI_SMALL).color(theme::text_dim()).wrap())
            .child(row().gap(6.0).center_y().child(label("Text")).child(el().w(300.0).child(field(&d.text, "wm-text", "CONFIDENTIAL", |s| &mut s.watermark_dialog.text).on_submit(|s: &mut App, tx: &mut Tx| cmd::apply_watermark(s, tx)))))
            .child(layout)
            .child(row().gap(6.0).center_y().child(label("Color")).child(swatches(d.color, false, |s, c| s.watermark_dialog.color = c)))
            .child(see)
            .child(buttons.child(spacer()).child(button("Cancel", false, |s, _| s.dialog = None)).child(button("Apply", true, cmd::apply_watermark))),
    )
}

fn apply_borders(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
    tx.blur();
    let d = s.border_dialog.clone();
    let borders = d.borders();
    if borders.is_none() && !d.shading_changed {
        return;
    }
    s.ed.now = s.now;
    s.ed.format_para(move |p| {
        if let Some(b) = borders {
            p.borders = b;
        }
        d.apply_shading(p);
    });
    s.after_edit(tx);
}

fn apply_alt(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
    tx.blur();
    let alt = s.link_edit.text.trim().to_owned();
    if let Some((pos, _)) = s.ed.selected_image().map(|(p, i)| (p, i.clone())) {
        s.ed.update_image(&pos, |im| im.alt = (!alt.is_empty()).then(|| alt.as_str().into()));
        s.ed.select_object(&pos);
        s.after_edit(tx);
    }
}

fn continue_after(s: &mut App, after: AfterSave, tx: &mut Tx) {
    match after {
        AfterSave::New => cmd::new_document(s, tx),
        AfterSave::Open => cmd::open_dialog(tx),
        AfterSave::OpenPath => {
            if let Some(p) = s.pending_open.take() {
                cmd::open_file(s, &p, tx);
            }
        }
        AfterSave::Quit => tx.quit(),
    }
}

/// Paper sizes: name, short and long side in twips.
pub const PAPERS: &[(&str, i32, i32)] = &[
    ("Letter (8.5\" × 11\")", 12240, 15840),
    ("Legal (8.5\" × 14\")", 12240, 20160),
    ("Tabloid (11\" × 17\")", 15840, 24480),
    ("Statement (5.5\" × 8.5\")", 7920, 12240),
    ("Executive (7.25\" × 10.5\")", 10440, 15120),
    ("A3 (297 × 420 mm)", 16838, 23811),
    ("A4 (210 × 297 mm)", 11906, 16838),
    ("A5 (148 × 210 mm)", 8391, 11906),
    ("B5 (176 × 250 mm)", 9979, 14175),
];

/// The place of a section's paper in [`PAPERS`].
pub fn paper_of(sect: &Section) -> usize {
    let (short, long) = (sect.page_w.min(sect.page_h), sect.page_w.max(sect.page_h));
    PAPERS.iter().position(|(_, w, h)| (w - short).abs() < 60 && (h - long).abs() < 60).unwrap_or(usize::MAX)
}

/// A section's top, bottom, left and right margins as the dialog shows them, in inches.
pub fn margin_texts(sect: &Section) -> [String; 4] {
    [sect.margin_top, sect.margin_bottom, sect.margin_left, sect.margin_right].map(|t| format!("{:.2}", t as f32 / 1440.0))
}

fn paper_grid(s: &App) -> El {
    let mut g = col().gap(4.0).w_full();
    for chunk in PAPERS.chunks(3).enumerate() {
        let (ci, ch) = chunk;
        let mut r = row().gap(4.0).w_full();
        for (j, (name, _, _)) in ch.iter().enumerate() {
            let i = ci * 3 + j;
            let on = s.setup_paper == i;
            r = r.child(
                col()
                    .grow(1.0)
                    .flex_basis(0.0)
                    .h(40.0)
                    .center()
                    .radius(6.0)
                    .fill(if on { theme::active() } else { Color::TRANSPARENT })
                    .outline(1.0, 0.0, if on { theme::accent() } else { theme::border() })
                    .hover(theme::hover())
                    .child(text(name.split(" (").next().unwrap_or(name).to_owned()).font(theme::UI_MEDIUM).color(theme::text()))
                    .child(text(name.split(" (").nth(1).map(|v| v.trim_end_matches(')').to_owned()).unwrap_or_default()).font(rune::tok::TextStyle::new(11.0, 400.0)).color(theme::text_dim()))
                    .on_press(move |s: &mut App| s.setup_paper = i),
            );
        }
        g = g.child(r);
    }
    g
}

fn page_colors(s: &App) -> El {
    let mut r = row().gap(6.0).center_y();
    for c in [None, Some(0xFFF8E1u32), Some(0xFCE8E6), Some(0xE6F4EA), Some(0xE8F0FE), Some(0xF3E8FD), Some(0xF1F3F4), Some(0x202124)] {
        let on = s.setup_color.map(|x| x.0) == c;
        r = r.child(
            row()
                .size(26.0, 26.0)
                .center()
                .radius(13.0)
                .fill(Color::srgb(c.unwrap_or(0xFFFFFF)))
                .outline(if on { 2.0 } else { 1.0 }, 0.0, if on { theme::accent() } else { theme::border() })
                .children((c.is_none()).then(|| el().w(18.0).h(1.5).fill(Color::srgb(0xD93025))))
                .help(if c.is_none() { "White (no color)".to_owned() } else { format!("#{:06X}", c.unwrap_or(0)) })
                .on_press(move |s: &mut App| s.setup_color = c.map(Rgb)),
        );
    }
    r
}

pub fn apply_page_setup(s: &mut App, tx: &mut Tx) {
    let parse = |t: &TextEdit| t.text.trim().trim_end_matches(['"', 'i', 'n']).trim().parse::<f32>().ok().filter(|v| (0.0..=5.0).contains(v)).map(|v| (v * 1440.0).round() as i32);
    // Only what was changed, for sections keep their own of the rest.
    let last = s.ed.doc.final_section.clone();
    let shown = margin_texts(&last);
    let m: [Option<i32>; 4] = std::array::from_fn(|i| Some(&s.setup_fields[i]).filter(|f| f.text.trim() != shown[i]).and_then(parse));
    let paper = PAPERS.get(s.setup_paper).filter(|_| s.setup_paper != paper_of(&last)).map(|p| (p.1, p.2));
    let is_landscape = |sect: &Section| sect.landscape || sect.page_w > sect.page_h;
    let landscape = Some(s.setup_landscape).filter(|l| *l != is_landscape(&last));
    let color = s.setup_color;
    s.pageless = s.setup_pageless;
    s.dialog = None;
    s.ed.checkpoint(EditKind::Other);
    if s.ed.doc.settings.page_color() != color {
        let st = std::sync::Arc::make_mut(&mut s.ed.doc.settings);
        (st.background, st.background_theme) = (color, None);
        st.background_vml = None;
        st.background_tile = None;
        st.hide_background = false;
        s.ed.doc.styles_changed();
    }
    let apply = |sect: &mut Section| {
        if paper.is_some() || landscape.is_some() {
            let (w, h) = paper.unwrap_or((sect.page_w.min(sect.page_h), sect.page_w.max(sect.page_h)));
            sect.landscape = landscape.unwrap_or(is_landscape(sect));
            (sect.page_w, sect.page_h) = if sect.landscape { (h, w) } else { (w, h) };
        }
        if let Some(v) = m[0] {
            sect.margin_top = v;
        }
        if let Some(v) = m[1] {
            sect.margin_bottom = v;
        }
        if let Some(v) = m[2] {
            sect.margin_left = v;
        }
        if let Some(v) = m[3] {
            sect.margin_right = v;
        }
    };
    apply(std::sync::Arc::make_mut(&mut s.ed.doc.final_section));
    for b in &mut s.ed.doc.body {
        if let Block::Para(p) = b
            && p.section.is_some()
        {
            let p = std::sync::Arc::make_mut(p);
            if let Some(sect) = p.section.as_mut() {
                apply(std::sync::Arc::make_mut(sect));
            }
            p.touch();
        }
    }
    s.after_edit(tx);
}

/// A transient message at the bottom of the window.
pub fn toast(s: &App) -> Option<El> {
    let (msg, until) = s.toast.as_ref()?;
    if s.now > *until {
        return None;
    }
    Some(
        row()
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .justify_center()
            .items_end()
            .pb(24.0)
            .child(row().px(16.0).h(44.0).center_y().radius(4.0).fill(Color::srgb(0x323232)).child(text(msg.clone()).font(theme::UI).color(Color::WHITE)))
            .inert(),
    )
}

/// The right-click menu over the document.
pub fn context_menu(s: &App, k: &Kit, layer: &mut Vec<El>, trigger: El) -> El {
    let in_table = Document::enclosing_table(&s.ed.sel.focus.path).is_some();
    let mut m = rune_kit::context_menu("ctx", trigger, s.ctx_menu).custom(menu_pad());
    // Spelling suggestions for the word under the caret come first, as in Google Docs.
    if s.prefs.spellcheck
        && s.ctx_menu.is_some()
        && let Some((a, b)) = cmd::misspelled_at_caret(s)
        && let Some(p) = s.ed.doc.para_at(&s.ed.sel.focus)
    {
        let word = &p.text[a..b];
        let suggestions = rune::spell::suggest(word);
        for w in suggestions.into_iter().take(5) {
            m = m.item(item(&w, Cmd::Correct(w.clone())));
        }
        let learn = word.to_owned();
        m = m
            .item(mi("Add to dictionary").on_select(move |_: &mut App| crate::proof::learn(&learn)))
            .separator();
    } else if s.prefs.spellcheck
        && s.ctx_menu.is_some()
        && let Some((_, issue)) = cmd::grammar_at_caret(s)
    {
        // A grammar suggestion: what's wrong, then the fixes, as Docs shows them.
        m = m.item(mi(&issue.message).wrap(true).disabled(true));
        for (i, fix) in issue.fixes.iter().enumerate().take(5) {
            let label = if fix.is_empty() { "Remove".to_owned() } else { fix.clone() };
            m = m.item(item(&label, Cmd::GrammarFix(i)));
        }
        m = m.item(item("Ignore", Cmd::IgnoreGrammar)).separator();
    }
    if s.ctx_menu.is_some()
        && let Some((_, img)) = s.ed.selected_image()
    {
        let mode = image_mode(img);
        for (k, label) in IMAGE_MODES.iter().enumerate() {
            m = m.item(item(label, Cmd::ImageWrap(k as u8)).check(mode == k as u8));
        }
        m = m.separator().item(item("Image options…", Cmd::ImageOptions).ico(&crate::icons::TUNE)).item(item("Replace image…", Cmd::ReplaceImage)).item(item("Crop image", Cmd::ImageCrop).ico(&crate::icons::CROP));
        if img.cropped() {
            m = m.item(item("Reset crop", Cmd::ImageResetCrop));
        }
        m = m.item(item("Alt text…", Cmd::AltText)).item(item("Reset size", Cmd::ImageResetSize)).separator();
    }
    let mut m = m
        .item(icon_item("Cut", &ic::CONTENT_CUT, Cmd::Cut).shortcut("Ctrl+X"))
        .item(icon_item("Copy", &ic::CONTENT_COPY, Cmd::Copy).shortcut("Ctrl+C"))
        .item(icon_item("Paste", &ic::CONTENT_PASTE, Cmd::Paste).shortcut("Ctrl+V"))
        .item(item("Paste without formatting", Cmd::PastePlain).shortcut("Ctrl+Shift+V"))
        .separator()
        .item(icon_item("Insert link", &ic::LINK, Cmd::Link).shortcut("Ctrl+K"))
        .item(icon_item("Comment", &ic::ADD_COMMENT, Cmd::AddComment).shortcut("Ctrl+Alt+M"));
    if cmd::equation_at(s).is_some() {
        m = m.separator().item(icon_item("Edit equation", &ic::FUNCTIONS, Cmd::Equation));
    }
    // A numbered list item can restart or continue its numbering.
    let numbered = s.ed.doc.para_at(&s.ed.sel.focus).and_then(|p| s.ed.doc.styles.resolve_para(&p.props, &s.ed.doc.numbering).numbering.flatten()).is_some_and(|nr| s.ed.doc.numbering.kind_of(nr.num_id) == Some(ListKind::Numbered));
    if numbered {
        m = m.separator().item(item("Restart numbering", Cmd::RestartNumbering)).item(item("Continue previous numbering", Cmd::ContinueNumbering));
    }
    // A bookmark in the caret's paragraph can be removed from here.
    let here = s.ed.sel.focus.clone();
    if let Some((name, _)) = s.ed.bookmarks().into_iter().find(|(n, p)| p.path == here.path && !n.starts_with('_')) {
        m = m.item(icon_item("Remove bookmark", &ic::BOOKMARK, Cmd::RemoveBookmark(name.to_string())));
    }
    if in_table {
        m = m
            .separator()
            .item(item("Insert row above", Cmd::RowAbove))
            .item(item("Insert row below", Cmd::RowBelow))
            .item(item("Insert column left", Cmd::ColLeft))
            .item(item("Insert column right", Cmd::ColRight))
            .item(item("Move row up", Cmd::MoveRowUp))
            .item(item("Move row down", Cmd::MoveRowDown))
            .item(item("Delete row", Cmd::DeleteRow))
            .item(item("Delete column", Cmd::DeleteCol))
            .item(item("Delete table", Cmd::DeleteTable))
            .separator()
            .item(item("Merge cells", Cmd::MergeCells))
            .item(item("Unmerge cells", Cmd::UnmergeCells))
            .item(item("Split cell", Cmd::SplitCell))
            .separator()
            .item(item("Distribute columns", Cmd::DistributeColumns))
            .item(item("Distribute rows", Cmd::DistributeRows))
            .item(item(&pin_label(s), Cmd::PinHeaderRows))
            .item(item("Sort table A → Z", Cmd::SortTable(true)))
            .item(item("Sort table Z → A", Cmd::SortTable(false)))
            .separator()
            .item(item("Table properties", Cmd::TableProperties));
    }
    m.separator()
        .item(item("Select all matching text", Cmd::SelectMatching))
        .item(icon_item("Clear formatting", &ic::FORMAT_CLEAR, Cmd::ClearFormatting).shortcut("Ctrl+\\"))
        .custom(menu_pad())
        .on_close(|s: &mut App| s.ctx_menu = None)
        .build(k, layer)
}
