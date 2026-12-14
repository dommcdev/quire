//! The window chrome: title and menu bar, toolbar, outline, ruler, dialogs and toasts.

use quire_model::numbering::ListKind;
use quire_model::*;
use rune::text::Icon;
use rune::{Color, El, TextEdit, Tx, col, el, icon, row, spacer, text, text_input};
use rune_kit::{Kit, Menu, MenuEntry, MenuItem, Menubar, MenubarMenu};

use crate::cmd::{self, Cmd};
use crate::icons as ic;
use crate::state::{AfterSave, App, Dialog};
use crate::theme;

fn item(label: &str, cmd: Cmd) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut App, tx: &mut Tx| cmd::run(s, cmd.clone(), tx))
}

fn entry(label: &str, cmd: Cmd) -> MenuEntry {
    MenuEntry::item(item(label, cmd))
}

fn sub(label: &str, entries: Vec<MenuEntry>) -> MenuItem {
    MenuItem::new(label).submenu(entries, false)
}

/// The menu bar under the title, Google Docs' File / Edit / View / Insert / Format / Tools / Help.
fn menubar(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let file = Menu::new("m-file")
        .item(item("New", Cmd::New).shortcut("Ctrl+N"))
        .item(item("Open…", Cmd::Open).shortcut("Ctrl+O"))
        .separator()
        .item(item("Save", Cmd::Save).shortcut("Ctrl+S"))
        .item(item("Save as…", Cmd::SaveAs).shortcut("Ctrl+Shift+S"))
        .item(sub(
            "Download",
            vec![
                entry("Microsoft Word (.docx)", Cmd::Download("docx")),
                entry("OpenDocument Format (.odt)", Cmd::Download("odt")),
                entry("Plain text (.txt)", Cmd::Download("txt")),
                entry("Markdown (.md)", Cmd::Download("md")),
                entry("Web page (.html)", Cmd::Download("html")),
                entry("PDF document (.pdf)", Cmd::Download("pdf")),
            ],
        ))
        .separator()
        .item(item("Page setup…", Cmd::PageSetup))
        .item(item("Print", Cmd::Print).shortcut("Ctrl+P"))
        .separator()
        .item(item("Quit", Cmd::Quit).shortcut("Ctrl+Q"));
    let edit = Menu::new("m-edit")
        .item(item("Undo", Cmd::Undo).shortcut("Ctrl+Z"))
        .item(item("Redo", Cmd::Redo).shortcut("Ctrl+Y"))
        .separator()
        .item(item("Cut", Cmd::Cut).shortcut("Ctrl+X"))
        .item(item("Copy", Cmd::Copy).shortcut("Ctrl+C"))
        .item(item("Paste", Cmd::Paste).shortcut("Ctrl+V"))
        .item(item("Paste without formatting", Cmd::PastePlain).shortcut("Ctrl+Shift+V"))
        .separator()
        .item(item("Select all", Cmd::SelectAll).shortcut("Ctrl+A"))
        .item(item("Delete", Cmd::Delete))
        .separator()
        .item(item("Find and replace", Cmd::FindReplace).shortcut("Ctrl+H"));
    let zooms: Vec<MenuEntry> = [50, 75, 90, 100, 125, 150, 200]
        .iter()
        .map(|&z| MenuEntry::item(item(&format!("{z}%"), Cmd::Zoom(z as f32 / 100.0)).checked((s.zoom * 100.0).round() as i32 == z)))
        .chain([MenuEntry::item(item("Fit", Cmd::ZoomFit))])
        .collect();
    let view = Menu::new("m-view")
        .item(item("Show ruler", Cmd::ToggleRuler).checked(s.show_ruler))
        .item(item("Show outline", Cmd::ToggleOutline).checked(s.show_outline))
        .separator()
        .item(sub("Zoom", zooms));
    let tables: Vec<MenuEntry> = [(1, 2), (2, 2), (3, 3), (4, 4), (5, 3), (5, 5), (8, 4), (10, 6)]
        .iter()
        .map(|&(r, c)| entry(&format!("{c} × {r}"), Cmd::InsertTable(r, c)))
        .collect();
    let insert = Menu::new("m-insert")
        .item(item("Image…", Cmd::InsertImage))
        .item(sub("Table", tables))
        .separator()
        .item(item("Horizontal line", Cmd::InsertHr))
        .item(item("Date", Cmd::InsertDate))
        .item(item("Footnote", Cmd::Footnote).shortcut("Ctrl+Alt+F"))
        .separator()
        .item(item("Link", Cmd::Link).shortcut("Ctrl+K"))
        .item(item("Table of contents", Cmd::InsertToc))
        .separator()
        .item(sub(
            "Break",
            vec![
                entry("Page break", Cmd::PageBreak),
                entry("Section break (next page)", Cmd::SectionBreak(true)),
                entry("Section break (continuous)", Cmd::SectionBreak(false)),
            ],
        ))
        .item(sub("Headers & footers", vec![entry("Header", Cmd::Header), entry("Footer", Cmd::Footer)]))
        .item(sub("Page numbers", vec![entry("In the header", Cmd::PageNumbers(false)), entry("In the footer", Cmd::PageNumbers(true))]));
    let styles: Vec<MenuEntry> = STYLES.iter().map(|(id, name)| entry(name, Cmd::Style(id))).collect();
    let format = Menu::new("m-format")
        .item(sub(
            "Text",
            vec![
                entry("Bold", Cmd::Bold),
                entry("Italic", Cmd::Italic),
                entry("Underline", Cmd::Underline),
                entry("Strikethrough", Cmd::Strike),
                entry("Superscript", Cmd::Superscript),
                entry("Subscript", Cmd::Subscript),
                entry("Increase font size", Cmd::SizeUp),
                entry("Decrease font size", Cmd::SizeDown),
                MenuEntry::item(sub(
                    "Capitalization",
                    vec![entry("lowercase", Cmd::Case(0)), entry("UPPERCASE", Cmd::Case(1)), entry("Title Case", Cmd::Case(2))],
                )),
            ],
        ))
        .item(sub("Paragraph styles", styles))
        .item(sub(
            "Align & indent",
            vec![
                entry("Left", Cmd::Align(Align::Left)),
                entry("Center", Cmd::Align(Align::Center)),
                entry("Right", Cmd::Align(Align::Right)),
                entry("Justified", Cmd::Align(Align::Justify)),
                entry("Increase indent", Cmd::Indent(true)),
                entry("Decrease indent", Cmd::Indent(false)),
            ],
        ))
        .item(sub("Line & paragraph spacing", spacing_entries()))
        .item(sub("Columns", vec![entry("One column", Cmd::Columns(1)), entry("Two columns", Cmd::Columns(2)), entry("Three columns", Cmd::Columns(3))]))
        .item(sub(
            "Bullets & numbering",
            vec![entry("Bulleted list", Cmd::List(ListKind::Bullet)), entry("Numbered list", Cmd::List(ListKind::Numbered)), entry("Checklist", Cmd::List(ListKind::Check))],
        ))
        .item(sub(
            "Table",
            vec![
                entry("Insert row above", Cmd::RowAbove),
                entry("Insert row below", Cmd::RowBelow),
                entry("Insert column left", Cmd::ColLeft),
                entry("Insert column right", Cmd::ColRight),
                entry("Delete row", Cmd::DeleteRow),
                entry("Delete column", Cmd::DeleteCol),
                entry("Delete table", Cmd::DeleteTable),
            ],
        ))
        .item(sub(
            "Image",
            IMAGE_MODES
                .iter()
                .enumerate()
                .map(|(k, l)| MenuEntry::item(item(l, Cmd::ImageWrap(k as u8)).checked(s.ed.selected_image().is_some_and(|(_, i)| image_mode(i) == k as u8))))
                .chain([MenuEntry::Separator, entry("Alt text…", Cmd::AltText), entry("Reset size", Cmd::ImageResetSize)])
                .collect(),
        ))
        .separator()
        .item(item("Clear formatting", Cmd::ClearFormatting).shortcut("Ctrl+\\"));
    let tools = Menu::new("m-tools")
        .item(item("Word count", Cmd::WordCount).shortcut("Ctrl+Shift+C"))
        .item(item("Spell check", Cmd::ToggleSpelling).checked(s.spellcheck));
    let help = Menu::new("m-help").item(item("Keyboard shortcuts", Cmd::Shortcuts).shortcut("Ctrl+/")).item(item("About Quire", Cmd::About));
    Menubar::new("menubar")
        .label("Main menu")
        .gap(0.0)
        .open(s.menu.as_deref())
        .on_open_change(|s: &mut App, open: Option<&str>| {
            s.menu = open.map(str::to_owned);
            s.dropdown = None;
        })
        .menu(MenubarMenu::new("File", file))
        .menu(MenubarMenu::new("Edit", edit))
        .menu(MenubarMenu::new("View", view))
        .menu(MenubarMenu::new("Insert", insert))
        .menu(MenubarMenu::new("Format", format))
        .menu(MenubarMenu::new("Tools", tools))
        .menu(MenubarMenu::new("Help", help))
        .build(k, layer)
}

fn spacing_entries() -> Vec<MenuEntry> {
    vec![
        entry("Single", Cmd::LineSpacing(1.0)),
        entry("1.15", Cmd::LineSpacing(1.15)),
        entry("1.5", Cmd::LineSpacing(1.5)),
        entry("Double", Cmd::LineSpacing(2.0)),
        entry("Add/remove space before paragraph", Cmd::ToggleSpaceBefore),
        entry("Add/remove space after paragraph", Cmd::ToggleSpaceAfter),
    ]
}

pub const IMAGE_MODES: [&str; 5] = ["In line", "Wrap text", "Break text", "Behind text", "In front of text"];

/// The wrap mode index of an image (see [`IMAGE_MODES`]).
pub fn image_mode(img: &Image) -> u8 {
    match &img.anchor {
        None => 0,
        Some(a) => match a.wrap {
            Wrap::Square => 1,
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

/// The title row: doc icon, editable title, menu bar.
pub fn header(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let dirty = if s.ed.is_dirty() { "Unsaved changes" } else if s.path.is_some() { "Saved" } else { "" };
    let title = text_input(&s.title, theme::TITLE)
        .key("title")
        .single_line()
        .w(320.0)
        .h(26.0)
        .px(4.0)
        .radius(4.0)
        .hover(theme::hover())
        .color(theme::text())
        .on_edit(|s: &mut App| &mut s.title)
        .on_submit(|_: &mut App, tx: &mut Tx| tx.blur());
    row()
        .w_full()
        .px(12.0)
        .pt(8.0)
        .pb(2.0)
        .gap(8.0)
        .center_y()
        .fill(theme::bg())
        .child(icon(&ic::DESCRIPTION, 40.0).color(Color::srgb(0x4285F4)))
        .child(
            col()
                .gap(0.0)
                .child(row().gap(10.0).center_y().child(title).child(text(dirty).font(theme::UI_SMALL).color(theme::text_dim())))
                .child(menubar(s, k, layer)),
        )
        .child(spacer())
}

fn tool(key: &'static str, i: &'static Icon, label: &'static str, active: bool, c: Cmd) -> El {
    row()
        .key(key)
        .size(28.0, 28.0)
        .center()
        .radius(4.0)
        .fill(if active { theme::active() } else { Color::TRANSPARENT })
        .hover(theme::hover())
        .child(icon(i, 20.0).color(theme::icon()))
        .help(label)
        .label(label)
        .role("button")
        .on_press(move |s: &mut App, tx: &mut Tx| cmd::run(s, c.clone(), tx))
}

fn sep() -> El {
    el().w(1.0).h(20.0).mx(4.0).fill(theme::divider())
}

/// A toolbar dropdown: `trigger` toggles a menu of `entries`.
fn dropdown(s: &App, k: &Kit, layer: &mut Vec<El>, key: &'static str, trigger: El, entries: Vec<MenuEntry>, min_w: f32) -> El {
    let trigger = trigger.key(format!("{key}-btn")).on_press(move |s: &mut App| {
        s.menu = None;
        s.dropdown = if s.dropdown == Some(key) { None } else { Some(key) };
    });
    let mut m = Menu::new(key).trigger(trigger).open(s.dropdown == Some(key)).min_width(min_w).on_close(|s: &mut App| s.dropdown = None);
    for e in entries {
        m = match e {
            MenuEntry::Item(i) => m.item(*i),
            MenuEntry::Custom(c) => m.custom(c),
            MenuEntry::Separator => m.separator(),
            MenuEntry::Label(l) => m.group_label(l),
        };
    }
    m.build(k, layer)
}

fn label_button(label: String, w: f32) -> El {
    row()
        .h(28.0)
        .w(w)
        .px(6.0)
        .center_y()
        .radius(4.0)
        .hover(theme::hover())
        .child(text(label).font(theme::UI_SMALL).color(theme::text()).truncate())
        .child(spacer())
        .child(icon(&ic::ARROW_DROP_DOWN, 18.0).color(theme::icon()))
}

const PALETTE: &[u32] = &[
    0x000000, 0x434343, 0x666666, 0x999999, 0xB7B7B7, 0xCCCCCC, 0xD9D9D9, 0xEFEFEF, 0xF3F3F3, 0xFFFFFF, 0x980000, 0xFF0000, 0xFF9900, 0xFFFF00,
    0x00FF00, 0x00FFFF, 0x4A86E8, 0x0000FF, 0x9900FF, 0xFF00FF, 0xE6B8AF, 0xF4CCCC, 0xFCE5CD, 0xFFF2CC, 0xD9EAD3, 0xD0E0E3, 0xC9DAF8, 0xCFE2F3,
    0xD9D2E9, 0xEAD1DC, 0xDD7E6B, 0xEA9999, 0xF9CB9C, 0xFFE599, 0xB6D7A8, 0xA2C4C9, 0xA4C2F4, 0x9FC5E8, 0xB4A7D6, 0xD5A6BD, 0xCC4125, 0xE06666,
    0xF6B26B, 0xFFD966, 0x93C47D, 0x76A5AF, 0x6D9EEB, 0x6FA8DC, 0x8E7CC3, 0xC27BA0, 0xA61C00, 0xCC0000, 0xE69138, 0xF1C232, 0x6AA84F, 0x45818E,
    0x3C78D8, 0x3D85C6, 0x674EA7, 0xA64D79,
];

fn palette(highlight: bool) -> El {
    let mut grid = col().gap(2.0).padding(8.0);
    let none_label = if highlight { "None" } else { "Reset" };
    grid = grid.child(
        row()
            .h(26.0)
            .px(6.0)
            .center_y()
            .radius(4.0)
            .hover(theme::hover())
            .child(text(none_label).font(theme::UI_SMALL).color(theme::text()))
            .on_press(move |s: &mut App, tx: &mut Tx| cmd::run(s, if highlight { Cmd::Highlight(None) } else { Cmd::Color(None) }, tx)),
    );
    for chunk in PALETTE.chunks(10) {
        let mut r = row().gap(2.0);
        for &c in chunk {
            r = r.child(
                el().size(20.0, 20.0)
                    .radius(10.0)
                    .fill(Color::srgb(c))
                    .outline(1.0, 0.0, Color::srgb(0xDADCE0))
                    .hover(Color::srgba_u8(0, 0, 0, 40))
                    .help(format!("#{c:06X}"))
                    .on_press(move |s: &mut App, tx: &mut Tx| cmd::run(s, if highlight { Cmd::Highlight(Some(Rgb(c))) } else { Cmd::Color(Some(Rgb(c))) }, tx)),
            );
        }
        grid = grid.child(r);
    }
    grid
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
    let align = para.align.unwrap_or_default();

    let zoom_entries = [50, 75, 90, 100, 125, 150, 200]
        .iter()
        .map(|&z| MenuEntry::item(item(&format!("{z}%"), Cmd::Zoom(z as f32 / 100.0))))
        .chain([MenuEntry::item(item("Fit", Cmd::ZoomFit))])
        .collect();
    let style_entries = STYLES.iter().map(|(id, n)| MenuEntry::item(item(n, Cmd::Style(id)).checked(*id == style_id))).collect();
    let mut font_names: Vec<String> = ["Arial", "Calibri", "Cambria", "Comic Sans MS", "Courier New", "Georgia", "Times New Roman", "Trebuchet MS", "Verdana"].iter().map(|s| s.to_string()).collect();
    for f in &s.fonts {
        if font_names.len() > 60 {
            break;
        }
        if !font_names.contains(f) {
            font_names.push(f.clone());
        }
    }
    let font_entries = font_names.iter().map(|f| MenuEntry::item(item(f, Cmd::Font(f.clone())).checked(*f == font))).collect();
    let size_entries = [8, 9, 10, 11, 12, 14, 18, 24, 30, 36, 48, 60, 72, 96].iter().map(|&p| MenuEntry::item(item(&p.to_string(), Cmd::Size(p as f32)).checked((size - p as f32).abs() < 0.01))).collect();
    let align_entries = vec![
        MenuEntry::item(item("Left", Cmd::Align(Align::Left)).checked(align == Align::Left).icon(&ic::FORMAT_ALIGN_LEFT)),
        MenuEntry::item(item("Center", Cmd::Align(Align::Center)).checked(align == Align::Center).icon(&ic::FORMAT_ALIGN_CENTER)),
        MenuEntry::item(item("Right", Cmd::Align(Align::Right)).checked(align == Align::Right).icon(&ic::FORMAT_ALIGN_RIGHT)),
        MenuEntry::item(item("Justified", Cmd::Align(Align::Justify)).checked(align == Align::Justify).icon(&ic::FORMAT_ALIGN_JUSTIFY)),
    ];
    let align_icon = match align {
        Align::Left => &ic::FORMAT_ALIGN_LEFT,
        Align::Center => &ic::FORMAT_ALIGN_CENTER,
        Align::Right => &ic::FORMAT_ALIGN_RIGHT,
        Align::Justify => &ic::FORMAT_ALIGN_JUSTIFY,
    };
    let icon_btn = |i: &'static Icon, label: &'static str| row().size(28.0, 28.0).center().radius(4.0).hover(theme::hover()).child(icon(i, 20.0).color(theme::icon())).help(label).label(label);
    let color_btn = |i: &'static Icon, label: &'static str, bar: Color| {
        col().size(28.0, 28.0).center().radius(4.0).hover(theme::hover()).help(label).label(label)
            .child(icon(i, 18.0).color(theme::icon()))
            .child(el().w(16.0).h(3.0).mt(-2.0).fill(bar))
    };
    let text_color = match caret.color {
        Some(Color_::Rgb(c)) => Color::srgb(c.0),
        _ => Color::BLACK,
    };
    let hl_color = match caret.highlight {
        Some(Highlight::Rgb(c)) => Color::srgb(c.0),
        _ => Color::TRANSPARENT,
    };
    let pill = row()
        .key("toolbar")
        .h(40.0)
        .px(8.0)
        .gap(1.0)
        .center_y()
        .radius(20.0)
        .fill(theme::toolbar())
        .child(tool("t-undo", &ic::UNDO, "Undo (Ctrl+Z)", false, Cmd::Undo))
        .child(tool("t-redo", &ic::REDO, "Redo (Ctrl+Y)", false, Cmd::Redo))
        .child(tool("t-print", &ic::PRINT, "Print (Ctrl+P)", false, Cmd::Print))
        .child(tool("t-find", &ic::SEARCH, "Find and replace (Ctrl+H)", false, Cmd::FindReplace))
        .child(sep())
        .child(dropdown(s, k, layer, "dd-zoom", label_button(format!("{}%", (s.zoom * 100.0).round()), 72.0), zoom_entries, 100.0))
        .child(sep())
        .child(dropdown(s, k, layer, "dd-style", label_button(style_name, 116.0), style_entries, 200.0))
        .child(sep())
        .child(dropdown(s, k, layer, "dd-font", label_button(font.clone(), 110.0), font_entries, 220.0))
        .child(sep())
        .child(tool("t-size-down", &ic::REMOVE, "Decrease font size (Ctrl+Shift+,)", false, Cmd::SizeDown))
        .child(dropdown(
            s,
            k,
            layer,
            "dd-size",
            row().h(26.0).w(36.0).center().radius(4.0).outline(1.0, 0.0, Color::srgb(0x747775)).child(text(fmt_size(size)).font(theme::UI_SMALL).color(theme::text())),
            size_entries,
            70.0,
        ))
        .child(tool("t-size-up", &ic::ADD, "Increase font size (Ctrl+Shift+.)", false, Cmd::SizeUp))
        .child(sep())
        .child(tool("t-bold", &ic::FORMAT_BOLD, "Bold (Ctrl+B)", caret.bold == Some(true), Cmd::Bold))
        .child(tool("t-italic", &ic::FORMAT_ITALIC, "Italic (Ctrl+I)", caret.italic == Some(true), Cmd::Italic))
        .child(tool("t-underline", &ic::FORMAT_UNDERLINED, "Underline (Ctrl+U)", caret.underline.is_some_and(|u| u != Underline::None), Cmd::Underline))
        .child(dropdown(s, k, layer, "dd-color", color_btn(&ic::FORMAT_COLOR_TEXT, "Text color", text_color), vec![MenuEntry::Custom(palette(false))], 240.0))
        .child(dropdown(s, k, layer, "dd-highlight", color_btn(&ic::INK_HIGHLIGHTER, "Highlight color", hl_color), vec![MenuEntry::Custom(palette(true))], 240.0))
        .child(sep())
        .child(tool("t-link", &ic::LINK, "Insert link (Ctrl+K)", caret.link.is_some(), Cmd::Link))
        .child(tool("t-image", &ic::IMAGE, "Insert image", false, Cmd::InsertImage))
        .child(tool("t-table", &ic::TABLE, "Insert table", false, Cmd::InsertTable(3, 3)))
        .child(sep())
        .child(dropdown(s, k, layer, "dd-align", icon_btn(align_icon, "Align"), align_entries, 150.0))
        .child(dropdown(s, k, layer, "dd-spacing", icon_btn(&ic::FORMAT_LINE_SPACING, "Line & paragraph spacing"), spacing_entries(), 280.0))
        .child(tool("t-check", &ic::CHECKLIST, "Checklist (Ctrl+Shift+9)", list == Some(ListKind::Check), Cmd::List(ListKind::Check)))
        .child(tool("t-bullets", &ic::FORMAT_LIST_BULLETED, "Bulleted list (Ctrl+Shift+8)", list == Some(ListKind::Bullet), Cmd::List(ListKind::Bullet)))
        .child(tool("t-numbers", &ic::FORMAT_LIST_NUMBERED, "Numbered list (Ctrl+Shift+7)", list == Some(ListKind::Numbered), Cmd::List(ListKind::Numbered)))
        .child(tool("t-outdent", &ic::FORMAT_INDENT_DECREASE, "Decrease indent (Ctrl+[)", false, Cmd::Indent(false)))
        .child(tool("t-indent", &ic::FORMAT_INDENT_INCREASE, "Increase indent (Ctrl+])", false, Cmd::Indent(true)))
        .child(sep())
        .child(tool("t-clear", &ic::FORMAT_CLEAR, "Clear formatting (Ctrl+\\)", false, Cmd::ClearFormatting));
    row().w_full().px(12.0).pb(6.0).fill(theme::bg()).child(pill.clip_soft(0.0))
}

type Color_ = quire_model::Color;

fn fmt_size(p: f32) -> String {
    if (p - p.round()).abs() < 0.01 { format!("{}", p.round() as i32) } else { format!("{p:.1}") }
}

/// The document outline: headings, click to go there.
pub fn outline(s: &App) -> El {
    let mut list = col().gap(2.0).w_full();
    let mut any = false;
    for (i, b) in s.ed.doc.body.iter().enumerate() {
        let Block::Para(p) = b else { continue };
        let r = s.ed.doc.styles.resolve_para(&p.props, &s.ed.doc.numbering);
        let Some(level) = r.outline_level.filter(|l| *l < 6) else { continue };
        let t = p.plain_text();
        if t.trim().is_empty() {
            continue;
        }
        any = true;
        let current = s.ed.sel.focus.path.first() == Some(&(i as u32));
        list = list.child(
            row()
                .w_full()
                .h(28.0)
                .pl(8.0 + level as f32 * 12.0)
                .pr(8.0)
                .center_y()
                .radius(14.0)
                .fill(if current { theme::active() } else { Color::TRANSPARENT })
                .hover(theme::hover())
                .child(text(t.trim().to_owned()).font(if level == 0 { theme::UI_MEDIUM } else { theme::UI_SMALL }).color(theme::text()).truncate())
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
    if !any {
        list = list.child(text("Headings you add to the document will appear here.").font(theme::UI_SMALL).color(theme::text_dim()).wrap());
    }
    col()
        .w(240.0)
        .h_full()
        .px(16.0)
        .pt(16.0)
        .gap(12.0)
        .fill(theme::bg())
        .child(row().gap(8.0).center_y().child(icon(&ic::LIST, 20.0).color(theme::icon())).child(text("Outline").font(theme::UI_MEDIUM).color(theme::text())))
        .child(list)
}

/// A horizontal ruler over the first page's text column.
pub fn ruler(s: &App) -> El {
    let k = s.k();
    let Some(page) = s.layout.pages.first() else { return el() };
    let w = page.w * k;
    let mut r = el().w(w).h(22.0).fill(Color::WHITE).outline(1.0, 0.0, theme::border());
    // Margins shaded.
    r = r.child(el().absolute(0.0, 0.0).size(page.margin_left * k, 22.0).fill(Color::srgb(0xF1F3F4)));
    r = r.child(el().absolute(w - page.margin_right * k, 0.0).size(page.margin_right * k, 22.0).fill(Color::srgb(0xF1F3F4)));
    // Ticks every quarter inch, numbers every inch from the left margin.
    let left = page.margin_left;
    let mut t = -((left / 18.0).floor()) * 18.0;
    while left + t <= page.w {
        let x = (left + t) * k;
        let inch = (t / 72.0).round();
        let is_inch = (t - inch * 72.0).abs() < 0.1;
        if is_inch && inch > 0.0 {
            r = r.child(text(format!("{}", inch as i32)).font(rune::tok::TextStyle::new(10.0, 400.0)).color(theme::text_dim()).absolute(x - 3.0, 4.0));
        } else if !is_inch {
            let h = if (t / 36.0 - (t / 36.0).round()).abs() < 0.01 { 6.0 } else { 3.0 };
            r = r.child(el().absolute(x, 22.0 - h - 3.0).size(1.0, h).fill(theme::divider()));
        }
        t += 18.0;
    }
    // Indent markers of the caret's paragraph.
    if let Some((_, pp, _)) = s.layout.locate(&s.ed.sel.focus, s.caret_page) {
        let g = &pp.layout.geom;
        let lx = (pp.x + g.left) * k;
        let fx = (pp.x + g.left + g.first) * k;
        let rx = (pp.x + pp.layout.width - g.right) * k;
        r = r.child(el().absolute(fx - 5.0, 0.0).size(10.0, 4.0).fill(Color::srgb(0x1A73E8)).radius(1.0));
        r = r.child(el().absolute(lx - 5.0, 15.0).size(10.0, 6.0).fill(Color::srgb(0x1A73E8)).radius(1.0));
        r = r.child(el().absolute(rx - 5.0, 15.0).size(10.0, 6.0).fill(Color::srgb(0x1A73E8)).radius(1.0));
    }
    row().w_full().h(26.0).pb(4.0).justify_center().fill(theme::bg()).child(r)
}

fn button(label: &str, primary: bool, f: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    row()
        .h(36.0)
        .px(20.0)
        .center()
        .radius(18.0)
        .fill(if primary { theme::accent() } else { Color::TRANSPARENT })
        .outline(if primary { 0.0 } else { 1.0 }, 0.0, theme::border())
        .hover(if primary { Color::srgba_u8(255, 255, 255, 30) } else { theme::hover() })
        .child(text(label.to_owned()).font(theme::UI_MEDIUM).color(if primary { Color::WHITE } else { theme::accent() }))
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .on_press(f)
}

fn field(edit: &TextEdit, key: &'static str, placeholder: &str, lens: fn(&mut App) -> &mut TextEdit) -> El {
    text_input(edit, theme::UI)
        .key(key)
        .single_line()
        .w_full()
        .h(36.0)
        .px(10.0)
        .radius(4.0)
        .outline(1.0, 0.0, Color::srgb(0x747775))
        .placeholder(placeholder.to_owned(), theme::text_dim())
        .color(theme::text())
        .on_edit(lens)
}

fn card(title: &str, w: f32, body: El) -> El {
    col()
        .w(w)
        .padding(24.0)
        .gap(16.0)
        .radius(16.0)
        .fill(theme::panel())
        .shadow(4.0, 24.0, Color::srgba_u8(0, 0, 0, 60))
        .child(text(title.to_owned()).font(rune::tok::TextStyle::new(22.0, 400.0)).color(theme::text()))
        .child(body)
        .on_press(|_: &mut App| {})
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
                            .child(spacer())
                            .child(text(status).font(theme::UI_SMALL).color(theme::text_dim())),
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
            let (w, c, p) = s.ed.counts(false);
            let pages = s.layout.pages.len();
            let line = |k: &str, v: String| row().w_full().child(text(k.to_owned()).font(theme::UI).color(theme::text())).child(spacer()).child(text(v).font(theme::UI_MEDIUM).color(theme::text()));
            card(
                "Word count",
                360.0,
                col()
                    .gap(10.0)
                    .w_full()
                    .child(line("Pages", pages.to_string()))
                    .child(line("Words", w.to_string()))
                    .child(line("Characters", c.to_string()))
                    .child(line("Paragraphs", p.to_string()))
                    .child(row().w_full().child(spacer()).child(button("OK", true, |s, _| s.dialog = None))),
            )
        }
        Dialog::Link => card(
            "Link",
            440.0,
            col()
                .gap(12.0)
                .w_full()
                .child(field(&s.link_edit, "link-url", "Paste or type a link", |s| &mut s.link_edit).on_submit(|s: &mut App, tx: &mut Tx| {
                    let url = s.link_edit.text.clone();
                    s.dialog = None;
                    cmd::apply_link(s, &url, tx);
                }))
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
            card(
                "Page setup",
                420.0,
                col()
                    .gap(14.0)
                    .w_full()
                    .child(row().gap(16.0).child(choice("Portrait", !s.setup_landscape, |s| s.setup_landscape = false)).child(choice("Landscape", s.setup_landscape, |s| s.setup_landscape = true)))
                    .child(row().gap(16.0).child(choice("Letter (8.5\" × 11\")", s.setup_letter, |s| s.setup_letter = true)).child(choice("A4", !s.setup_letter, |s| s.setup_letter = false)))
                    .child(margins)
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
        Dialog::Error(e) => card("Something went wrong", 440.0, col().gap(16.0).w_full().child(text(e.clone()).font(theme::UI).color(theme::text()).wrap()).child(row().w_full().child(spacer()).child(button("OK", true, |s, _| s.dialog = None)))),
        Dialog::About => card(
            "Quire",
            420.0,
            col()
                .gap(12.0)
                .w_full()
                .child(text("A fast, minimal word processor for DOCX and ODT documents. Built with Rust and Rune.").font(theme::UI).color(theme::text()).wrap())
                .child(text("Carlito and Caladea fonts: SIL Open Font License. Icons: Material Symbols, Apache License 2.0.").font(theme::UI_SMALL).color(theme::text_dim()).wrap())
                .child(row().w_full().child(spacer()).child(button("OK", true, |s, _| s.dialog = None))),
        ),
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
                ("Line break", "Shift+Enter"),
                ("Footnote", "Ctrl+Alt+F"),
                ("Find / replace", "Ctrl+F / Ctrl+H"),
                ("Paste without formatting", "Ctrl+Shift+V"),
                ("Word count", "Ctrl+Shift+C"),
                ("Zoom in / out", "Ctrl+= / Ctrl+-"),
                ("Lists and headings while typing", "* , 1. , [] , # then space"),
            ];
            let mut list = col().gap(6.0).w_full();
            for (a, b) in rows {
                list = list.child(row().w_full().child(text(a).font(theme::UI_SMALL).color(theme::text())).child(spacer()).child(text(b).font(theme::UI_SMALL).color(theme::text_dim())));
            }
            card("Keyboard shortcuts", 520.0, col().gap(14.0).w_full().child(list).child(row().w_full().child(spacer()).child(button("Close", true, |s, _| s.dialog = None))))
        }
    };
    Some(
        col()
            .key("dialog-scrim")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(Color::srgba_u8(32, 33, 36, 90))
            .child(body)
            .on_press(|s: &mut App| {
                if !matches!(s.dialog, Some(Dialog::Unsaved(_))) {
                    s.dialog = None;
                }
            }),
    )
}

fn apply_alt(s: &mut App, tx: &mut Tx) {
    s.dialog = None;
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
        AfterSave::Quit => tx.quit(),
    }
}

fn apply_page_setup(s: &mut App, tx: &mut Tx) {
    let parse = |t: &TextEdit| t.text.trim().trim_end_matches(['"', 'i', 'n']).trim().parse::<f32>().ok().filter(|v| (0.0..=5.0).contains(v)).map(|v| (v * 1440.0).round() as i32);
    let m: Vec<Option<i32>> = s.setup_fields.iter().map(parse).collect();
    let (landscape, letter) = (s.setup_landscape, s.setup_letter);
    s.dialog = None;
    s.ed.checkpoint(EditKind::Other);
    let apply = |sect: &mut Section| {
        let (w, h) = if letter { (12240, 15840) } else { (11906, 16838) };
        let (w, h) = if landscape { (h, w) } else { (w, h) };
        sect.page_w = w;
        sect.page_h = h;
        sect.landscape = landscape;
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
    let mut m = rune_kit::context_menu("ctx", trigger, s.ctx_menu);
    // Spelling suggestions for the word under the caret come first, as in Google Docs.
    if s.spellcheck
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
            .item(MenuItem::new("Add to dictionary").on_select(move |_: &mut App| rune::spell::learn(&learn)))
            .separator();
    }
    if s.ctx_menu.is_some()
        && let Some((_, img)) = s.ed.selected_image()
    {
        let mode = image_mode(img);
        for (k, label) in IMAGE_MODES.iter().enumerate() {
            m = m.item(item(label, Cmd::ImageWrap(k as u8)).checked(mode == k as u8));
        }
        m = m.separator().item(item("Alt text…", Cmd::AltText)).item(item("Reset size", Cmd::ImageResetSize)).separator();
    }
    let mut m = m
        .item(item("Cut", Cmd::Cut).shortcut("Ctrl+X"))
        .item(item("Copy", Cmd::Copy).shortcut("Ctrl+C"))
        .item(item("Paste", Cmd::Paste).shortcut("Ctrl+V"))
        .item(item("Paste without formatting", Cmd::PastePlain).shortcut("Ctrl+Shift+V"))
        .separator()
        .item(item("Insert link", Cmd::Link).shortcut("Ctrl+K"));
    if in_table {
        m = m
            .separator()
            .item(item("Insert row above", Cmd::RowAbove))
            .item(item("Insert row below", Cmd::RowBelow))
            .item(item("Insert column left", Cmd::ColLeft))
            .item(item("Insert column right", Cmd::ColRight))
            .item(item("Delete row", Cmd::DeleteRow))
            .item(item("Delete column", Cmd::DeleteCol))
            .item(item("Delete table", Cmd::DeleteTable));
    }
    m.separator()
        .item(item("Clear formatting", Cmd::ClearFormatting).shortcut("Ctrl+\\"))
        .on_close(|s: &mut App| s.ctx_menu = None)
        .build(k, layer)
}
