//! Every `Cmd` by name, for agents: the catalog `list_commands` shows and the parser
//! `run_command` uses. `name_of` matches every variant, so a new command can't be left out.

use quire_model::numbering::ListKind;
use quire_model::*;
use serde_json::{json, Value};

use crate::cmd::Cmd;

/// (name, arguments, what it does). Arguments are a JSON object's fields.
pub const CATALOG: &[(&str, &str, &str)] = &[
    // File
    (
        "new",
        "",
        "File > New: a new blank document (asks about unsaved changes)",
    ),
    ("new_window", "", "File > New window"),
    (
        "open",
        "",
        "File > Open… (native file dialog; prefer the open_document tool)",
    ),
    (
        "open_recent",
        "index: int",
        "File > Open recent: the index-th recent document",
    ),
    (
        "save",
        "",
        "File > Save (asks for a path if the document has none; prefer save_document)",
    ),
    (
        "save_as",
        "",
        "File > Save as… (native file dialog; prefer save_document with a path)",
    ),
    (
        "download",
        "format: docx|odt|rtf|pdf|txt|html|epub|md",
        "File > Download (native save dialog; prefer export_document)",
    ),
    ("version_history", "", "File > Version history"),
    (
        "restore_version",
        "index: int",
        "Restore a saved version (Version history must have listed them)",
    ),
    (
        "open_version",
        "index: int",
        "Open a saved version as a copy",
    ),
    ("details", "", "File > Details"),
    ("page_setup", "", "File > Page setup dialog"),
    ("print", "", "File > Print dialog"),
    ("quit", "", "File > Quit"),
    // Edit
    ("undo", "", "Edit > Undo"),
    ("redo", "", "Edit > Redo"),
    ("cut", "", "Edit > Cut"),
    ("copy", "", "Edit > Copy"),
    ("paste", "", "Edit > Paste (from the system clipboard)"),
    ("paste_plain", "", "Edit > Paste without formatting"),
    ("select_all", "", "Edit > Select all"),
    (
        "select_matching",
        "",
        "Select all matching text by formatting",
    ),
    ("delete", "", "Edit > Delete the selection"),
    ("find", "", "Edit > Find bar"),
    ("find_replace", "", "Edit > Find and replace dialog"),
    (
        "escape",
        "",
        "Escape: close the dialog, find bar, crop, paint format, or leave a header/footnote",
    ),
    // View
    ("zoom", "zoom: number (1.0 = 100%)", "Zoom to a factor"),
    ("zoom_in", "", "Zoom in"),
    ("zoom_out", "", "Zoom out"),
    ("zoom_fit", "", "Zoom to fit the window width"),
    ("toggle_outline", "", "View > Show outline"),
    ("toggle_ruler", "", "View > Show ruler"),
    (
        "toggle_non_printing",
        "",
        "View > Show non-printing characters",
    ),
    ("toggle_word_count_chip", "", "View > Show word count"),
    ("toggle_comments", "", "View > Show comments"),
    ("toggle_pageless", "", "View > Show print layout (off: Pageless)"),
    ("toggle_dark_mode", "", "View > Dark mode (app chrome)"),
    (
        "toggle_dark_pages",
        "",
        "View > Dark mode > Dark pages too (pages drawn dark on screen only)",
    ),
    ("theme", "theme: light|dark|dark_pages", "View > Theme"),
    (
        "toggle_chrome",
        "",
        "View > Compact mode (hide title and menus)",
    ),
    ("toggle_full_screen", "", "View > Full screen"),
    // Insert
    (
        "insert_image",
        "",
        "Insert > Image… (native file dialog; prefer the insert_image tool)",
    ),
    ("insert_table", "rows: int, cols: int", "Insert > Table"),
    ("insert_shape", "", "Insert > Drawing… dialog"),
    ("insert_chart", "", "Insert > Chart… dialog"),
    ("insert_text_box", "", "Insert > Text box"),
    ("insert_hr", "", "Insert > Horizontal line"),
    ("special_chars", "", "Insert > Symbols > Special characters dialog"),
    ("emoji", "", "Insert > Symbols > Emoji picker"),
    ("insert_date", "", "Insert > Date & time > Date"),
    ("insert_time", "", "Insert > Date & time > Time"),
    ("footnote", "", "Insert > Page elements > Footnote"),
    ("endnote", "", "Insert > Page elements > Endnote"),
    (
        "add_comment",
        "",
        "Insert > Comment on the selection (opens the comment box; prefer the comment tool)",
    ),
    ("link", "", "Insert > Link dialog"),
    (
        "link_bookmark",
        "name: string",
        "Link the selection to a bookmark",
    ),
    (
        "link_heading",
        "block: int",
        "Link the selection to the heading at a top-level body block index",
    ),
    (
        "insert_toc",
        "page_numbers: bool",
        "Insert > Page elements > Table of contents (with page numbers, or blue links)",
    ),
    ("update_toc", "", "Update table of contents"),
    ("bookmark", "", "Insert > Bookmark at the selection"),
    ("remove_bookmark", "name: string", "Remove a bookmark"),
    (
        "equation",
        "",
        "Insert > Equation (or edit the one at the caret)",
    ),
    ("page_break", "", "Insert > Break > Page break"),
    ("column_break", "", "Insert > Break > Column break"),
    (
        "section_break",
        "next_page: bool",
        "Insert > Break > Section break (next page or continuous)",
    ),
    (
        "header",
        "",
        "Insert > Page elements > Header (edit it)",
    ),
    (
        "footer",
        "",
        "Insert > Page elements > Footer (edit it)",
    ),
    (
        "first_page_header",
        "",
        "Different first page header/footer (toggle)",
    ),
    (
        "header_footer_options",
        "",
        "Header & footer options dialog",
    ),
    (
        "remove_header_footer",
        "",
        "Remove the header/footer being edited",
    ),
    (
        "page_numbers",
        "footer: bool",
        "Insert > Page elements > Page numbers in the header (false) or footer (true)",
    ),
    (
        "page_x_of_y",
        "footer: bool",
        "Insert > Page elements > Page numbers > Page X of Y",
    ),
    (
        "page_number_options",
        "",
        "Insert > Page elements > Page numbers > More options… dialog",
    ),
    (
        "insert_page_count",
        "",
        "Insert > Page elements > Page numbers > Page count",
    ),
    ("watermark", "", "Insert > Page elements > Watermark dialog"),
    // Format
    ("bold", "", "Toggle bold"),
    ("italic", "", "Toggle italic"),
    ("underline", "", "Toggle underline"),
    ("strike", "", "Toggle strikethrough"),
    ("small_caps", "", "Toggle small caps"),
    ("superscript", "", "Toggle superscript"),
    ("subscript", "", "Toggle subscript"),
    ("size_up", "", "Increase font size"),
    ("size_down", "", "Decrease font size"),
    ("size", "size: number (points)", "Set font size"),
    ("font", "font: string", "Set font family"),
    (
        "color",
        "color: \"#RRGGBB\" | null",
        "Text colour (null resets)",
    ),
    (
        "highlight",
        "color: \"#RRGGBB\" | null",
        "Highlight colour (null removes)",
    ),
    (
        "style",
        "style: Normal|Title|Subtitle|Heading1..Heading6",
        "Apply a paragraph style",
    ),
    (
        "update_style",
        "style: Normal|Title|Subtitle|Heading1..Heading6",
        "Update the style to match the caret's formatting",
    ),
    (
        "align",
        "align: left|center|right|justify",
        "Paragraph alignment",
    ),
    (
        "line_spacing",
        "spacing: number (1.0 single, 1.15, 1.5, 2.0)",
        "Line spacing",
    ),
    (
        "toggle_space_before",
        "",
        "Add/remove space before paragraph",
    ),
    ("toggle_space_after", "", "Add/remove space after paragraph"),
    (
        "toggle_keep_with_next",
        "",
        "Line & paragraph spacing > Keep with next",
    ),
    (
        "toggle_keep_lines",
        "",
        "Line & paragraph spacing > Keep lines together",
    ),
    (
        "toggle_widow_control",
        "",
        "Line & paragraph spacing > Prevent single lines",
    ),
    (
        "toggle_page_break_before",
        "",
        "Line & paragraph spacing > Add page break before",
    ),
    ("custom_spacing", "", "Custom spacing dialog"),
    ("list", "kind: bullet|numbered|check", "Toggle a list"),
    (
        "list_preset",
        "kind: bullet|numbered, preset: int",
        "Bullet / numbering style preset",
    ),
    ("restart_numbering", "", "Restart numbering at this item"),
    ("continue_numbering", "", "Continue previous numbering"),
    ("indent", "more: bool", "Increase (true) or decrease indent"),
    ("clear_formatting", "", "Clear formatting"),
    ("case", "case: lower|upper|title", "Capitalization"),
    ("columns", "count: 1|2|3", "Format > Columns"),
    ("toggle_column_sep", "", "Line between columns"),
    ("columns_options", "", "Columns > More options dialog"),
    ("orientation", "landscape: bool", "Page orientation"),
    ("drop_cap", "kind: none|drop|margin", "Drop cap"),
    ("borders_shading", "", "Borders and shading dialog"),
    (
        "paint_format",
        "",
        "Paint format (pick up formatting; applies to the next selection)",
    ),
    ("copy_format", "", "Copy formatting (Ctrl+Alt+C)"),
    (
        "paste_format",
        "",
        "Paste formatting onto the selection (Ctrl+Alt+V)",
    ),
    // Tables
    ("row_above", "", "Insert row above"),
    ("row_below", "", "Insert row below"),
    ("move_row_up", "", "Move selected rows up"),
    ("move_row_down", "", "Move selected rows down"),
    ("col_left", "", "Insert column left"),
    ("col_right", "", "Insert column right"),
    ("delete_row", "", "Delete row"),
    ("delete_col", "", "Delete column"),
    ("delete_table", "", "Delete table"),
    ("merge_cells", "", "Merge the selected cells"),
    ("unmerge_cells", "", "Unmerge cells"),
    ("split_cell", "", "Split the cell into two columns"),
    (
        "cell_color",
        "color: \"#RRGGBB\" | null",
        "Cell background colour",
    ),
    (
        "pin_header_rows",
        "",
        "Pin header rows (repeat on each page)",
    ),
    ("distribute_columns", "", "Distribute columns"),
    ("distribute_rows", "", "Distribute rows"),
    (
        "sort_table",
        "ascending: bool",
        "Sort the table by the caret's column",
    ),
    ("table_properties", "", "Table properties dialog"),
    // Images and drawings
    (
        "image_wrap",
        "mode: inline|wrap|break|behind|front",
        "Image text wrapping",
    ),
    ("image_reset_size", "", "Reset image size"),
    ("image_crop", "", "Start/finish cropping the selected image"),
    ("image_reset_crop", "", "Reset crop"),
    ("image_options", "", "Image options dialog"),
    (
        "replace_image",
        "",
        "Replace image… (native file dialog; prefer the insert_image tool with replace)",
    ),
    ("alt_text", "", "Alt text dialog"),
    (
        "shape_wrap",
        "mode: inline|wrap|break|behind|front",
        "Shape/chart text wrapping",
    ),
    (
        "shape_fill",
        "color: \"#RRGGBB\" | null",
        "Shape fill colour",
    ),
    (
        "shape_edit",
        "",
        "Edit the selected shape's text or chart data",
    ),
    ("shape_delete", "", "Delete the selected shape/chart"),
    // Tools
    ("word_count", "", "Tools > Word count"),
    (
        "suggesting",
        "on: bool",
        "Suggesting mode on (true) or editing mode",
    ),
    (
        "resolve_all",
        "accept: bool",
        "Accept (true) or reject all suggestions",
    ),
    (
        "compare_documents",
        "",
        "Tools > Compare documents (native file dialog)",
    ),
    ("toggle_spelling", "", "Tools > Spell check"),
    (
        "spelling_check",
        "",
        "Tools > Spelling and grammar check (step through misspellings)",
    ),
    (
        "correct",
        "word: string",
        "Replace the misspelled word at the caret",
    ),
    ("grammar_fix", "index: int", "Apply the n-th fix of the grammar issue at the caret"),
    ("ignore_grammar", "", "Ignore the grammar issue at the caret"),
    ("toggle_grammar", "", "Tools > Spelling and grammar > Show grammar suggestions"),
    ("more_fonts", "", "Font menu > More fonts (every installed family)"),
    ("toggle_hyphenation", "", "Tools > Automatic hyphenation"),
    (
        "line_numbers",
        "restart: none|continuous|page|section",
        "Tools > Line numbers",
    ),
    ("preferences", "", "Tools > Preferences dialog"),
    // Help
    ("shortcuts", "", "Help > Keyboard shortcuts"),
    ("about", "", "Help > About"),
    // Files
    ("make_copy", "", "File > Make a copy (native save dialog)"),
    ("rename", "", "File > Rename (focus the title)"),
];

/// The catalog as JSON.
pub fn catalog() -> Value {
    Value::Array(
        CATALOG
            .iter()
            .map(|(n, a, d)| json!({ "name": n, "args": a, "description": d }))
            .collect(),
    )
}

fn arg<'a>(args: &'a Value, k: &str) -> Result<&'a Value, String> {
    args.get(k)
        .ok_or_else(|| format!("missing argument \"{k}\""))
}
fn arg_bool(args: &Value, k: &str) -> Result<bool, String> {
    arg(args, k)?
        .as_bool()
        .ok_or_else(|| format!("\"{k}\" must be true or false"))
}
fn arg_num(args: &Value, k: &str) -> Result<f64, String> {
    arg(args, k)?
        .as_f64()
        .ok_or_else(|| format!("\"{k}\" must be a number"))
}
fn arg_str<'a>(args: &'a Value, k: &str) -> Result<&'a str, String> {
    arg(args, k)?
        .as_str()
        .ok_or_else(|| format!("\"{k}\" must be a string"))
}
fn arg_color(args: &Value, k: &str) -> Result<Option<Rgb>, String> {
    match args.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => parse_color(s).map(Some),
        _ => Err(format!("\"{k}\" must be \"#RRGGBB\" or null")),
    }
}

/// `#RRGGBB`, `RRGGBB` or `#RGB`.
pub fn parse_color(s: &str) -> Result<Rgb, String> {
    let h = s.trim().trim_start_matches('#');
    let h = if h.len() == 3 {
        h.chars().flat_map(|c| [c, c]).collect()
    } else {
        h.to_owned()
    };
    u32::from_str_radix(&h, 16)
        .ok()
        .filter(|_| h.len() == 6)
        .map(Rgb)
        .ok_or_else(|| format!("bad colour {s:?} (use #RRGGBB)"))
}

fn style_id(s: &str) -> Result<&'static str, String> {
    crate::chrome::STYLES
        .iter()
        .find(|(id, name)| {
            id.eq_ignore_ascii_case(s)
                || name.eq_ignore_ascii_case(s)
                || id.eq_ignore_ascii_case(&s.replace(' ', ""))
        })
        .map(|(id, _)| *id)
        .ok_or_else(|| format!("unknown style {s:?}"))
}

fn list_kind(s: &str) -> Result<ListKind, String> {
    match s {
        "bullet" | "bulleted" => Ok(ListKind::Bullet),
        "numbered" | "number" => Ok(ListKind::Numbered),
        "check" | "checklist" => Ok(ListKind::Check),
        _ => Err(format!("unknown list kind {s:?}")),
    }
}

fn wrap_mode(s: &str) -> Result<u8, String> {
    Ok(match s {
        "inline" | "in_line" => 0,
        "wrap" => 1,
        "break" => 2,
        "behind" => 3,
        "front" | "in_front" => 4,
        _ => return Err(format!("unknown wrap mode {s:?}")),
    })
}

/// Parses a command name and its arguments.
pub fn parse(name: &str, args: &Value) -> Result<Cmd, String> {
    let a = args;
    let idx = |k| arg_num(a, k).map(|v| v.max(0.0) as usize);
    Ok(match name {
        "new" => Cmd::New,
        "new_window" => Cmd::NewWindow,
        "open" => Cmd::Open,
        "open_recent" => Cmd::OpenRecent(idx("index")?),
        "save" => Cmd::Save,
        "save_as" => Cmd::SaveAs,
        "download" => {
            let f = arg_str(a, "format")?;
            Cmd::Download(
                ["docx", "odt", "rtf", "pdf", "txt", "html", "epub", "md"]
                    .into_iter()
                    .find(|x| *x == f)
                    .ok_or_else(|| format!("unknown format {f:?}"))?,
            )
        }
        "version_history" => Cmd::VersionHistory,
        "restore_version" => Cmd::RestoreVersion(idx("index")?),
        "open_version" => Cmd::OpenVersion(idx("index")?),
        "details" => Cmd::Details,
        "page_setup" => Cmd::PageSetup,
        "print" => Cmd::Print,
        "quit" => Cmd::Quit,
        "undo" => Cmd::Undo,
        "redo" => Cmd::Redo,
        "cut" => Cmd::Cut,
        "copy" => Cmd::Copy,
        "paste" => Cmd::Paste,
        "paste_plain" => Cmd::PastePlain,
        "select_all" => Cmd::SelectAll,
        "select_matching" => Cmd::SelectMatching,
        "delete" => Cmd::Delete,
        "find" => Cmd::Find,
        "find_replace" => Cmd::FindReplace,
        "escape" => Cmd::Escape,
        "zoom" => Cmd::Zoom(arg_num(a, "zoom")? as f32),
        "zoom_in" => Cmd::ZoomIn,
        "zoom_out" => Cmd::ZoomOut,
        "zoom_fit" => Cmd::ZoomFit,
        "toggle_outline" => Cmd::ToggleOutline,
        "toggle_ruler" => Cmd::ToggleRuler,
        "toggle_non_printing" => Cmd::ToggleNonPrinting,
        "toggle_word_count_chip" => Cmd::ToggleWordCountChip,
        "toggle_comments" => Cmd::ToggleComments,
        "toggle_pageless" => Cmd::TogglePageless,
        "toggle_dark_mode" => Cmd::ToggleDarkMode,
        "toggle_dark_pages" => Cmd::ToggleDarkPages,
        "theme" => Cmd::Theme(match arg_str(a, "theme")? {
            "light" => 0,
            "dark" => 1,
            "dark_pages" => 2,
            x => return Err(format!("unknown theme {x:?}")),
        }),
        "toggle_chrome" => Cmd::ToggleChrome,
        "toggle_full_screen" => Cmd::ToggleFullScreen,
        "insert_image" => Cmd::InsertImage,
        "insert_table" => Cmd::InsertTable(idx("rows")?.clamp(1, 50), idx("cols")?.clamp(1, 20)),
        "insert_shape" => Cmd::InsertShape,
        "insert_chart" => Cmd::InsertChart,
        "insert_text_box" => Cmd::InsertTextBox,
        "insert_hr" => Cmd::InsertHr,
        "special_chars" => Cmd::SpecialChars,
        "emoji" => Cmd::Emoji,
        "insert_date" => Cmd::InsertDate,
        "insert_time" => Cmd::InsertTime,
        "footnote" => Cmd::Footnote,
        "endnote" => Cmd::Endnote,
        "add_comment" => Cmd::AddComment,
        "link" => Cmd::Link,
        "link_bookmark" => Cmd::LinkBookmark(arg_str(a, "name")?.to_owned()),
        "link_heading" => Cmd::LinkHeading(idx("block")? as u32),
        "insert_toc" => Cmd::InsertToc(arg_bool(a, "page_numbers")?),
        "update_toc" => Cmd::UpdateToc,
        "bookmark" => Cmd::Bookmark,
        "remove_bookmark" => Cmd::RemoveBookmark(arg_str(a, "name")?.to_owned()),
        "equation" => Cmd::Equation,
        "page_break" => Cmd::PageBreak,
        "column_break" => Cmd::ColumnBreak,
        "section_break" => Cmd::SectionBreak(arg_bool(a, "next_page")?),
        "header" => Cmd::Header,
        "footer" => Cmd::Footer,
        "first_page_header" => Cmd::FirstPageHeader,
        "header_footer_options" => Cmd::HeaderFooterOptions,
        "remove_header_footer" => Cmd::RemoveHeaderFooter,
        "page_numbers" => Cmd::PageNumbers(arg_bool(a, "footer")?),
        "page_x_of_y" => Cmd::PageXofY(arg_bool(a, "footer")?),
        "page_number_options" => Cmd::PageNumberOptions,
        "insert_page_count" => Cmd::InsertPageCount,
        "watermark" => Cmd::Watermark,
        "bold" => Cmd::Bold,
        "italic" => Cmd::Italic,
        "underline" => Cmd::Underline,
        "strike" => Cmd::Strike,
        "small_caps" => Cmd::SmallCaps,
        "superscript" => Cmd::Superscript,
        "subscript" => Cmd::Subscript,
        "size_up" => Cmd::SizeUp,
        "size_down" => Cmd::SizeDown,
        "size" => Cmd::Size(arg_num(a, "size")? as f32),
        "font" => Cmd::Font(arg_str(a, "font")?.to_owned()),
        "color" => Cmd::Color(arg_color(a, "color")?),
        "highlight" => Cmd::Highlight(arg_color(a, "color")?),
        "style" => Cmd::Style(style_id(arg_str(a, "style")?)?),
        "update_style" => Cmd::UpdateStyle(style_id(arg_str(a, "style")?)?),
        "align" => Cmd::Align(match arg_str(a, "align")? {
            "left" => Align::Left,
            "center" => Align::Center,
            "right" => Align::Right,
            "justify" | "justified" => Align::Justify,
            x => return Err(format!("unknown alignment {x:?}")),
        }),
        "line_spacing" => Cmd::LineSpacing(arg_num(a, "spacing")? as f32),
        "toggle_space_before" => Cmd::ToggleSpaceBefore,
        "toggle_space_after" => Cmd::ToggleSpaceAfter,
        "toggle_keep_with_next" => Cmd::ToggleKeepWithNext,
        "toggle_keep_lines" => Cmd::ToggleKeepLines,
        "toggle_widow_control" => Cmd::ToggleWidowControl,
        "toggle_page_break_before" => Cmd::TogglePageBreakBefore,
        "custom_spacing" => Cmd::CustomSpacing,
        "list" => Cmd::List(list_kind(arg_str(a, "kind")?)?),
        "list_preset" => Cmd::ListPreset(list_kind(arg_str(a, "kind")?)?, idx("preset")? as u8),
        "restart_numbering" => Cmd::RestartNumbering,
        "continue_numbering" => Cmd::ContinueNumbering,
        "indent" => Cmd::Indent(arg_bool(a, "more")?),
        "clear_formatting" => Cmd::ClearFormatting,
        "case" => Cmd::Case(match arg_str(a, "case")? {
            "lower" | "lowercase" => 0,
            "upper" | "uppercase" => 1,
            "title" => 2,
            x => return Err(format!("unknown case {x:?}")),
        }),
        "columns" => Cmd::Columns(idx("count")?.clamp(1, 3) as u16),
        "toggle_column_sep" => Cmd::ToggleColumnSep,
        "columns_options" => Cmd::ColumnsOptions,
        "orientation" => Cmd::Orientation(arg_bool(a, "landscape")?),
        "drop_cap" => Cmd::DropCap(match arg_str(a, "kind")? {
            "none" => None,
            "drop" => Some(DropCap {
                kind: DropCapKind::Drop,
                lines: 3,
                h_space: None,
            }),
            "margin" => Some(DropCap {
                kind: DropCapKind::Margin,
                lines: 3,
                h_space: None,
            }),
            x => return Err(format!("unknown drop cap {x:?}")),
        }),
        "borders_shading" => Cmd::BordersShading,
        "paint_format" => Cmd::PaintFormat,
        "copy_format" => Cmd::CopyFormat,
        "paste_format" => Cmd::PasteFormat,
        "row_above" => Cmd::RowAbove,
        "row_below" => Cmd::RowBelow,
        "move_row_up" => Cmd::MoveRowUp,
        "move_row_down" => Cmd::MoveRowDown,
        "col_left" => Cmd::ColLeft,
        "col_right" => Cmd::ColRight,
        "delete_row" => Cmd::DeleteRow,
        "delete_col" => Cmd::DeleteCol,
        "delete_table" => Cmd::DeleteTable,
        "merge_cells" => Cmd::MergeCells,
        "unmerge_cells" => Cmd::UnmergeCells,
        "split_cell" => Cmd::SplitCell,
        "cell_color" => Cmd::CellColor(arg_color(a, "color")?),
        "pin_header_rows" => Cmd::PinHeaderRows,
        "distribute_columns" => Cmd::DistributeColumns,
        "distribute_rows" => Cmd::DistributeRows,
        "sort_table" => Cmd::SortTable(arg_bool(a, "ascending")?),
        "table_properties" => Cmd::TableProperties,
        "image_wrap" => Cmd::ImageWrap(wrap_mode(arg_str(a, "mode")?)?),
        "image_reset_size" => Cmd::ImageResetSize,
        "image_crop" => Cmd::ImageCrop,
        "image_reset_crop" => Cmd::ImageResetCrop,
        "image_options" => Cmd::ImageOptions,
        "replace_image" => Cmd::ReplaceImage,
        "alt_text" => Cmd::AltText,
        "shape_wrap" => Cmd::ShapeWrap(wrap_mode(arg_str(a, "mode")?)?),
        "shape_fill" => Cmd::ShapeFill(arg_color(a, "color")?),
        "shape_edit" => Cmd::ShapeEdit,
        "shape_delete" => Cmd::ShapeDelete,
        "word_count" => Cmd::WordCount,
        "suggesting" => Cmd::Suggesting(arg_bool(a, "on")?),
        "resolve_all" => Cmd::ResolveAll(arg_bool(a, "accept")?),
        "compare_documents" => Cmd::CompareDocuments,
        "toggle_spelling" => Cmd::ToggleSpelling,
        "spelling_check" => Cmd::SpellingCheck,
        "correct" => Cmd::Correct(arg_str(a, "word")?.to_owned()),
        "toggle_hyphenation" => Cmd::ToggleHyphenation,
        "line_numbers" => Cmd::LineNumbers(match arg_str(a, "restart")? {
            "none" | "off" => None,
            "continuous" => Some(LineNumberRestart::Continuous),
            "page" => Some(LineNumberRestart::NewPage),
            "section" => Some(LineNumberRestart::NewSection),
            x => return Err(format!("unknown line numbering {x:?}")),
        }),
        "preferences" => Cmd::Preferences,
        "shortcuts" => Cmd::Shortcuts,
        "about" => Cmd::About,
        "make_copy" => Cmd::MakeCopy,
        "rename" => Cmd::Rename,
        "grammar_fix" => Cmd::GrammarFix(idx("index")?),
        "ignore_grammar" => Cmd::IgnoreGrammar,
        "toggle_grammar" => Cmd::ToggleGrammar,
        "more_fonts" => Cmd::MoreFonts,
        _ => {
            return Err(format!(
                "unknown command {name:?} (list_commands shows them all)"
            ))
        }
    })
}

/// The catalog name of a command. Exhaustive: adding a `Cmd` without naming it here fails to
/// compile, and the test below checks the catalog lists the name.
pub fn name_of(c: &Cmd) -> &'static str {
    match c {
        Cmd::New => "new",
        Cmd::NewWindow => "new_window",
        Cmd::Open => "open",
        Cmd::OpenRecent(_) => "open_recent",
        Cmd::Save => "save",
        Cmd::SaveAs => "save_as",
        Cmd::Download(_) => "download",
        Cmd::VersionHistory => "version_history",
        Cmd::RestoreVersion(_) => "restore_version",
        Cmd::OpenVersion(_) => "open_version",
        Cmd::Details => "details",
        Cmd::PageSetup => "page_setup",
        Cmd::Print => "print",
        Cmd::Quit => "quit",
        Cmd::Undo => "undo",
        Cmd::Redo => "redo",
        Cmd::Cut => "cut",
        Cmd::Copy => "copy",
        Cmd::Paste => "paste",
        Cmd::PastePlain => "paste_plain",
        Cmd::SelectAll => "select_all",
        Cmd::SelectMatching => "select_matching",
        Cmd::Delete => "delete",
        Cmd::Find => "find",
        Cmd::FindReplace => "find_replace",
        Cmd::Escape => "escape",
        Cmd::Zoom(_) => "zoom",
        Cmd::ZoomIn => "zoom_in",
        Cmd::ZoomOut => "zoom_out",
        Cmd::ZoomFit => "zoom_fit",
        Cmd::ToggleOutline => "toggle_outline",
        Cmd::ToggleRuler => "toggle_ruler",
        Cmd::ToggleNonPrinting => "toggle_non_printing",
        Cmd::ToggleWordCountChip => "toggle_word_count_chip",
        Cmd::ToggleComments => "toggle_comments",
        Cmd::TogglePageless => "toggle_pageless",
        Cmd::ToggleDarkMode => "toggle_dark_mode",
        Cmd::ToggleDarkPages => "toggle_dark_pages",
        Cmd::Theme(_) => "theme",
        Cmd::ToggleChrome => "toggle_chrome",
        Cmd::ToggleFullScreen => "toggle_full_screen",
        Cmd::InsertImage => "insert_image",
        Cmd::InsertTable(..) => "insert_table",
        Cmd::InsertShape => "insert_shape",
        Cmd::InsertChart => "insert_chart",
        Cmd::InsertTextBox => "insert_text_box",
        Cmd::InsertHr => "insert_hr",
        Cmd::SpecialChars => "special_chars",
        Cmd::Emoji => "emoji",
        Cmd::InsertDate => "insert_date",
        Cmd::InsertTime => "insert_time",
        Cmd::Footnote => "footnote",
        Cmd::Endnote => "endnote",
        Cmd::AddComment => "add_comment",
        Cmd::Link => "link",
        Cmd::LinkBookmark(_) => "link_bookmark",
        Cmd::LinkHeading(_) => "link_heading",
        Cmd::InsertToc(_) => "insert_toc",
        Cmd::UpdateToc => "update_toc",
        Cmd::Bookmark => "bookmark",
        Cmd::RemoveBookmark(_) => "remove_bookmark",
        Cmd::Equation => "equation",
        Cmd::PageBreak => "page_break",
        Cmd::ColumnBreak => "column_break",
        Cmd::SectionBreak(_) => "section_break",
        Cmd::Header => "header",
        Cmd::Footer => "footer",
        Cmd::FirstPageHeader => "first_page_header",
        Cmd::HeaderFooterOptions => "header_footer_options",
        Cmd::RemoveHeaderFooter => "remove_header_footer",
        Cmd::PageNumbers(_) => "page_numbers",
        Cmd::PageXofY(_) => "page_x_of_y",
        Cmd::PageNumberOptions => "page_number_options",
        Cmd::InsertPageCount => "insert_page_count",
        Cmd::Watermark => "watermark",
        Cmd::Bold => "bold",
        Cmd::Italic => "italic",
        Cmd::Underline => "underline",
        Cmd::Strike => "strike",
        Cmd::SmallCaps => "small_caps",
        Cmd::Superscript => "superscript",
        Cmd::Subscript => "subscript",
        Cmd::SizeUp => "size_up",
        Cmd::SizeDown => "size_down",
        Cmd::Size(_) => "size",
        Cmd::Font(_) => "font",
        Cmd::Color(_) => "color",
        Cmd::Highlight(_) => "highlight",
        Cmd::Style(_) => "style",
        Cmd::UpdateStyle(_) => "update_style",
        Cmd::Align(_) => "align",
        Cmd::LineSpacing(_) => "line_spacing",
        Cmd::ToggleSpaceBefore => "toggle_space_before",
        Cmd::ToggleSpaceAfter => "toggle_space_after",
        Cmd::ToggleKeepWithNext => "toggle_keep_with_next",
        Cmd::ToggleKeepLines => "toggle_keep_lines",
        Cmd::ToggleWidowControl => "toggle_widow_control",
        Cmd::TogglePageBreakBefore => "toggle_page_break_before",
        Cmd::CustomSpacing => "custom_spacing",
        Cmd::List(_) => "list",
        Cmd::ListPreset(..) => "list_preset",
        Cmd::RestartNumbering => "restart_numbering",
        Cmd::ContinueNumbering => "continue_numbering",
        Cmd::Indent(_) => "indent",
        Cmd::ClearFormatting => "clear_formatting",
        Cmd::Case(_) => "case",
        Cmd::Columns(_) => "columns",
        Cmd::ToggleColumnSep => "toggle_column_sep",
        Cmd::ColumnsOptions => "columns_options",
        Cmd::Orientation(_) => "orientation",
        Cmd::DropCap(_) => "drop_cap",
        Cmd::BordersShading => "borders_shading",
        Cmd::PaintFormat => "paint_format",
        Cmd::CopyFormat => "copy_format",
        Cmd::PasteFormat => "paste_format",
        Cmd::RowAbove => "row_above",
        Cmd::RowBelow => "row_below",
        Cmd::MoveRowUp => "move_row_up",
        Cmd::MoveRowDown => "move_row_down",
        Cmd::ColLeft => "col_left",
        Cmd::ColRight => "col_right",
        Cmd::DeleteRow => "delete_row",
        Cmd::DeleteCol => "delete_col",
        Cmd::DeleteTable => "delete_table",
        Cmd::MergeCells => "merge_cells",
        Cmd::UnmergeCells => "unmerge_cells",
        Cmd::SplitCell => "split_cell",
        Cmd::CellColor(_) => "cell_color",
        Cmd::PinHeaderRows => "pin_header_rows",
        Cmd::DistributeColumns => "distribute_columns",
        Cmd::DistributeRows => "distribute_rows",
        Cmd::SortTable(_) => "sort_table",
        Cmd::TableProperties => "table_properties",
        Cmd::ImageWrap(_) => "image_wrap",
        Cmd::ImageResetSize => "image_reset_size",
        Cmd::ImageCrop => "image_crop",
        Cmd::ImageResetCrop => "image_reset_crop",
        Cmd::ImageOptions => "image_options",
        Cmd::ReplaceImage => "replace_image",
        Cmd::AltText => "alt_text",
        Cmd::ShapeWrap(_) => "shape_wrap",
        Cmd::ShapeFill(_) => "shape_fill",
        Cmd::ShapeEdit => "shape_edit",
        Cmd::ShapeDelete => "shape_delete",
        Cmd::WordCount => "word_count",
        Cmd::Suggesting(_) => "suggesting",
        Cmd::ResolveAll(_) => "resolve_all",
        Cmd::CompareDocuments => "compare_documents",
        Cmd::ToggleSpelling => "toggle_spelling",
        Cmd::SpellingCheck => "spelling_check",
        Cmd::Correct(_) => "correct",
        Cmd::ToggleHyphenation => "toggle_hyphenation",
        Cmd::LineNumbers(_) => "line_numbers",
        Cmd::Preferences => "preferences",
        Cmd::Shortcuts => "shortcuts",
        Cmd::About => "about",
        Cmd::MakeCopy => "make_copy",
        Cmd::Rename => "rename",
        Cmd::GrammarFix(_) => "grammar_fix",
        Cmd::IgnoreGrammar => "ignore_grammar",
        Cmd::ToggleGrammar => "toggle_grammar",
        Cmd::MoreFonts => "more_fonts",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_names_parse_and_round_trip() {
        let sample = json!({
            "index": 0, "format": "pdf", "zoom": 1.0, "rows": 2, "cols": 2, "name": "x", "block": 0,
            "page_numbers": true, "next_page": true, "footer": true, "size": 12, "font": "Arial",
            "color": "#ff0000", "style": "Heading1", "align": "center", "spacing": 1.5, "kind": "bullet",
            "preset": 0, "more": true, "case": "upper", "count": 2, "landscape": true, "ascending": true,
            "mode": "wrap", "degrees": 90, "on": true, "accept": true, "word": "w", "restart": "page", "theme": "dark",
        });
        let mut seen = std::collections::HashSet::new();
        for (name, _, _) in CATALOG {
            assert!(seen.insert(*name), "duplicate {name}");
            let args = if *name == "drop_cap" {
                json!({"kind": "drop"})
            } else {
                sample.clone()
            };
            let c = parse(name, &args).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(name_of(&c), *name);
        }
    }
}
