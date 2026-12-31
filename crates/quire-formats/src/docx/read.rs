//! DOCX → model.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

use quire_model::numbering::*;
use quire_model::style::*;
use quire_model::*;

use super::stretch::Stretch;
use super::{Package, Rel, REL_COMMENTS, REL_COMMENTS_EXT, REL_COMMENTS_EXTENSIBLE, REL_COMMENTS_IDS, REL_ENDNOTES, REL_FONT_TABLE, REL_FOOTER, REL_FOOTNOTES, REL_HEADER, REL_HYPERLINK, REL_IMAGE, REL_NUMBERING, REL_SETTINGS, REL_STYLES, REL_THEME, REL_WEB_SETTINGS};
use crate::Error;
use crate::xml::{self, El, Node};

fn ole_print_emf(bytes: &[u8]) -> Option<Arc<[u8]>> {
    use std::io::{Cursor, Read};

    let mut file = cfb::CompoundFile::open(Cursor::new(bytes)).ok()?;
    let stream = file.open_stream("/\u{3}EPRINT").ok()?;
    let mut emf = Vec::new();
    stream.take(bytes.len() as u64).read_to_end(&mut emf).ok()?;
    if emf.len() < 88 || emf.get(40..44)? != b" EMF" || !crate::metafile::is_metafile(&emf)
        || u32::from_le_bytes(emf[48..52].try_into().ok()?) as usize != emf.len()
    {
        return None;
    }
    Some(emf.into())
}

pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    read_parts(crate::lazy_zip_parts(bytes)?, None)
}

/// Reads a package, with the fonts and colours of `theme` instead of its own.
pub(super) fn read_parts(parts: Vec<(String, quire_model::Blob)>, theme: Option<&Theme>) -> Result<Document, Error> {
    let pkg = Package::new(parts);
    let main = pkg.main_document().ok_or_else(|| Error::Format("no word document in package".into()))?;
    let rels = pkg.rels_of(&main);
    let mut r = Reader { pkg: &pkg, stretch: Stretch::new(), seams: Seams::default(), rels: rels.clone(), part: main.clone(), media: Vec::new(), hf: Vec::new(), hf_parts: HashMap::new(), theme: Theme::default(), color_names: None, fill_styles: None, line_styles: None, effect_styles: None, chart_line: None, word_2007: false, cur_rev: None, in_note: None, next_wrap_id: 1, legacy: false, turns: false, pending_break: None, enclosing: None, pending_markers: Vec::new(), split_refs: Vec::new(), field_sources: Vec::new(), finished: None, extents: Extents::default(), custom_marks: Vec::new(), vml_types: HashMap::new(), shape_fonts: Vec::new(), style_names: Default::default() };

    r.word_2007 = pkg.xml("docProps/app.xml").and_then(|x| x.child("AppVersion").map(El::text)).is_some_and(|v| v.starts_with("12."));
    let mut doc = Document::default();
    // Theme first: fonts and colours resolve through it. Without a theme part Word's own theme
    // applies, whose fonts are Aptos Display and Aptos.
    const WORDS_OWN: [u32; 12] = [0, 0xFFFFFF, 0x0E2841, 0xE8E8E8, 0x156082, 0xE97132, 0x196B24, 0x0F9ED5, 0xA02B93, 0x4EA72E, 0x467886, 0x96607D];
    let settings_xml = r.target_of_type(REL_SETTINGS).and_then(|t| pkg.xml(&t));
    r.color_names = settings_xml.as_ref().and_then(|s| s.child("w:clrSchemeMapping")).cloned();
    r.theme.colors = WORDS_OWN.map(Rgb);
    r.theme.major_latin = "Aptos Display".into();
    r.theme.minor_latin = "Aptos".into();
    if let Some(t) = r.target_of_type(REL_THEME)
        && let Some(x) = pkg.xml(&t)
    {
        let langs = settings_xml.as_ref().and_then(|s| s.child("w:themeFontLang"));
        r.theme = read_theme(&x, langs.and_then(|l| l.attr("w:bidi")), langs.and_then(|l| l.attr("w:eastAsia")));
        r.fill_styles = x.find("a:fillStyleLst").cloned();
        r.line_styles = x.find("a:lnStyleLst").cloned();
        r.effect_styles = x.find("a:effectStyleLst").cloned();
        // Office 2007's line style shades the grey that charts give it (measured in Word).
        if let Some(l) = x.find("a:lnStyleLst").and_then(|l| l.child("a:ln")) {
            let color = if l.find("a:shade").is_some() { 0x868686FF } else { 0x000000FF };
            r.chart_line = Some((color, l.int("w").map_or(0.5, |w| w as f32 / 12_700.0)));
        }
    }
    if let Some(t) = theme {
        r.theme = t.clone();
    }
    doc.theme = Arc::new(r.theme.clone());
    if let Some(t) = r.target_of_type(REL_STYLES)
        && let Some(x) = pkg.xml(&t)
    {
        let mut styles = r.read_styles(&x);
        // Styles kept up to date with those of the template (`w:linkStyles`) that aren't from
        // another one get those of Word's own.
        if settings_xml.as_ref().is_some_and(|s| s.child("w:linkStyles").is_some_and(|e| e.on()) && s.child("w:attachedTemplate").is_none()) {
            styles = word_template_styles(styles, &r.theme);
        }
        r.style_names = styles.styles.iter().flat_map(|s| [s.name.to_lowercase(), s.id.to_lowercase()]).collect();
        doc.styles = Arc::new(styles);
    } else {
        doc.styles = Arc::new(StyleSheet::new(word_default_chars(&r.theme), word_default_para(), Vec::new()));
    }
    if let Some(t) = r.target_of_type(REL_NUMBERING)
        && let Some(x) = pkg.xml(&t)
    {
        doc.numbering = Arc::new(r.with_part(&t, |r| r.read_numbering(&x)));
    }
    levels_to_one_style(Arc::make_mut(&mut doc.styles), &doc.numbering);
    let mut settings = Settings { default_tab: 720, compat_mode: 15, no_compat_mode: true, no_ligatures: true, ..Default::default() };
    // Word only shows the page colour with `w:displayBackgroundShape`.
    let mut display_background = false;
    if let Some(x) = &settings_xml {
        display_background = x.child("w:displayBackgroundShape").is_some_and(|e| e.on());
        if let Some(e) = x.child("w:defaultTabStop") {
            // Word keeps this in 16 bits: 65536 means 0, tabs with no width (measured in Word).
            settings.default_tab = e.int("w:val").map_or(720, |v| v as u16 as i32);
        }
        settings.compress_punctuation = x.child("w:characterSpacingControl").and_then(|e| e.val()).is_some_and(|v| v.starts_with("compress"));
        settings.no_punctuation_kerning = x.child("w:noPunctuationKerning").is_some_and(|e| e.on());
        settings.even_and_odd_headers = x.child("w:evenAndOddHeaders").is_some_and(|e| e.on());
        settings.mirror_margins = x.child("w:mirrorMargins").is_some_and(|e| e.on());
        settings.gutter_at_top = x.child("w:gutterAtTop").is_some_and(|e| e.on());
        settings.auto_hyphenation = x.child("w:autoHyphenation").is_some_and(|e| e.on());
        settings.hyphenation_zone = x.child("w:hyphenationZone").and_then(|e| e.int("w:val")).map(|v| v.max(0) as i32);
        settings.consecutive_hyphen_limit = x.child("w:consecutiveHyphenLimit").and_then(|e| e.int("w:val")).unwrap_or(0).clamp(0, 255) as u16;
        settings.do_not_hyphenate_caps = x.child("w:doNotHyphenateCaps").is_some_and(|e| e.on());
        if let Some(fp) = x.child("w:footnotePr") {
            settings.footnote_fmt = fp.child("w:numFmt").and_then(|e| e.val()).map(NumFormat::parse);
            if let Some(st) = fp.child("w:numStart").and_then(|e| e.int("w:val")) {
                settings.footnote_start = st.max(1) as u32;
            }
            if let Some(r) = fp.child("w:numRestart").and_then(|e| e.val()) {
                settings.footnote_restart = parse_note_restart(r);
            }
        }
        if let Some(ep) = x.child("w:endnotePr") {
            settings.endnotes_at_section_end = ep.child("w:pos").and_then(|p| p.val()) == Some("sectEnd");
            settings.endnote_fmt = ep.child("w:numFmt").and_then(|e| e.val()).map(NumFormat::parse);
            if let Some(st) = ep.child("w:numStart").and_then(|e| e.int("w:val")) {
                settings.endnote_start = st.max(1) as u32;
            }
            if let Some(r) = ep.child("w:numRestart").and_then(|e| e.val()) {
                settings.endnote_restart = parse_note_restart(r);
            }
        }
        // (Some files carry more than one w:compat; Word reads them all.)
        for c in x.children_named("w:compat") {
            settings.suppress_top_spacing |= c.child("w:suppressTopSpacing").is_some_and(|e| e.on());
            settings.suppress_top_spacing_wp |= c.child("w:suppressTopSpacingWP").is_some_and(|e| e.on());
            settings.no_leading |= c.child("w:noLeading").is_some_and(|e| e.on());
            settings.do_not_expand_shift_return |= c.child("w:doNotExpandShiftReturn").is_some_and(|e| e.on());
            settings.do_not_use_html_auto_spacing |= c.child("w:doNotUseHTMLParagraphAutoSpacing").is_some_and(|e| e.on());
            settings.split_pg_break_and_para_mark |= c.child("w:splitPgBreakAndParaMark").is_some_and(|e| e.on());
            settings.dont_align_cell_with_float |= c.child("w:doNotVertAlignCellWithSp").is_some_and(|e| e.on());
            settings.space_same_style_in_table |= c.child("w:allowSpaceOfSameStyleInTable").is_some_and(|e| e.on());
            settings.no_indent_number_tab |= c.child("w:doNotUseIndentAsNumberingTabStop").is_some_and(|e| e.on());
            settings.dont_break_wrapped_tables |= c.child("w:doNotBreakWrappedTables").is_some_and(|e| e.on());
            settings.balance_double_byte |= c.child("w:balanceSingleByteDoubleByteWidth").is_some_and(|e| e.on());
            settings.grid_in_tables |= c.child("w:adjustLineHeightInTable").is_some_and(|e| e.on());
            settings.ul_trail_space |= c.child("w:ulTrailSpace").is_some_and(|e| e.on());
            settings.suppress_sp_bf_after_pg_brk |= c.child("w:suppressSpBfAfterPgBrk").is_some_and(|e| e.on());
            settings.use_single_border_for_contiguous_cells |= c.child("w:useSingleBorderforContiguousCells").is_some_and(|e| e.on());
            settings.footnote_layout_like_ww8 |= c.child("w:footnoteLayoutLikeWW8").is_some_and(|e| e.on());
            settings.tab_over_margin |= c.child("w:tabOverMargin").is_some_and(|e| e.on());
            let (mut override_table, mut open_type) = (None, None);
            for s in c.children_named("w:compatSetting") {
                match s.attr("w:name") {
                    Some("overrideTableStyleFontSizeAndJustification") => override_table = Some(s.on()),
                    Some("enableOpenTypeFeatures") => open_type = Some(s.on()),
                    Some("compatibilityMode") => {
                        settings.compat_mode = s.int("w:val").unwrap_or(15) as u8;
                        settings.no_compat_mode = false;
                    }
                    Some("allowHyphenationAtTrackBottom") => settings.allow_hyphenation_at_track_bottom = s.int("w:val").unwrap_or(0) != 0,
                    Some("useWord2013TrackBottomHyphenation") => settings.reflow_track_bottom_word = !s.on(),
                    _ => {}
                }
            }
            settings.override_table_style_font_size_and_justification =
                override_table.unwrap_or(!settings.no_compat_mode && settings.compat_mode >= 15);
            settings.no_ligatures = !open_type.unwrap_or(!settings.no_compat_mode && settings.compat_mode >= 15);
        }
    }
    r.legacy = settings.no_compat_mode || settings.compat_mode < 15;
    r.turns = !settings.no_compat_mode && settings.compat_mode != 12;
    let raw_doc = pkg
        .raw(&main)
        .ok_or_else(|| Error::Format("unreadable document.xml".into()))?;
    let mut blocks = Vec::new();
    let mut fields = FieldState { body: true, ..Default::default() };
    let mut final_sect: Option<Section> = None;
    let mut background_rid = None;
    let mut background_gradient = None;
    let saw_body = crate::xml::stream_document_body(
        raw_doc,
        |bg| {
            if let Some(c) = bg.attr("w:color").and_then(hex_or_name) {
                settings.background = Some(c);
                let theme: String = bg.attrs.iter().filter(|(k, _)| k.starts_with("w:theme")).map(|(k, v)| format!(" {k}=\"{}\"", xml::escape(v))).collect();
                settings.background_theme = (!theme.is_empty()).then(|| theme.into());
                settings.hide_background = !display_background;
                if let Some(vml) = bg.child("v:background") {
                    settings.background_vml = Some(vml.to_xml().into());
                    if let Some(fill) = vml.child("v:fill")
                        && fill.attr("type") == Some("frame")
                    {
                        background_rid = fill.attr("r:id").map(str::to_owned);
                    }
                    if display_background {
                        background_gradient = super::background::gradient_tile(vml, c.0);
                    }
                }
            }
        },
        |el| {
            if el.name == "w:sectPr" {
                if final_sect.is_none() {
                    final_sect = Some(r.read_section(&el));
                }
            } else {
                r.stretch.pass(&el, &r.rels);
                r.read_block_el(&el, &mut blocks, &mut fields, true);
            }
        },
    )
    .map_err(|_| Error::Format("unreadable document.xml".into()))?;
    if !saw_body {
        return Err(Error::Format("no body".into()));
    }
    if let Some(rid) = background_rid
        && let Some(name) = r.media_for(&rid)
        && let Some(media) = r.media.iter().find(|m| m.name == name)
        && let Some((w, h)) = crate::metafile::raster_size(&media.data)
    {
        // Word prints VML frame backgrounds at 600 pixels/inch, regardless of embedded DPI.
        settings.background_tile = Some((name, w as f32 * 0.12, h as f32 * 0.12));
    }
    if let Some((png, w, h)) = background_gradient {
        let name: Arc<str> = super::background::TILE.into();
        r.media.push(Media { name: name.clone(), mime: "image/png".into(), data: png.into() });
        settings.background_tile = Some((name, w, h));
    }
    if let Some(x) = r.target_of_type(REL_WEB_SETTINGS).and_then(|t| pkg.xml(&t)) {
        let mut divs = Vec::new();
        r.read_divs(x.child("w:divs"), None, &mut divs);
        settings.divs = divs.into();
    }
    doc.settings = Arc::new(settings);
    if let Some(sp) = final_sect {
        doc.final_section = Arc::new(sp);
    }
    flush_unclosed_field(&mut fields, &mut blocks);
    r.end_markers(&mut blocks);
    if !r.split_refs.is_empty() {
        let whole = |i: &str| {
            let mut words = i.split_whitespace();
            words.next().is_some_and(|c| c.eq_ignore_ascii_case("PAGEREF")) || words.next().is_some_and(|b| !bookmark_spans(&blocks, b.trim_matches('"')))
        };
        let joined: Vec<_> = r.split_refs.iter().map(|f| whole(&f.0).then(|| f.clone())).collect();
        join_split_refs(&mut blocks, &joined);
    }
    resolve_rel_sizes(&mut blocks, &mut r.hf, &doc.final_section, &doc.settings);
    if blocks.is_empty() {
        blocks.push(Block::para(Paragraph::default()));
    }
    merge_word_drop_caps(&mut blocks);
    doc.body = blocks;
    for (kind, id_type) in [(REL_FOOTNOTES, true), (REL_ENDNOTES, false)] {
        if let Some(t) = r.target_of_type(kind)
            && let Some(x) = pkg.xml(&t)
        {
            let notes = r.with_part(&t, |r| r.read_notes(&x));
            let seps = if id_type {
                doc.footnotes = Arc::new(notes);
                Arc::make_mut(&mut doc.footnote_separators)
            } else {
                doc.endnotes = Arc::new(notes);
                Arc::make_mut(&mut doc.endnote_separators)
            };
            // Word ignores a separator the settings part does not list, using its built-in
            // default in the document font (measured in Word).
            let pr = if id_type { "w:footnotePr" } else { "w:endnotePr" };
            let child = if id_type { "w:footnote" } else { "w:endnote" };
            let listed = |id: i64| settings_xml.as_ref().and_then(|s| s.child(pr)).is_some_and(|p| p.elements().any(|l| l.local() == child.trim_start_matches("w:") && l.int("w:id") == Some(id)));
            for (i, ty) in ["separator", "continuationSeparator"].into_iter().enumerate() {
                if let Some(n) = x.elements().find(|n| n.attr("w:type") == Some(ty))
                    && n.int("w:id").is_some_and(listed)
                {
                    let mut blocks = Vec::new();
                    r.with_part(&t, |r| r.read_blocks(n, &mut blocks, &mut FieldState::default(), false));
                    seps[i] = blocks;
                }
            }
            // The notice counts when the settings list it (measured in Word).
            let listed = |n: &&El| settings_xml.as_ref().and_then(|s| s.child("w:footnotePr")).is_some_and(|p| p.elements().any(|l| l.int("w:id") == n.int("w:id")));
            if let Some(n) = x.elements().find(|n| n.attr("w:type") == Some("continuationNotice")).filter(|_| id_type).filter(listed) {
                let mut blocks = Vec::new();
                r.with_part(&t, |r| r.read_blocks(n, &mut blocks, &mut FieldState::default(), false));
                doc.footnote_notice = Arc::new(blocks);
            }
        }
    }
    if let Some(t) = r.target_of_type(REL_COMMENTS)
        && let Some(x) = pkg.xml(&t)
    {
        let mut comments = r.with_part(&t, |r| r.read_comments(&x));
        // Threads and resolved state live in commentsExtended, keyed by paragraph ids.
        if let Some(t) = r.target_of_type(REL_COMMENTS_EXT)
            && let Some(x) = pkg.xml(&t)
        {
            let by_para: std::collections::HashMap<u32, u32> = comments.iter().filter_map(|c| c.para_id.map(|p| (p, c.id))).collect();
            for e in x.elements().filter(|e| e.local() == "commentEx") {
                let id = |n: &str| e.attr(n).and_then(|v| u32::from_str_radix(v, 16).ok());
                let Some(cid) = id("w15:paraId").and_then(|p| by_para.get(&p).copied()) else { continue };
                let parent = id("w15:paraIdParent").and_then(|p| by_para.get(&p).copied());
                let done = matches!(e.attr("w15:done"), Some("1" | "true"));
                if let Some(c) = comments.iter_mut().find(|c| c.id == cid) {
                    c.done = done;
                    c.parent = parent;
                }
            }
        }
        // Modern Word 2019+/365 comment durable IDs and UTC dates (`commentsIds.xml`, `commentsExtensible.xml`).
        if let Some(t) = r.target_of_type(REL_COMMENTS_IDS)
            && let Some(x) = pkg.xml(&t)
        {
            let by_para: std::collections::HashMap<u32, usize> = comments
                .iter()
                .enumerate()
                .filter_map(|(i, c)| c.para_id.map(|p| (p, i)))
                .collect();
            for e in x.elements().filter(|e| e.local() == "commentId") {
                let hex = |n: &str| {
                    e.attr(n)
                        .or_else(|| e.attrs.iter().find(|(k, _)| k.rsplit(':').next() == Some(n)).map(|(_, v)| v.as_str()))
                        .and_then(|v| u32::from_str_radix(v, 16).ok())
                };
                if let (Some(pid), Some(did)) = (hex("paraId"), hex("durableId"))
                    && let Some(&idx) = by_para.get(&pid)
                {
                    comments[idx].durable_id = Some(did);
                }
            }
        }
        if let Some(t) = r.target_of_type(REL_COMMENTS_EXTENSIBLE)
            && let Some(x) = pkg.xml(&t)
        {
            let by_durable: std::collections::HashMap<u32, usize> = comments
                .iter()
                .enumerate()
                .filter_map(|(i, c)| c.durable_id.map(|d| (d, i)))
                .collect();
            for e in x.elements().filter(|e| e.local() == "commentExtensible") {
                let did = e
                    .attrs
                    .iter()
                    .find(|(k, _)| k.rsplit(':').next() == Some("durableId"))
                    .and_then(|(_, v)| u32::from_str_radix(v, 16).ok());
                let date_utc = e
                    .attrs
                    .iter()
                    .find(|(k, _)| k.rsplit(':').next() == Some("dateUtc"))
                    .map(|(_, v)| v.as_str());
                if let (Some(did), Some(du)) = (did, date_utc)
                    && let Some(&idx) = by_durable.get(&did)
                {
                    comments[idx].date_utc = Some(du.into());
                }
            }
        }
        doc.comments = Arc::new(comments);
    }
    doc.header_footers = Arc::new(std::mem::take(&mut r.hf));
    doc.media = Arc::new(std::mem::take(&mut r.media));
    if let Some(ft_path) = r.target_of_type(REL_FONT_TABLE)
        && let Some(ft) = pkg.xml(&ft_path)
    {
        let alts: Vec<(Arc<str>, Arc<str>)> = ft
            .children_named("w:font")
            .filter_map(|f| Some((f.attr("w:name")?.into(), f.child("w:altName")?.attr("w:val").filter(|v| !v.trim().is_empty())?.into())))
            .collect();
        if !alts.is_empty() {
            doc.font_alts = Arc::new(alts);
        }
        let listed = |f: &El| {
            let charset = f.child("w:charset").and_then(|c| c.val()).and_then(|v| u8::from_str_radix(v, 16).ok()).unwrap_or(0);
            Some(ListedFont { name: f.attr("w:name")?.into(), roman: f.child("w:family").and_then(|x| x.val()) == Some("roman"), charset })
        };
        doc.listed_fonts = Arc::new(ft.children_named("w:font").filter_map(listed).collect());
        let signed = |f: &El| {
            let sig = f.child("w:sig")?;
            let bits = |name: &str| sig.attr(name).and_then(|v| u32::from_str_radix(v, 16).ok()).unwrap_or(0);
            let ranges = ["w:usb3", "w:usb2", "w:usb1", "w:usb0"].iter().fold(0, |all, name| all << 32 | bits(name) as u128);
            Some((f.attr("w:name")?.into(), FontSignature { ranges, pages: bits("w:csb0") }))
        };
        doc.font_signatures = Arc::new(ft.children_named("w:font").filter_map(signed).collect());
        let fonts = read_embedded_fonts(&pkg, &ft_path, &ft);
        if !fonts.is_empty() {
            doc.embedded_fonts = Arc::new(fonts);
        }
    }
    r.shape_fonts.retain(|f| !doc.listed_fonts.iter().any(|l| l.name.eq_ignore_ascii_case(&f.name)));
    if !r.shape_fonts.is_empty() {
        Arc::make_mut(&mut doc.listed_fonts).append(&mut r.shape_fonts);
    }
    doc.title = pkg.xml("docProps/core.xml").and_then(|c| c.child("dc:title").map(|t| t.text())).filter(|t| !t.trim().is_empty()).map(Into::into);
    let mut hf_paths: Vec<Arc<str>> = vec!["".into(); r.hf_parts.len()];
    for (path, &idx) in &r.hf_parts {
        hf_paths[idx as usize] = path.as_str().into();
    }
    let raw_doc = pkg.raw(&main).map(|b| &b[..]).unwrap_or(&[]);
    let has_bytes = |needle: &[u8]| raw_doc.windows(needle.len()).any(|w| w == needle);
    let had_tracked_changes = has_bytes(b"<w:ins ") || has_bytes(b"<w:del ") || has_bytes(b"<w:moveFrom ") || has_bytes(b"<w:rPrChange ") || has_bytes(b"<w:pPrChange ");
    let mut preserved = Preserved {
        format: SourceFormat::Docx,
        had_tracked_changes,
        document_root: Some(root_start_tag(raw_doc).into()),
        hf_paths,
        original_header_footers: doc.header_footers.clone(),
        document_part_ids: rels.into_iter()
            .filter(|r| !r.external && super::REGENERATED.contains(&r.ty.as_str()))
            .map(|r| (r.ty, r.target, r.id)).collect(),
        ..Default::default()
    };
    if let Some(t) = r.target_of_type(REL_STYLES)
        && let Some(x) = pkg.xml(&t)
        && let Some(ls) = x.child("w:latentStyles")
    {
        preserved.latent_styles = Some(ls.to_xml().into());
    }
    preserved.field_sources = std::mem::take(&mut r.field_sources);
    preserved.field_sources.sort_unstable_by_key(|f| f.instr.as_ptr());
    drop(r);
    preserved.parts = pkg.into_preserved();
    doc.preserved = Arc::new(preserved);
    doc.styles_changed();
    Ok(doc)
}

/// Merges Word's canonical 2-paragraph drop cap (`<w:p>` with 1-char `w:framePr w:dropCap`
/// immediately followed by a body `<w:p>`) into a single Quire paragraph with `props.drop_cap`.
/// Only a cap as Quire writes it is merged: one with formatting of its own (as Word makes them),
/// or of several characters, stays the text frame it is, its `<w:framePr>` kept verbatim in
/// `props.extra`.
fn merge_word_drop_caps(blocks: &mut Vec<Block>) {
    let mut i = 0;
    while i < blocks.len() {
        let can_merge = if i + 1 < blocks.len() {
            match (&blocks[i], &blocks[i + 1]) {
                (Block::Para(p1), Block::Para(p2)) => {
                    p1.props.drop_cap.is_some()
                        && p1.text.chars().count() == 1
                        && p1.objects.is_empty()
                        && p1.section.is_none()
                        && p2.props.drop_cap.is_none()
                        && p1.props == ParaProps { style: p2.props.style.clone(), drop_cap: p1.props.drop_cap, extra: p1.props.extra.clone(), ..Default::default() }
                        && p1.props.drop_cap.is_some_and(|dc| p1.props.extra.as_deref() == Some(&super::write::drop_cap_frame(dc)))
                }
                _ => false,
            }
        } else {
            false
        };
        if can_merge {
            let cap_block = blocks.remove(i);
            if let (Block::Para(p1), Block::Para(p2)) = (cap_block, &mut blocks[i]) {
                let p2_mut = Arc::make_mut(p2);
                let ch_props = p1.props_at(p1.len());
                p2_mut.insert_str(0, &p1.text, &ch_props);
                p2_mut.props.drop_cap = p1.props.drop_cap;
                p2_mut.normalize_runs();
                p2_mut.touch();
            }
        } else if let Block::Para(p) = &mut blocks[i]
            && p.props.drop_cap.is_some()
            && p.props.extra.as_deref().is_some_and(|x| x.contains("w:framePr"))
        {
            Arc::make_mut(p).props.drop_cap = None;
        }
        i += 1;
    }
}


/// Reads embedded fonts from `word/fontTable.xml`, deobfuscating OOXML `.odttf` blobs
/// (ECMA-376 §17.8.1: XOR first 32 bytes with the reversed 16-byte GUID from `w:fontKey`).
fn read_embedded_fonts(pkg: &Package, ft_path: &str, ft: &El) -> Vec<EmbeddedFont> {
    let rels = pkg.rels_of(ft_path);
    let mut out = Vec::new();
    for font in ft.children_named("w:font") {
        let Some(name) = font.attr("w:name") else { continue };
        for tag in ["w:embedRegular", "w:embedBold", "w:embedItalic", "w:embedBoldItalic"] {
            let Some(em) = font.child(tag) else { continue };
            let Some(rid) = em.attr("r:id") else { continue };
            let Some(rel) = rels.iter().find(|r| r.id == rid && !r.external) else { continue };
            let path = pkg.resolve(ft_path, &rel.target);
            let Some(raw) = pkg.raw(&path) else { continue };
            if let Some(bytes) = deobfuscate_font(raw, em.attr("w:fontKey")).and_then(crate::sfnt::usable) {
                out.push(EmbeddedFont { family: name.into(), data: Arc::from(bytes) });
            }
        }
    }
    out
}

fn is_sfnt(b: &[u8]) -> bool {
    b.len() >= 12 && matches!(&b[..4], [0, 1, 0, 0] | b"OTTO" | b"true" | b"ttcf")
}

fn parse_guid_key(s: &str) -> Option<[u8; 16]> {
    let hex: Vec<u8> = s.bytes().filter(|b| b.is_ascii_hexdigit()).collect();
    if hex.len() != 32 {
        return None;
    }
    let mut key = [0u8; 16];
    for i in 0..16 {
        let pair = std::str::from_utf8(&hex[i * 2..i * 2 + 2]).ok()?;
        key[i] = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(key)
}

fn deobfuscate_font(raw: &[u8], font_key: Option<&str>) -> Option<Vec<u8>> {
    if is_sfnt(raw) {
        return Some(raw.to_vec());
    }
    let key = font_key.and_then(parse_guid_key)?;
    if raw.len() < 32 {
        return None;
    }
    let mut out = raw.to_vec();
    for i in 0..32 {
        out[i] ^= key[15 - (i % 16)];
    }
    is_sfnt(&out).then_some(out)
}

/// The start tag of the root element (with its namespace declarations), for writing back.
fn root_start_tag(bytes: &[u8]) -> String {
    let head = &bytes[..bytes.len().min(8192)];
    let s = String::from_utf8_lossy(head);
    let Some(start) = s.find("<w:document").or_else(|| s.find(":document ")).or_else(|| s.find("<document")) else {
        return String::new();
    };
    let start = s[..start + 1].rfind('<').unwrap_or(start);
    match s[start..].find('>') {
        Some(end) => s[start..start + end + 1].to_string(),
        None => String::new(),
    }
}

/// The ISO 15924 code of the script a complex-script language is written in, as theme fonts name it.
fn complex_script_of(lang: &str) -> &'static str {
    match lang.split('-').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "ar" | "fa" | "ur" | "ps" | "sd" | "ku" | "prs" => "Arab",
        "he" | "yi" => "Hebr",
        "th" => "Thai",
        "hi" | "mr" | "ne" | "sa" | "kok" => "Deva",
        "bn" | "as" => "Beng",
        "gu" => "Gujr",
        "pa" => "Guru",
        "ta" => "Taml",
        "te" => "Telu",
        "kn" => "Knda",
        "ml" => "Mlym",
        "or" => "Orya",
        "km" => "Khmr",
        "lo" => "Laoo",
        _ => "",
    }
}

/// The script an East Asian language is written in, as theme fonts name it, and Word's own major
/// and minor fonts for it.
fn east_asian_script_of(lang: &str) -> Option<(&'static str, [&'static str; 2])> {
    let lang = lang.to_ascii_lowercase();
    let (lang, region) = lang.split_once('-').unwrap_or((&lang, ""));
    Some(match (lang, region) {
        ("ja", _) => ("Jpan", ["MS Gothic", "MS Mincho"]),
        ("ko", _) => ("Hang", ["Dotum", "Batang"]),
        ("zh", "tw" | "hk" | "mo" | "hant") => ("Hant", ["MingLiU", "PMingLiU"]),
        ("zh", _) => ("Hans", ["SimHei", "SimSun"]),
        _ => return None,
    })
}

/// `cs_lang` is the document's complex-script language (`w:themeFontLang w:bidi`): a theme that
/// names no font for complex scripts has one for its script, and Times New Roman for an unknown
/// one. The East Asian font is the theme's for the script of `ea_lang` (`w:eastAsia`), or else the
/// one it names for all, or Word's own; in any other language it's MS Mincho (measured in Word).
fn read_theme(x: &El, cs_lang: Option<&str>, ea_lang: Option<&str>) -> Theme {
    let mut t = Theme::default();
    if let Some(fs) = x.find("a:fontScheme") {
        let pick = |name: &str, script: &str| -> Option<Arc<str>> {
            let f = fs.child(name)?.child(script)?;
            f.attr("typeface").map(Into::into)
        };
        if let Some(v) = pick("a:majorFont", "a:latin") {
            t.major_latin = v;
        }
        if let Some(v) = pick("a:minorFont", "a:latin") {
            t.minor_latin = v;
        }
        let east = |name: &str, own: usize| -> Arc<str> {
            let Some((script, fonts)) = ea_lang.and_then(east_asian_script_of) else { return "MS Mincho".into() };
            let listed = fs.child(name).and_then(|f| f.children_named("a:font").find(|f| f.attr("script") == Some(script))).and_then(|f| f.attr("typeface"));
            let listed = listed.filter(|v| !v.is_empty()).map(Into::into);
            listed.or_else(|| pick(name, "a:ea").filter(|v| !v.is_empty())).unwrap_or_else(|| fonts[own].into())
        };
        t.major_ea = east("a:majorFont", 0);
        t.minor_ea = east("a:minorFont", 1);
        let complex = |name: &str, latin: &Arc<str>| -> Arc<str> {
            if let Some(v) = pick(name, "a:cs").filter(|v| !v.is_empty()) {
                return v;
            }
            if cs_lang == Some("") {
                return latin.clone();
            }
            let script = complex_script_of(cs_lang.unwrap_or(""));
            let font = fs.child(name).and_then(|f| f.children_named("a:font").find(|f| !script.is_empty() && f.attr("script") == Some(script)));
            font.and_then(|f| f.attr("typeface")).unwrap_or("Times New Roman").into()
        };
        t.major_cs = complex("a:majorFont", &t.major_latin);
        t.minor_cs = complex("a:minorFont", &t.minor_latin);
    }
    if let Some(cs) = x.find("a:clrScheme") {
        let names = ["a:dk1", "a:lt1", "a:dk2", "a:lt2", "a:accent1", "a:accent2", "a:accent3", "a:accent4", "a:accent5", "a:accent6", "a:hlink", "a:folHlink"];
        for (i, n) in names.iter().enumerate() {
            if let Some(c) = cs.child(n) {
                let v = c.child("a:srgbClr").and_then(|e| e.attr("val")).or_else(|| c.child("a:sysClr").and_then(|e| e.attr("lastClr")));
                if let Some(rgb) = v.and_then(hex_or_name) {
                    t.colors[i] = rgb;
                }
            }
        }
    }
    t
}

#[derive(Default)]
struct FieldState {
    /// A legacy form field's `w:ffData`, from its `begin` character.
    form: Option<Arc<str>>,
    /// The runs of the instruction as written, unless something else is in the first, or a part is
    /// that names others.
    source: Option<String>,
    /// Its instruction has fields inside.
    composed: bool,
    /// Its start and end are markers in the text, where it began and which marker of its paragraph it is.
    marked: bool,
    /// The tracked change its start is in.
    rev: Option<Arc<Revision>>,
    start: (u32, usize, usize),
    /// Inside a complex field: collecting instruction text.
    in_instr: bool,
    instr: String,
    /// The instruction of an `EQ` field, with its formatting.
    eq: Option<Paragraph>,
    /// Collecting the result.
    in_result: bool,
    toc_result: bool,
    locked: bool,
    result: String,
    result_props: Option<Arc<CharProps>>,
    /// The formatting of the instruction's first character that isn't a space.
    instr_props: Option<Arc<CharProps>>,
    /// A button's display text can have its own formatting, including vanish.
    button_props: Option<Arc<CharProps>>,
    /// The formatting of the `separate` mark.
    separate_props: Option<Arc<CharProps>>,
    depth: u32,
    /// The field began in an earlier paragraph: its result flows as plain text.
    spans_paragraphs: bool,
    /// A `REF` or `PAGEREF` whose result runs over paragraphs: its number in [`SPLIT_REF`] markers.
    split_ref: Option<u32>,
    link: Option<Link>,
    /// The top-level block the paragraph being read will occupy.
    block: Option<usize>,
    /// Where the open field began: top-level block, offset in its paragraph, run props.
    begin: Option<(usize, usize, Arc<CharProps>)>,
    /// Reading the document's body, not a header, note or text box.
    body: bool,
    /// Serial number of the paragraph being read (nested fields must end where they began).
    para: u32,
    /// Fields nested inside this one (a TOC's `PAGEREF`s), innermost last.
    nested: Vec<NestedField>,
    /// The element its first run is in, by address, and which of the nodes there that is.
    began: Option<(usize, usize)>,
}

/// A field just read into a field object.
struct Finished {
    start: (u32, usize, usize),
    para: u32,
    began: (usize, usize),
    /// None if the reader has it already.
    source: Option<FieldSource>,
}

/// Whether Quire shows something of its own for this field, or nothing, whatever result was saved.
fn is_worked_out(instr: &str) -> bool {
    let cmd = instr.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
    let cmds = "PAGE NUMPAGES SECTION SECTIONPAGES PAGEREF STYLEREF SEQ FORMCHECKBOX FORMDROPDOWN MACROBUTTON GOTOBUTTON SET ASK TC XE TA RD PRIVATE PRINT";
    cmds.split(' ').any(|c| c == cmd) || EqField::is_one(instr)
}

/// Whether Word refreshes this field when it prints. Quire does some of them.
fn is_refreshed(instr: &str) -> bool {
    instr.split_whitespace().next().is_some_and(|c| ["REF", "NOTEREF", "DATE", "TIME", "IF"].iter().any(|r| c.eq_ignore_ascii_case(r)))
}

/// Whether the result of the field that `nodes` are is more than a run of text. `in_result` says that
/// they're only its result.
fn is_rich<'a>(nodes: impl Iterator<Item = &'a El>, mut in_result: bool) -> bool {
    let (mut runs, mut begun) = (0, in_result);
    let mut look = None;
    for e in nodes {
        if e.name == "w:proofErr" {
            continue;
        }
        if e.name != "w:r" {
            return true;
        }
        // (An object has one look, its result's or its instruction's.)
        if *look.get_or_insert_with(|| e.child("w:rPr")) != e.child("w:rPr") {
            return true;
        }
        let mut has_text = false;
        for c in e.elements() {
            match (c.name.as_str(), c.attr("w:fldCharType")) {
                ("w:fldChar", Some("begin")) if std::mem::replace(&mut begun, true) => return true,
                ("w:fldChar", Some("separate")) => in_result = true,
                ("w:rPr" | "w:lastRenderedPageBreak" | "w:fldChar", _) => {}
                ("w:t" | "w:delText" | "w:tab" | "w:cr" | "w:noBreakHyphen" | "w:softHyphen", _) => has_text |= in_result,
                _ if in_result => return true,
                _ => {}
            }
        }
        runs += usize::from(has_text);
    }
    runs > 1
}

#[derive(Clone)]
struct Link {
    target: Arc<str>,
    source: Option<Arc<LinkSource>>,
}

impl Link {
    fn written(target: Arc<str>, form: Option<LinkForm>) -> Self {
        Link { source: form.map(|form| Arc::new(LinkSource { target: target.clone(), form })), target }
    }
}

/// How a `w:hyperlink` is written, unless that's the usual way. `target` is its relationship's.
fn link_form(e: &El, target: Option<&str>) -> Option<LinkForm> {
    let mut out = String::new();
    for (name, v) in &e.attrs {
        if name.starts_with("w:") && (target.is_some() || name != "w:anchor") {
            write!(out, " {name}=\"{}\"", xml::escape(v)).ok();
        }
    }
    let usual = out == r#" w:history="1""# && target.is_none_or(|t| !t.starts_with('#'));
    (!usual).then(|| LinkForm::Element(target.map(Into::into), out.into()))
}

/// The runs that start a field, up to its result.
pub(crate) fn field_head(instr: &str, locked: bool) -> String {
    let lock = if locked { r#" w:fldLock="1""# } else { "" };
    format!(r#"<w:r><w:fldChar w:fldCharType="begin"{lock}/></w:r><w:r><w:instrText xml:space="preserve">{instr}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#)
}

fn field_start(at: usize, head: &str, rev: &Option<Arc<Revision>>) -> Marker {
    let xml = if rev.is_some() { head.replace("w:delInstrText", "w:instrText").into() } else { head.into() };
    Marker { at: at as u32, kind: MarkerKind::FieldStart(FieldEdge { xml, rev: rev.clone() }) }
}

pub(crate) const FIELD_END: &str = r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#;

impl FieldState {
    /// The runs from the field's start to the one that ends its instruction, as they were if nothing
    /// else is in them.
    fn head(&self, last: &El) -> String {
        match &self.source {
            Some(s) if last.elements().last().is_some_and(|c| c.attr("w:fldCharType") == Some("separate")) && !s.contains(" r:") => s.clone() + &last.to_xml(),
            _ => {
                let head = field_head(&xml::escape(&self.instr), self.locked);
                match &self.form {
                    Some(form) => head.replacen("/>", &format!(">{form}</w:fldChar>"), 1),
                    None => head,
                }
            }
        }
    }

    /// Whether what's read next goes into the paragraph as it is, with the marks around it.
    fn as_text(&self) -> bool {
        self.depth == 0 || self.in_result && (self.marked || self.link.is_some()) && self.nested.iter().all(|n| n.marked || n.link.is_some())
    }

    /// Marks the start of a field that goes on past `previous`, where its result stays as text.
    /// (Links and references have ways of their own.)
    fn mark(&mut self, previous: &mut Paragraph) {
        let (para, at, marker) = self.start;
        if para == self.para
            && !self.marked
            && self.link.is_none()
            && !is_reference(&self.instr)
            && let Some(head) = self.source.take()
        {
            self.marked = true;
            previous.markers.insert(marker, field_start(at, &head, &self.rev));
        }
    }

    /// Takes in a run read with an instruction open, and the change it's part of unless the field's
    /// start is too.
    fn keep_source(&mut self, r: &El, rev: &Option<Arc<Revision>>) {
        let nested = self.nested.iter_mut().filter(|n| n.in_instr).filter_map(|n| Some((n.source.as_mut()?, &n.rev)));
        let own = self.source.as_mut().filter(|_| self.in_instr).map(|s| (s, &self.rev));
        for (s, start) in own.into_iter().chain(nested) {
            let Some(rev) = rev.as_ref().filter(|_| start.is_none()) else {
                r.write_to(s);
                continue;
            };
            let tag = if rev.kind == RevKind::Insert { "ins" } else { "del" };
            write!(s, r#"<w:{tag} w:id="0" w:author="{}""#, xml::escape(&rev.author)).ok();
            if let Some(date) = &rev.date {
                write!(s, r#" w:date="{}""#, xml::escape(date)).ok();
            }
            s.push('>');
            r.write_to(s);
            write!(s, "</w:{tag}>").ok();
        }
    }

    /// Whether what's read next is part of a field's instruction (its own or a nested one's).
    fn in_instruction(&self) -> bool {
        self.in_instr || self.nested.iter().any(|n| n.in_instr)
    }
}

#[derive(Default)]
struct NestedField {
    in_instr: bool,
    instr: String,
    /// `PAGEREF`/`REF` in a kept-text field: its result becomes a live field object.
    collect: bool,
    result: String,
    result_props: Option<Arc<CharProps>>,
    instr_props: Option<Arc<CharProps>>,
    para: u32,
    locked: bool,
    /// As [`FieldState::split_ref`].
    split_ref: Option<u32>,
    /// The runs of its instruction as written, if its start and end can be markers in the text.
    source: Option<String>,
    marked: bool,
    rev: Option<Arc<Revision>>,
    /// Its result is a link.
    link: Option<Link>,
}

/// Whether Word sets a new result of this field like its instruction: it works the field out again
/// when it prints, and nothing (`\* MERGEFORMAT`) says to keep the formatting of the last result
/// (measured in Word). A `REF` has the formatting of what it refers to.
pub(crate) fn formats_by_instr(instr: &str) -> bool {
    let instr = instr.trim().to_ascii_uppercase();
    let cmd = instr.split_whitespace().next().unwrap_or("");
    matches!(cmd, "PAGE" | "NUMPAGES" | "SECTION" | "SECTIONPAGES" | "PAGEREF" | "NOTEREF" | "STYLEREF" | "SEQ" | "DATE" | "TIME" | "IF" | "FORMCHECKBOX") && !instr.contains("MERGEFORMAT")
}

impl NestedField {
    /// Whether it's one that Word refreshes, all in paragraph `para`.
    fn refreshed(&self, para: u32) -> bool {
        self.para == para && is_reference(&self.instr)
    }
}

/// Whether `instr` is a `PAGEREF` or `REF`.
fn is_reference(instr: &str) -> bool {
    instr.split_whitespace().next().is_some_and(|c| ["PAGEREF", "REF"].iter().any(|r| c.eq_ignore_ascii_case(r)))
}

/// A body field the story never closes: Word shows its instruction as text, then its result, where
/// the field began.
fn flush_unclosed_field(fields: &mut FieldState, blocks: &mut [Block]) {
    if fields.depth == 0 {
        return;
    }
    if let Some((bi, at, props)) = fields.begin.take()
        && let Some(Block::Para(p)) = blocks.get_mut(bi)
    {
        let text = format!("{}{}", fields.instr, fields.result);
        Arc::make_mut(p).insert_str(at, &text, &props);
    }
    *fields = FieldState::default();
}

/// The fields of a paragraph, by the address of the run that ends their instruction.
#[derive(Default)]
struct Extents {
    /// The outermost one left open at its end.
    left_open: Option<usize>,
    /// Those that end in it, and whether their result is more than text that looks alike.
    closed: HashMap<usize, bool>,
}

impl Extents {
    /// Those of `p`, before which `depth` were open.
    fn new(p: &El, depth: u32) -> Self {
        #[derive(Default)]
        struct Open {
            separate: Option<usize>,
            look: Option<Option<String>>,
            rich: bool,
        }
        fn walk(e: &El, open: &mut Vec<Open>, closed: &mut HashMap<usize, bool>) {
            let rich = |open: &mut Vec<Open>| open.iter_mut().filter(|o| o.separate.is_some()).for_each(|o| o.rich = true);
            for e in e.elements() {
                if e.name != "w:r" {
                    if !matches!(e.name.as_str(), "w:proofErr" | "w:pPr") {
                        rich(open);
                    }
                    walk(e, open, closed);
                    continue;
                }
                for c in e.elements() {
                    match (c.name.as_str(), c.attr("w:fldCharType")) {
                        ("w:fldChar", Some("begin")) => {
                            rich(open);
                            open.push(Open::default());
                        }
                        ("w:fldChar", Some("separate")) => open.last_mut().into_iter().for_each(|o| o.separate = Some(std::ptr::from_ref(e) as usize)),
                        ("w:fldChar", Some("end")) => {
                            if let Some(Open { separate: Some(at), rich, .. }) = open.pop() {
                                closed.insert(at, rich);
                            }
                        }
                        ("w:rPr" | "w:lastRenderedPageBreak", _) => {}
                        ("w:t" | "w:delText" | "w:tab" | "w:cr" | "w:noBreakHyphen" | "w:softHyphen", _) => {
                            for o in open.iter_mut().filter(|o| o.separate.is_some() && !o.rich) {
                                let look = e.child("w:rPr").map(El::to_xml);
                                o.rich = *o.look.get_or_insert_with(|| look.clone()) != look;
                            }
                        }
                        _ => rich(open),
                    }
                }
            }
        }
        let mut open: Vec<Open> = (0..depth).map(|_| Open::default()).collect();
        let mut closed = HashMap::new();
        walk(p, &mut open, &mut closed);
        Extents { left_open: open.first().and_then(|o| o.separate), closed }
    }

    /// Whether the field that run `r` ends the instruction of ends in the paragraph, with a result that
    /// is to stay text.
    fn stays_text(&self, r: &El, instr: &str) -> bool {
        let rich = self.closed.get(&(std::ptr::from_ref(r) as usize));
        !is_worked_out(instr) && rich.is_some_and(|rich| *rich || !is_refreshed(instr))
    }
}

/// Whether run `r` starts with the start of a field.
fn begins_field(r: &El) -> bool {
    r.elements().find(|c| c.name != "w:rPr").is_some_and(|c| c.attr("w:fldCharType") == Some("begin"))
}

/// Where a `w:shd` in [`Extra`] has its file's own colours, when the theme's take their place.
pub(super) const FILE_COLORS: [(&str, &str); 2] = [("w:color", "fileColor"), ("w:fill", "fileFill")];

/// Whether run `r` ends with the end of a field.
fn ends_field(r: &El) -> bool {
    r.name == "w:r" && r.elements().last().is_some_and(|c| c.attr("w:fldCharType") == Some("end"))
}

/// The marker `e` is in a paragraph's text.
fn marker_kind(e: &El) -> Option<MarkerKind> {
    let id = || e.int("w:id").map(|id| id as u32);
    Some(match e.name.as_str() {
        "w:bookmarkStart" => MarkerKind::BookmarkStart { id: id()?, name: e.attr("w:name")?.into() },
        "w:bookmarkEnd" => MarkerKind::BookmarkEnd { id: id()? },
        "w:commentRangeStart" => MarkerKind::CommentStart(id()?),
        "w:commentRangeEnd" => MarkerKind::CommentEnd(id()?),
        "w:permStart" | "w:permEnd" => MarkerKind::Raw(e.to_xml().into()),
        _ => return None,
    })
}

/// Starts the raw markers around a `REF` or `PAGEREF` result that runs over paragraphs, until all is read.
const SPLIT_REF: &str = "split-ref:";

/// Whether the paragraphs of `blocks` say that bookmark `name` runs over paragraphs.
fn bookmark_spans(blocks: &[Block], name: &str) -> bool {
    blocks.iter().any(|b| match b {
        Block::Para(p) => p.markers.iter().any(|m| matches!(&m.kind, MarkerKind::BookmarkStart { id, name: n }
            if n.eq_ignore_ascii_case(name) && !p.markers.iter().any(|e| matches!(&e.kind, MarkerKind::BookmarkEnd { id: end } if end == id)))),
        Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).any(|c| bookmark_spans(&c.blocks, name)),
    })
}

/// The instruction of a field whose result runs over paragraphs, and the formatting its new result
/// has, if not the saved one's.
type SplitRef = (Arc<str>, Option<Arc<CharProps>>);

/// Word refreshes a `REF` or `PAGEREF` when it prints, and a page number, or a bookmark within one
/// paragraph, gives a result without paragraph marks: the text around a saved result that has them
/// is one paragraph, the last one (measured in Word). `joined` has those fields, by number.
fn join_split_refs(blocks: &mut Vec<Block>, joined: &[Option<SplitRef>]) {
    let mark = |b: &Block, last: bool| {
        let Block::Para(p) = b else { return None };
        let mut found = p.markers.iter().filter_map(|m| match &m.kind {
            MarkerKind::Raw(x) => Some((x.strip_prefix(SPLIT_REF)?.parse::<usize>().ok()?, m.at as usize)),
            _ => None,
        });
        if last { found.last() } else { found.next() }
    };
    let mut i = 0;
    while i < blocks.len() {
        if let Some((n, at)) = mark(&blocks[i], true)
            && let Some((instr, instr_props)) = joined.get(n).cloned().flatten()
            && let Some(len) = blocks[i + 1..].iter().position(|b| mark(b, false).is_some_and(|m| m.0 == n))
            && let end = i + 1 + len
            && blocks[i..end].iter().all(|b| match b {
                Block::Para(p) => p.section.is_none() && p.sdt.as_ref().is_none_or(|s| s.close == 0),
                Block::Table(t) => t.props.sdt.is_none(),
            })
            && let Some((_, to)) = mark(&blocks[end], false)
            && let (Some(first), Some(last)) = (blocks[i].as_para().cloned(), blocks[end].as_para().cloned())
        {
            let mut p = first;
            let props = instr_props.unwrap_or_else(|| p.props_at(at + 1));
            let result = std::iter::once(&p.text[at..]).chain(blocks[i + 1..end].iter().filter_map(|b| b.as_para().map(|p| &*p.text))).chain([&last.text[..to]]).collect::<Vec<_>>().join(" ").replace(OBJ, "");
            p.remove_range(at, p.len());
            p.insert_object(at, Inline::Field(Field { kind: FieldKind::Other, instr, result: result.trim().into(), form: None }), &props);
            let mut rest = last;
            rest.remove_range(0, to);
            let rest_sdt = rest.sdt.take();
            (p.props, p.mark) = (rest.props.clone(), rest.mark.clone());
            // The wrappers that opened on the way go on around it.
            let open: Vec<_> = blocks[i..=end].iter().filter_map(|b| b.as_para()?.sdt.as_ref()).flat_map(|s| s.open.iter().cloned()).collect();
            let close = rest_sdt.map_or(0, |s| s.close);
            p.sdt = (!open.is_empty() || close > 0).then(|| Arc::new(SdtWrap { open, close }));
            p.append(&rest);
            blocks.splice(i..=end, [Block::para(p)]);
            // The rest may have another.
            continue;
        }
        match &mut blocks[i] {
            Block::Para(p) if !p.markers.iter().any(is_split_ref) => {}
            Block::Para(p) => Arc::make_mut(p).markers.retain(|m| !is_split_ref(m)),
            Block::Table(t) => {
                for c in Arc::make_mut(t).rows.iter_mut().flat_map(|r| &mut r.cells) {
                    join_split_refs(&mut c.blocks, joined);
                }
            }
        }
        i += 1;
    }
}

fn is_split_ref(m: &Marker) -> bool {
    matches!(&m.kind, MarkerKind::Raw(x) if x.starts_with(SPLIT_REF))
}

/// Where runs of the paragraph being read start that may look like the one before.
#[derive(Default)]
struct Seams {
    /// The paragraph's own.
    paragraph: Sessions,
    /// Where text of other sessions starts.
    sessions: Vec<(usize, Sessions)>,
    /// Where one of Word's stretches does.
    stretches: Vec<usize>,
    /// Where any run does.
    runs: Vec<usize>,
}

impl Seams {
    fn run(&mut self, r: &El, at: usize) {
        if at > 0 && self.runs.last() != Some(&at) {
            self.runs.push(at);
        }
        let [added, formatted, deleted, ..] = sessions(r, "");
        let new = Sessions::of_run([added, formatted, deleted], self.paragraph);
        match self.sessions.last_mut() {
            Some(l) if l.0 == at => l.1 = new,
            l => {
                if l.map_or(Sessions::default(), |l| l.1) != new {
                    self.sessions.push((at, new));
                }
            }
        }
    }

    fn cut(self, p: &mut Paragraph) {
        p.set_sessions(&self.sessions);
        for at in self.stretches {
            if p.text.is_char_boundary(at) {
                p.split_run_at(at);
            }
        }
        // (The end of a stretch is a cut too, once an edit has joined the runs.)
        for at in self.runs {
            let i = p.runs.partition_point(|r| (r.end as usize) < at);
            let differ = p.runs.get(i).zip(p.runs.get(i + 1)).is_some_and(|(a, b)| a.end as usize == at && (a.sessions != b.sessions || a.props != b.props));
            if !differ && at < p.text.len() && p.text.is_char_boundary(at) {
                p.markers.push(Marker { at: at as u32, kind: MarkerKind::Cut });
            }
        }
    }
}

/// The editing sessions of a run, paragraph or row, whose own attribute is `w:rsid…`. (Word takes a
/// malformed one as none.)
fn sessions(e: &El, own: &str) -> [u32; 5] {
    let mut ids = [0; 5];
    for (name, v) in &e.attrs {
        let Some(which) = name.strip_prefix("w:rsid") else { continue };
        let at = match which {
            "R" => 0,
            "RPr" => 1,
            "Del" => 2,
            _ if which == own => 3,
            "P" => 4,
            _ => continue,
        };
        ids[at] = u32::from_str_radix(v, 16).unwrap_or(0);
    }
    ids
}

struct Reader<'a> {
    pkg: &'a Package,
    rels: Vec<Rel>,
    /// The part whose relationships `rels` are.
    part: String,
    media: Vec<Media>,
    /// The kinds of the fonts that shapes' DrawingML text names.
    shape_fonts: Vec<ListedFont>,
    hf: Vec<HeaderFooter>,
    /// Header/footer part path → index into `hf`.
    hf_parts: HashMap<String, u32>,
    theme: Theme,
    /// The document's own names for the theme's colours, `w:clrSchemeMapping`.
    color_names: Option<El>,
    fill_styles: Option<El>,
    /// The theme's line styles (`a:lnStyleLst`).
    line_styles: Option<El>,
    /// The theme's effect styles (`a:effectStyleLst`).
    effect_styles: Option<El>,
    /// The line of a chart's parts that have none of their own, by the theme.
    chart_line: Option<(u32, f32)>,
    /// Written by Word 2007, whose charts leave out other defaults.
    word_2007: bool,
    /// The tracked change (`w:ins`/`w:del`) runs being read are inside.
    cur_rev: Option<Arc<Revision>>,
    /// The note id when reading `footnotes.xml` or `endnotes.xml`.
    in_note: Option<u32>,
    /// A `w:br` found between blocks (invalid, but Word reads it as the first thing in the next
    /// paragraph), waiting for that paragraph.
    pending_break: Option<char>,
    /// What a paragraph around the next one gives it.
    enclosing: Option<Box<Enclosing>>,
    /// Bookmark starts and ends found between blocks (Word writes them before a content control's
    /// first paragraph), waiting for the next paragraph to carry them.
    pending_markers: Vec<MarkerKind>,
    /// The instructions of the `REF`s whose results run over paragraphs.
    split_refs: Vec<SplitRef>,
    field_sources: Vec<FieldSource>,
    finished: Option<Finished>,
    /// Of the paragraph being read.
    extents: Extents,
    /// Custom footnote reference marks read from the body, by note id.
    custom_marks: Vec<(u32, Arc<str>)>,
    /// VML shape types (`v:shapetype`) by id: later shapes use them too.
    vml_types: HashMap<String, El>,
    /// Monotonic id for preserved inline XML wrapper pairs (`w:sdt`, `w:customXml`, `w:smartTag`).
    next_wrap_id: u32,
    /// The document lays out as before Word 2013.
    legacy: bool,
    /// Turned drawings nearer to lying on their side take the room they do then: in every mode but
    /// Word 2007's, 12, which files without one have too (measured in Word).
    turns: bool,
    /// The names and ids of the document's styles, in lower case.
    style_names: std::collections::HashSet<String>,
    stretch: Stretch,
    seams: Seams,
}

/// Word's character defaults where `w:docDefaults` has no `w:rPrDefault` (or there is no styles
/// part): the theme's minor font at 12pt, kerned, with standard ligatures where
/// the document enables OpenType features. Measured in Word.
fn word_default_chars(theme: &Theme) -> CharProps {
    let font = FontRef::Name(theme.minor_latin.clone());
    CharProps {
        fonts: Fonts { ascii: Some(font.clone()), h_ansi: Some(font), east_asia: Some(FontRef::Theme(ThemeFont::MinorEastAsia)), ..Default::default() },
        size: Some(24),
        cs_size: Some(24),
        kern: Some(2),
        ligatures: Some(true),
        ..Default::default()
    }
}

/// Word's paragraph defaults where `w:docDefaults` has no `w:pPrDefault` (or there is no styles
/// part): 8pt after and line spacing of 278/240 (measured in Word: the same pitch as an explicit
/// `w:line="278"`, where 276 and 259 measure 1.15 and 1.08).
fn word_default_para() -> ParaProps {
    ParaProps { space_after: Some(160), line: Some(LineSpacing::Multiple(278.0 / 240.0)), ..Default::default() }
}

/// `sheet` updated from Word's own template, which only has the default styles: the rest stay, as
/// do the document's defaults (measured in Word).
fn word_template_styles(sheet: StyleSheet, theme: &Theme) -> StyleSheet {
    let mut styles = sheet.styles.clone();
    for s in &mut styles {
        match (s.kind, &*s.name) {
            (StyleKind::Paragraph, "Normal") => {
                s.chars = CharProps { lang: Some("en-US".into()), ..word_default_chars(theme) };
                s.para = ParaProps { space_before: Some(0), align: sheet.default_para.align.map(|_| Align::Left), ..word_default_para() };
            }
            (StyleKind::Table, "Normal Table") => {
                s.chars = CharProps::default();
                let cell_margins = Margins { left: Some(108), right: Some(108), top: Some(0), bottom: Some(0) };
                s.table = Some(TableProps { cell_margins, ..Default::default() });
                s.table_cond.clear();
            }
            _ => {}
        }
    }
    StyleSheet::new(sheet.default_chars.clone(), sheet.default_para.clone(), styles)
}

/// Builds the opening and closing XML strings for a preserved structural/inline wrapper element
/// (`w:sdt`, `w:customXml`, or `w:smartTag`).
/// The start tag of a `w:fldSimple`, and its data.
fn simple_field_tag(e: &El) -> String {
    let mut tag = "<w:fldSimple".to_owned();
    for (name, v) in &e.attrs {
        write!(tag, " {name}=\"{}\"", xml::escape(v)).ok();
    }
    tag.push('>');
    e.elements().filter(|c| c.name == "w:fldData").for_each(|c| c.write_to(&mut tag));
    tag
}

fn wrap_xml_tags(e: &El) -> Option<(Arc<str>, Arc<str>)> {
    let mut open = String::new();
    match e.name.as_str() {
        "w:sdt" => {
            open.push_str("<w:sdt");
            for (k, v) in &e.attrs {
                open.push(' ');
                open.push_str(k);
                open.push_str("=\"");
                open.push_str(&xml::escape(v));
                open.push('"');
            }
            open.push('>');
            if let Some(pr) = e.child("w:sdtPr") {
                pr.write_to(&mut open);
            }
            if let Some(endpr) = e.child("w:sdtEndPr") {
                endpr.write_to(&mut open);
            }
            open.push_str("<w:sdtContent>");
            Some((open.into(), "</w:sdtContent></w:sdt>".into()))
        }
        "w:customXml" => {
            open.push_str("<w:customXml");
            for (k, v) in &e.attrs {
                open.push(' ');
                open.push_str(k);
                open.push_str("=\"");
                open.push_str(&xml::escape(v));
                open.push('"');
            }
            open.push('>');
            if let Some(pr) = e.child("w:customXmlPr") {
                pr.write_to(&mut open);
            }
            Some((open.into(), "</w:customXml>".into()))
        }
        "w:smartTag" => {
            open.push_str("<w:smartTag");
            for (k, v) in &e.attrs {
                open.push(' ');
                open.push_str(k);
                open.push_str("=\"");
                open.push_str(&xml::escape(v));
                open.push('"');
            }
            open.push('>');
            if let Some(pr) = e.child("w:smartTagPr") {
                pr.write_to(&mut open);
            }
            Some((open.into(), "</w:smartTag>".into()))
        }
        _ => None,
    }
}

fn push_wrap_open(slot: &mut Option<Arc<SdtWrap>>, open: Arc<str>, close: Arc<str>) {
    let w = Arc::make_mut(slot.get_or_insert_with(|| Arc::new(SdtWrap::default())));
    w.open.insert(0, (open, close));
}

fn inc_wrap_close(slot: &mut Option<Arc<SdtWrap>>) {
    let w = Arc::make_mut(slot.get_or_insert_with(|| Arc::new(SdtWrap::default())));
    w.close = w.close.saturating_add(1);
}

/// A `w:ins`/`w:del` element's revision.
fn revision(e: &El, kind: RevKind) -> Arc<Revision> {
    Arc::new(Revision { kind, id: e.int("w:id").unwrap_or(0).max(0) as u32, author: e.attr("w:author").unwrap_or("").into(), date: e.attr("w:date").map(Into::into) })
}

impl Reader<'_> {
    fn target_of_type(&self, ty: &str) -> Option<String> {
        self.rels.iter().find(|r| r.ty == ty).map(|r| self.pkg.resolve(&self.part, &r.target))
    }

    fn rel(&self, id: &str) -> Option<&Rel> {
        self.rels.iter().find(|r| r.id == id)
    }

    fn with_part<T>(&mut self, part: &str, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = (std::mem::replace(&mut self.rels, self.pkg.rels_of(part)), std::mem::replace(&mut self.part, part.to_owned()), std::mem::take(&mut self.pending_markers));
        let out = f(self);
        (self.rels, self.part, self.pending_markers) = saved;
        out
    }

    /// Bookmarks that end after the last paragraph end with its text.
    fn end_markers(&mut self, blocks: &mut [Block]) {
        if let Some(Block::Para(p)) = blocks.last_mut() {
            let p = Arc::make_mut(p);
            let at = p.len() as u32;
            p.markers.extend(self.pending_markers.drain(..).map(|kind| Marker { at, kind }));
        }
    }

    /// Registers the image behind relationship `rid` and returns its media name.
    fn media_for(&mut self, rid: &str) -> Option<Arc<str>> {
        let rel = self.rel(rid)?;
        if rel.ty != REL_IMAGE || rel.external {
            return None;
        }
        let path = self.pkg.resolve(&self.part, &rel.target);
        let name: Arc<str> = path.rsplit('/').next().unwrap_or(&path).into();
        if !self.media.iter().any(|m| m.name == name) {
            let data = self.pkg.raw(&path)?.clone();
            let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            let mime = match ext.as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "bmp" => "image/bmp",
                "svg" => "image/svg+xml",
                "webp" => "image/webp",
                "emf" => "image/x-emf",
                "wmf" => "image/x-wmf",
                "tif" | "tiff" => "image/tiff",
                _ => "application/octet-stream",
            };
            self.media.push(Media { name: name.clone(), mime: mime.into(), data });
        }
        Some(name)
    }

    // Word prints the OLE server's cached EPRINT metafile when available.
    // Keep the VML image separately: it may be shared, and is still the image to save.
    fn ole_print_media(&mut self, object: &El, preview: &str) -> Option<Arc<str>> {
        let ole = object.child("o:OLEObject")?;
        let rel = self.rel(ole.attr("r:id")?)?;
        if rel.external || !rel.ty.ends_with("/oleObject") || ole.attr("Type") != Some("Embed") {
            return None;
        }
        let path = self.pkg.resolve(&self.part, &rel.target);
        let name: Arc<str> = format!("{}{path}/{preview}", super::OLE_PRINT_PREFIX).into();
        if !self.media.iter().any(|m| m.name == name) {
            let embedded = self.pkg.raw(&path)?.clone();
            let fallback = self.media.iter().find(|m| &*m.name == preview)?.clone();
            let data = Blob::lazy(move || ole_print_emf(&embedded).unwrap_or_else(|| fallback.data.as_arc()));
            self.media.push(Media { name: name.clone(), mime: fallback.mime, data });
        }
        Some(name)
    }

    // ---- styles -------------------------------------------------------------------------------

    fn read_styles(&self, x: &El) -> StyleSheet {
        let dd = x.child("w:docDefaults");
        let mut default_chars = match dd.and_then(|d| d.child("w:rPrDefault")) {
            Some(rpd) => rpd.child("w:rPr").map(|rpr| self.read_rpr(rpr)).unwrap_or_default(),
            None => word_default_chars(&self.theme),
        };
        let default_para = match dd.and_then(|d| d.child("w:pPrDefault")) {
            Some(ppd) => ppd.child("w:pPr").map(|ppr| self.read_ppr(ppr).0).unwrap_or_default(),
            None => word_default_para(),
        };
        // Text with no size anywhere in the style chain is 10pt (ECMA-376 §17.3.2.38).
        if default_chars.size.is_none() {
            default_chars.size = Some(20);
        }
        default_chars.cs_size.get_or_insert(20);
        default_chars.cs_bold.get_or_insert(false);
        default_chars.cs_italic.get_or_insert(false);
        let mut styles = Vec::new();
        let mut levels = HashMap::new();
        for s in x.children_named("w:style") {
            let kind = match s.attr("w:type") {
                Some("character") => StyleKind::Character,
                Some("table") => StyleKind::Table,
                Some("numbering") => StyleKind::Numbering,
                _ => StyleKind::Paragraph,
            };
            let name = s.child("w:name").and_then(|n| n.val());
            // One without an id goes by its name, but for the built-in headings (measured in Word).
            let id = s.attr("w:styleId").filter(|id| !id.is_empty()).or(name.filter(|n| !n.starts_with("heading ")));
            let Some(id) = id else { continue };
            let name = name.unwrap_or(id);
            let mut st = Style::para(id, name);
            st.kind = kind;
            st.based_on = s.child("w:basedOn").and_then(|e| e.val()).map(Into::into);
            st.next = s.child("w:next").and_then(|e| e.val()).map(Into::into);
            st.link = s.child("w:link").and_then(|e| e.val()).map(Into::into);
            st.is_default = s.attr("w:default").is_some_and(|v| v == "1" || v == "true");
            st.hidden = s.child("w:semiHidden").is_some_and(|e| e.on()) || s.child("w:hidden").is_some_and(|e| e.on());
            st.ui_priority = s.child("w:uiPriority").and_then(|e| e.int("w:val")).map(|v| v as i32);
            st.q_format = s.child("w:qFormat").is_some_and(|e| e.on());
            if let Some(p) = s.child("w:pPr") {
                st.para = self.read_ppr(p).0;
                // A style's indent in characters alone is also as many twips, for what's based on it
                // and turns the characters off (measured in Word).
                let own = &mut st.para;
                own.indent_left = own.indent_left.or(own.indent_left_chars);
                own.indent_right = own.indent_right.or(own.indent_right_chars);
                own.indent_first = own.indent_first.or(own.indent_first_chars);
                if let Some(level) = p.child("w:numPr").and_then(|n| n.child("w:ilvl")).and_then(|l| l.int("w:val")) {
                    levels.insert(st.id.clone(), level.clamp(0, 8) as u8);
                }
            }
            // Run properties inside the paragraph's count as the style's own, the later of the two
            // winning (measured in Word).
            for e in s.elements() {
                let rp = if e.name == "w:pPr" { e.child("w:rPr") } else { Some(e).filter(|e| e.name == "w:rPr") };
                if let Some(rp) = rp {
                    st.chars.merge_from(&self.read_rpr(rp));
                }
            }
            if let Some(tp) = s.child("w:tblPr") {
                let mut t = self.read_tblpr(tp);
                for size in [&mut t.row_band_size, &mut t.col_band_size] {
                    *size = if *size == 0 { NO_BANDS } else { *size };
                }
                st.table = Some(t);
            }
            if kind == StyleKind::Table {
                // The style's own run/paragraph/cell formatting is the whole table's; then the
                // conditional parts.
                let cell = |tc: Option<&El>, cond: &mut TableCond| {
                    if let Some(tc) = tc {
                        cond.shading = tc.child("w:shd").and_then(|s| self.cell_shading(s));
                        cond.shade_pattern = tc.child("w:shd").and_then(|s| shade_pattern(&self.themed(s)));
                        cond.v_align = tc.child("w:vAlign").map(read_v_align);
                        cond.margins = tc.child("w:tcMar").map(read_margins).unwrap_or_default();
                        if let Some(b) = tc.child("w:tcBorders") {
                            cond.borders = self.borders(b);
                        }
                    }
                };
                // Word's built-in "Normal Table" (by name) ignores its own paragraph formatting (measured in Word).
                let para = if name.eq_ignore_ascii_case("Normal Table") { ParaProps::default() } else { st.para.clone() };
                let mut whole = TableCond { kind: Some(CondKind::WholeTable), chars: st.chars.clone(), para, ..Default::default() };
                cell(s.child("w:tcPr"), &mut whole);
                let row_align = |e: &El| e.child("w:trPr")?.child("w:jc")?.val().map(Align::parse_ooxml);
                let header = |e: &El| Some(e.child("w:trPr")?.child("w:tblHeader")?.on());
                whole.row_align = row_align(s);
                whole.header = header(s);
                st.table_cond.push(whole);
                for c in s.children_named("w:tblStylePr") {
                    // (Word ignores a part for the whole table; the style's own formatting is that.)
                    let Some(k) = c.attr("w:type").and_then(CondKind::parse).filter(|k| *k != CondKind::WholeTable) else { continue };
                    let mut cond = TableCond { kind: Some(k), ..Default::default() };
                    if let Some(rp) = c.child("w:rPr") {
                        cond.chars = self.read_rpr(rp);
                    }
                    if let Some(pp) = c.child("w:pPr") {
                        cond.para = self.read_ppr(pp).0;
                    }
                    cell(c.child("w:tcPr"), &mut cond);
                    cond.row_align = row_align(c);
                    cond.header = header(c);
                    st.table_cond.push(cond);
                }
            }
            st.source_xml = Some(s.to_xml().into());
            st.dirty = false;
            styles.push(st);
        }
        // Word still uses Normal for unstyled paragraphs when no default is marked.
        if !styles.iter().any(|s| s.kind == StyleKind::Paragraph && s.is_default)
            && let Some(normal) = styles.iter_mut().find(|s| s.kind == StyleKind::Paragraph && s.name.eq_ignore_ascii_case("Normal"))
        {
            normal.is_default = true;
        }
        let mut sheet = StyleSheet::new(default_chars, default_para, styles);
        crate::resolve_list_levels(&mut sheet, &levels);
        sheet.defaults_xml = x.child("w:docDefaults").map(|d| d.to_xml().into());
        sheet.defaults_dirty = false;
        sheet
    }

    /// The picture of a `w:numPicBullet`: its shape's size counts against its own, and the result
    /// against the text's (measured in Word).
    fn read_picture_bullet(&mut self, e: &El) -> Option<PictureBullet> {
        let id = e.int("w:numPicBulletId")? as i32;
        let shape = e.find("v:shape").or_else(|| e.find("v:rect"))?;
        let rid = shape.find("v:imagedata").and_then(|d| d.attr("r:id"));
        let Some((rid, media)) = rid.and_then(|r| Some((r, self.media_for(r)?))) else {
            return Some(PictureBullet { id, media: None, scale: [1.0; 2] });
        };
        let style = shape.attr("style").unwrap_or("");
        let len = |k: &str| style.split(';').filter_map(|kv| kv.split_once(':')).find(|(n, _)| n.trim().eq_ignore_ascii_case(k)).and_then(|(_, v)| units::parse_length_twips(v.trim())).map(units::twips_to_pt).filter(|&v| v > 0.0);
        let own = self.picture_size(rid).filter(|s| s.0 > 0.0 && s.1 > 0.0);
        let (w, h) = (len("width").or(own.map(|s| s.0))?, len("height").or(own.map(|s| s.1))?);
        let tall = own.map_or(1.0, |s| h / s.1);
        Some(PictureBullet { id, media: Some(media), scale: [tall * w / h, tall] })
    }

    fn read_numbering(&mut self, x: &El) -> Numbering {
        let bullets: Vec<PictureBullet> = x.children_named("w:numPicBullet").filter_map(|e| self.read_picture_bullet(e)).collect();
        let bullet = |l: &El| {
            let id = l.child("w:lvlPicBulletId")?.int("w:val")? as i32;
            bullets.iter().find(|b| b.id == id).cloned()
        };
        let mut n = Numbering::default();
        let mut extra = String::new();
        for e in x.elements() {
            match e.name.as_str() {
                "w:abstractNum" => {
                    let id = e.int("w:abstractNumId").unwrap_or(0) as i32;
                    let levels = e.children_named("w:lvl").map(|l| Level { picture: bullet(l), ..self.read_level(l) }).collect();
                    n.abstracts.push(AbstractNum {
                        id,
                        levels,
                        multi_level_type: e.child("w:multiLevelType").and_then(|m| m.val()).map(Into::into),
                        style_link: e.child("w:styleLink").and_then(|m| m.val()).map(Into::into),
                        num_style_link: e.child("w:numStyleLink").and_then(|m| m.val()).map(Into::into),
                        source_xml: Some(e.to_xml().into()),
                    });
                }
                "w:num" => {
                    let id = e.int("w:numId").unwrap_or(0) as i32;
                    let abstract_id = e.child("w:abstractNumId").and_then(|a| a.int("w:val")).unwrap_or(0) as i32;
                    let overrides = e
                        .children_named("w:lvlOverride")
                        .map(|o| {
                            let start = o.child("w:startOverride").and_then(|s| s.int("w:val")).map(|v| v as u32);
                            let level = o.child("w:lvl").map(|l| {
                                let mut level = Level { picture: bullet(l), ..self.read_level(l) };
                                // (A level without a start of its own takes the override's.)
                                if let Some(s) = start.filter(|_| l.child("w:start").is_none()) {
                                    level.start = s;
                                }
                                level
                            });
                            LevelOverride { ilvl: o.int("w:ilvl").unwrap_or(0) as u8, start, level }
                        })
                        .collect();
                    n.nums.push(Num { id, abstract_id, overrides });
                }
                _ => e.write_to(&mut extra),
            }
        }
        n.extra_xml = (!extra.is_empty()).then(|| extra.into());
        n
    }

    fn read_level(&self, l: &El) -> Level {
        let ilvl = l.int("w:ilvl").unwrap_or(0) as u8;
        let format = l.child("w:numFmt").and_then(|e| e.val()).map_or(NumFormat::Decimal, NumFormat::parse);
        let raw = l.child("w:lvlText").and_then(|e| e.val()).unwrap_or("");
        let rpr = l.child("w:rPr").map(|rp| self.read_rpr(rp));
        let font = rpr.as_ref().and_then(|c| match &c.fonts.ascii {
            Some(FontRef::Name(n)) => Some(n.clone()),
            _ => None,
        });
        // Bullets in Symbol/Wingdings fonts use their fonts' code points: show their Unicode look.
        let symbol_bullet = format == NumFormat::Bullet
            && (font.as_deref().is_some_and(quire_model::symbols::is_symbol_font) || raw.chars().any(|c| ('\u{F000}'..='\u{F0FF}').contains(&c)));
        let text = if format == NumFormat::Bullet { quire_model::symbols::bullet_text(font.as_deref(), raw) } else { raw.to_owned() };
        let mut lv = Level::new(ilvl, format.clone(), &text, 0, 0);
        lv.para = ParaProps::default();
        // An omitted start is zero (ECMA-376; Word counts a level that has none from 0).
        lv.start = l.child("w:start").and_then(|e| e.int("w:val")).unwrap_or(0).max(0) as u32;
        lv.align = l.child("w:lvlJc").and_then(|e| e.val()).map_or(Align::Left, Align::parse_ooxml);
        lv.suffix = match l.child("w:suff").and_then(|e| e.val()) {
            Some("space") => Suffix::Space,
            Some("nothing") => Suffix::Nothing,
            _ => Suffix::Tab,
        };
        lv.restart = l.child("w:lvlRestart").and_then(|e| e.int("w:val")).map(|v| v as u8);
        lv.p_style = l.child("w:pStyle").and_then(|e| e.val()).map(Into::into);
        lv.is_legal = l.child("w:isLgl").is_some_and(|e| e.on());
        if let Some(p) = l.child("w:pPr") {
            lv.para = self.read_ppr(p).0;
        }
        if let Some(c) = rpr {
            lv.chars = c;
        }
        if symbol_bullet {
            if font.is_none() {
                lv.chars.fonts = Fonts::all("Arial");
            }
            lv.symbol = font.map(|f| (f, raw.into()));
        }
        lv.source_xml = Some(l.to_xml().into());
        lv
    }

    // ---- properties ---------------------------------------------------------------------------

    /// The colour in an attribute, `w:color`, `w:fill` or the like. One from the theme wins over it,
    /// `none` is automatic, and names there are none of don't count (measured in Word).
    fn color(&self, e: &El, key: &str) -> Option<Color> {
        let [theme, tint, shade] = match key {
            "w:fill" => ["w:themeFill", "w:themeFillTint", "w:themeFillShade"],
            _ => ["w:themeColor", "w:themeTint", "w:themeShade"],
        };
        let themed = e.attr(theme).and_then(|name| match name {
            "none" => Some(Color::Auto),
            _ => self.theme_color(name, e.attr(tint), e.attr(shade)).map(|rgb| match THEME_COLORS.iter().position(|n| *n == name) {
                Some(slot) => {
                    let part = |k| u8::from_str_radix(e.attr(k)?, 16).ok();
                    Color::Theme(rgb, ThemeColor { slot: slot as u8, tint: part(tint), shade: part(shade), written: e.attr(key).and_then(hex_or_name) })
                }
                None => Color::Rgb(rgb),
            }),
        });
        themed.or_else(|| match e.attr(key)? {
            "auto" => Some(Color::Auto),
            v => hex_or_name(v).map(Color::Rgb),
        })
    }

    /// A theme colour by the document's own names for them (`w:clrSchemeMapping`), lightened or
    /// darkened. A tint wins over a shade (measured in Word).
    fn theme_color(&self, name: &str, tint: Option<&str>, shade: Option<&str>) -> Option<Rgb> {
        let own = match name {
            "text1" => "w:t1",
            "background1" => "w:bg1",
            "text2" => "w:t2",
            "background2" => "w:bg2",
            _ => &format!("w:{name}"),
        };
        let mapped = self.color_names.as_ref().and_then(|m| self.theme.color(m.attr(own)?));
        let rgb = mapped.or_else(|| self.theme.color(name))?;
        let share = |v: Option<&str>| u8::from_str_radix(v?, 16).ok();
        Some(match (share(tint), share(shade)) {
            (Some(k), _) => lightened(rgb, k, true),
            (None, Some(k)) => lightened(rgb, k, false),
            _ => rgb,
        })
    }

    /// A `w:shd` with the theme's colours filled in, and those it gave in [`FILE_COLORS`].
    fn themed(&self, shd: &El) -> El {
        let mut e = shd.clone();
        for (key, kept) in FILE_COLORS {
            let Some(color) = self.color(shd, key) else { continue };
            let value = color.rgb().map_or("auto".into(), |c| c.hex());
            if let (Color::Theme(..), Some(own)) = (color, shd.attr(key))
                && own != value
            {
                e.attrs.push((kept.into(), own.into()));
            }
            match e.attrs.iter_mut().find(|(k, _)| k == key) {
                Some(a) => a.1 = value,
                None => e.attrs.push((key.into(), value)),
            }
        }
        e
    }

    /// A cell's or paragraph's shading: one without a colour takes away the table style's, `nil`
    /// doesn't (measured in Word).
    fn cell_shading(&self, shd: &El) -> Option<Option<Rgb>> {
        (shd.val() != Some("nil")).then(|| shading(&self.themed(shd)))
    }

    /// `extra` with the element's `w:shd` too where that says more than the colour it shows, for
    /// writing it back.
    fn with_shading(&self, extra: Option<Arc<str>>, e: &El) -> Option<Arc<str>> {
        let Some(shd) = e.child("w:shd") else { return extra };
        if shd.val() == Some("clear") && matches!(shd.attr("w:color"), None | Some("auto")) && !shd.attrs.iter().any(|(k, _)| k.starts_with("w:theme")) {
            return extra;
        }
        Some(format!("{}{}", extra.as_deref().unwrap_or(""), self.themed(shd).to_xml()).into())
    }

    fn read_rpr(&self, rpr: &El) -> CharProps {
        let mut c = CharProps::default();
        const KNOWN: &[&str] = &[
            "w:rStyle", "w:rFonts", "w:b", "w:i", "w:u", "w:strike", "w:dstrike", "w:caps", "w:smallCaps", "w:vanish",
            "w:outline", "w:shadow", "w:emboss", "w:imprint", "w:em", "w:rtl", "w:cs", "w:vertAlign", "w:color", "w:highlight", "w:shd", "w:spacing", "w:w", "w:kern",
            "w:position", "w:sz", "w:lang", "w:bCs", "w:iCs", "w:szCs", "w:ins", "w:del", "w:moveFrom", "w:moveTo", "w:rPrChange",
        ];
        for e in rpr.elements() {
            match e.name.as_str() {
                "w:rStyle" => c.style = e.val().map(Into::into),
                // A paragraph mark's tracked insertion or deletion.
                "w:ins" => c.rev = Some(revision(e, RevKind::Insert)),
                "w:del" => c.rev = Some(revision(e, RevKind::Delete)),
                "w:moveFrom" => c.mark_move = Some(revision(e, RevKind::Delete)),
                "w:moveTo" => c.mark_move = Some(revision(e, RevKind::Insert)),
                "w:rFonts" => {
                    let f = |name: &str, theme: &str| -> Option<FontRef> {
                        if let Some(t) = e.attr(theme).and_then(ThemeFont::parse) {
                            return Some(FontRef::Theme(t));
                        }
                        e.attr(name).map(|n| FontRef::Name(n.into()))
                    };
                    // LibreOffice writes some twice: a second one only changes what it names
                    // (measured in Word).
                    let before = std::mem::take(&mut c.fonts);
                    c.fonts = Fonts {
                        ascii: f("w:ascii", "w:asciiTheme").or(before.ascii),
                        h_ansi: f("w:hAnsi", "w:hAnsiTheme").or(before.h_ansi),
                        east_asia: f("w:eastAsia", "w:eastAsiaTheme").or(before.east_asia),
                        cs: f("w:cs", "w:cstheme").or(before.cs),
                    };
                    let hint = e.attr("w:hint").map(|h| match h {
                        "eastAsia" => FontHint::EastAsia,
                        "cs" => FontHint::Complex,
                        _ => FontHint::Default,
                    });
                    c.font_hint = hint.or(c.font_hint);
                }
                "w:b" => c.bold = Some(e.on()),
                "w:i" => c.italic = Some(e.on()),
                "w:u" => {
                    // One of only a color leaves whether there's a line to the styles (measured in Word).
                    c.underline = e.val().map(Underline::parse);
                    c.underline_color = self.color(e, "w:color");
                }
                "w:strike" => c.strike = Some(e.on()),
                "w:dstrike" => c.dstrike = Some(e.on()),
                "w:caps" => c.caps = Some(e.on()),
                "w:smallCaps" => c.small_caps = Some(e.on()),
                "w:vanish" => c.hidden = Some(e.on()),
                "w:outline" => c.outline = Some(e.on()),
                "w:shadow" => c.shadow = Some(e.on()),
                "w:emboss" => c.emboss = Some(e.on()),
                "w:em" => c.emphasis = e.val().map(Emphasis::from_ooxml),
                "w:imprint" => c.imprint = Some(e.on()),
                "w:rtl" => c.rtl = Some(e.on()),
                "w:cs" => c.complex = Some(e.on()),
                "w:bCs" => c.cs_bold = Some(e.on()),
                "w:iCs" => c.cs_italic = Some(e.on()),
                "w14:textOutline" => c.text_stroke = Some(self.text_outline(e)),
                "w14:ligatures" => c.ligatures = e.attr("w14:val").map(|v| v == "all" || v.starts_with("standard")),
                "w14:shadow" => {
                    c.text_shadow = self.text_shadow(e);
                    c.text_cast = c.text_shadow.map(|s| text_cast(e, &s).into());
                }
                "w14:glow" => {
                    let color = e.elements().find_map(|c| self.w14_color(c));
                    c.text_glow = color.map(|(c, a)| TextGlow { radius: w14_pt(e, "w14:rad"), color: with_alpha(c, a) });
                }
                "w14:reflection" => {
                    let part = |k: &str, or: i64| e.int(k).unwrap_or(or) as f32 / 100_000.0;
                    c.text_reflection = Some(TextReflection {
                        blur: w14_pt(e, "w14:blurRad"),
                        dist: w14_pt(e, "w14:dist"),
                        start: [part("w14:stA", 100_000), part("w14:stPos", 0)],
                        end: [part("w14:endA", 0), part("w14:endPos", 100_000)],
                        sy: part("w14:sy", 100_000),
                    });
                }
                "w14:textFill" => c.text_fill = self.text_fill(e),
                "w:vertAlign" => {
                    c.vert_align = Some(match e.val() {
                        Some("superscript") => VertAlign::Super,
                        Some("subscript") => VertAlign::Sub,
                        _ => VertAlign::Baseline,
                    })
                }
                "w:color" => c.color = self.color(e, "w:val"),
                "w:highlight" => c.highlight = e.val().map(Highlight::from_name),
                "w:shd" => {
                    let shd = self.themed(e);
                    (c.shading, c.shade_pattern) = (shading(&shd), shade_pattern(&shd));
                }
                "w:bdr" => {
                    c.border = self.border(e);
                    c.border_frame = e.attr("w:frame").map(|v| matches!(v, "1" | "true" | "on"));
                    c.border_shadow = Some(e.attr("w:shadow").is_some_and(|v| matches!(v, "1" | "true" | "on")));
                }
                "w:spacing" => c.spacing = e.int("w:val").map(|v| v as i32),
                "w:w" => c.scale = e.int("w:val").map(|v| u16::try_from(v).unwrap_or(100)),
                "w:kern" => c.kern = e.int("w:val").map(|v| v.clamp(0, 3276) as u16),
                "w:position" => c.position = e.int("w:val").map(|v| v as i16),
                "w:sz" => c.size = e.int("w:val").map(|v| v.clamp(1, 3276) as u16),
                "w:szCs" => c.cs_size = e.int("w:val").map(|v| v.clamp(1, 3276) as u16),
                "w:lang" => (c.lang, c.cs_lang, c.east_asian_lang) = (e.val().map(Into::into), e.attr("w:bidi").map(Into::into), e.attr("w:eastAsia").map(Into::into)),
                "w:rPrChange" => {
                    let prev = e.child("w:rPr").map(|pr| self.read_rpr(pr)).unwrap_or_default();
                    c.format_change = Some(Arc::new(CharFormatChange { rev: revision(e, RevKind::Format), prev: Arc::new(prev) }));
                }
                _ => {}
            }
        }
        c.extra = self.with_shading(rpr.extra_children(KNOWN), rpr);
        c
    }

    /// A Word 2010 colour (`w14:srgbClr` or `w14:schemeClr`), as RGB and opacity. Scheme colours
    /// take the theme's colour, then its modifiers apply in order (tint, shade, saturation and
    /// lightness). `w14:alpha` is how see-through it is (all measured in Word).
    fn w14_color(&self, e: &El) -> Option<(Rgb, f32)> {
        let mut rgb = match e.name.as_str() {
            "w14:srgbClr" => Rgb::from_hex(e.attr("w14:val")?)?,
            "w14:schemeClr" => self.theme.color(e.attr("w14:val")?)?,
            _ => return None,
        };
        // A share of the light, and of white's.
        let light = |c: u32, k: f32, white: f32| {
            let c = c as f32 / 255.0;
            let linear = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
            let l = linear * k + white;
            ((if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u32
        };
        let (mut r, mut g, mut b) = ((rgb.0 >> 16) & 0xFF, (rgb.0 >> 8) & 0xFF, rgb.0 & 0xFF);
        for m in e.elements() {
            let Some(k) = m.int("w14:val").map(|v| v as f32 / 100_000.0) else { continue };
            match m.name.as_str() {
                // Towards white (tint) or black (shade) by the given fraction.
                "w14:tint" => {
                    let k = k.clamp(0.0, 1.0);
                    (r, g, b) = (light(r, k, 1.0 - k), light(g, k, 1.0 - k), light(b, k, 1.0 - k));
                }
                "w14:shade" => {
                    let k = k.clamp(0.0, 1.0);
                    (r, g, b) = (light(r, k, 0.0), light(g, k, 0.0), light(b, k, 0.0));
                }
                "w14:satMod" => {
                    // More than all of it goes past the lightest and darkest there are.
                    let l = (r.max(g).max(b) + r.min(g).min(b)) as f32 / 2.0;
                    let away = |c: u32| (l + (c as f32 - l) * k).round().clamp(0.0, 255.0) as u32;
                    (r, g, b) = (away(r), away(g), away(b));
                }
                // Lightness scaled by lumMod, then raised by lumOff.
                "w14:lumMod" | "w14:lumOff" => {
                    let (h, sat, l) = rgb_to_hsl(r, g, b);
                    let l = if m.name == "w14:lumMod" { l * k } else { l + k };
                    (r, g, b) = hsl_to_rgb(h, sat, l.clamp(0.0, 1.0));
                }
                _ => {}
            }
        }
        rgb = Rgb((r.min(255) << 16) | (g.min(255) << 8) | b.min(255));
        let alpha = e.child("w14:alpha").and_then(|a| a.int("w14:val")).map_or(1.0, |a| (1.0 - a as f32 / 100_000.0).clamp(0.0, 1.0));
        Some((rgb, alpha))
    }

    /// The colour, opacity and gradient of a `w14:textFill` or `w14:textOutline`. A gradient's colour
    /// is its first stop's.
    fn text_fill(&self, e: &El) -> Option<TextFill> {
        if e.child("w14:noFill").is_some() {
            return Some(TextFill { color: Rgb::BLACK, alpha: 0.0, gradient: None });
        }
        if let Some(solid) = e.child("w14:solidFill") {
            return solid.elements().find_map(|c| self.w14_color(c)).map(|(color, alpha)| TextFill { color, alpha, gradient: None });
        }
        let grad = e.child("w14:gradFill")?;
        let share = |e: &El, a: &str| e.int(a).unwrap_or(0) as f32 / 100_000.0;
        let mut stops: Vec<(f32, u32)> = grad.child("w14:gsLst")?.children_named("w14:gs").filter_map(|gs| {
            let (c, alpha) = gs.elements().find_map(|c| self.w14_color(c))?;
            Some((share(gs, "w14:pos").clamp(0.0, 1.0), c.0 << 8 | (alpha * 255.0).round() as u32))
        }).collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let &(_, first) = stops.first()?;
        let shape = match grad.child("w14:path") {
            Some(p) => {
                let to = p.child("w14:fillToRect");
                GradientShape::Path(["w14:l", "w14:t", "w14:r", "w14:b"].map(|a| to.map_or(0.0, |t| share(t, a))))
            }
            None => {
                let lin = grad.child("w14:lin");
                let angle = lin.and_then(|l| l.int("w14:ang")).unwrap_or(0) as f32 / 60_000.0;
                GradientShape::Linear { angle, scaled: lin.and_then(|l| l.attr("w14:scaled")).is_some_and(|v| matches!(v, "1" | "true")) }
            }
        };
        Some(TextFill { color: Rgb(first >> 8), alpha: 1.0, gradient: Some(Arc::new(TextGradient { stops, shape })) })
    }

    /// A `w14:textOutline`: its width (EMU, 0 when `noFill`), its fill (the text's colour without
    /// one) and how it's drawn.
    fn text_outline(&self, e: &El) -> TextStroke {
        let shown = e.child("w14:noFill").is_none();
        let width = e.int("w14:w").filter(|_| shown).map_or(if shown { 9525 } else { 0 }, |w| w.clamp(0, 20_116_800) as u32);
        let fill = self.text_fill(e);
        let pen = TextPen {
            compound: match e.attr("w14:cmpd") {
                Some("dbl") => LineCompound::Double,
                Some("thickThin") => LineCompound::ThickThin,
                Some("thinThick") => LineCompound::ThinThick,
                Some("tri") => LineCompound::Triple,
                _ => LineCompound::Single,
            },
            dash: preset_dash(e.child("w14:prstDash").and_then(|d| d.attr("w14:val"))),
            cap: match e.attr("w14:cap") {
                Some("rnd") => PenEnd::Round,
                Some("sq") => PenEnd::Sharp,
                _ => PenEnd::Flat,
            },
            join: match (e.child("w14:bevel"), e.child("w14:miter")) {
                (Some(_), _) => PenEnd::Flat,
                (_, Some(_)) => PenEnd::Sharp,
                _ => PenEnd::Round,
            },
        };
        let (color, alpha, gradient) = fill.map_or((None, 1.0, None), |f| (Some(f.color), f.alpha, f.gradient));
        TextStroke { width, color, alpha, gradient, pen }
    }

    /// A `w14:shadow`: its distance (EMU), direction (degrees clockwise) and colour.
    fn text_shadow(&self, e: &El) -> Option<TextShadow> {
        let (color, alpha) = e.elements().find_map(|c| self.w14_color(c))?;
        Some(TextShadow {
            dist: e.int("w14:dist").unwrap_or(0).clamp(0, 20_116_800) as u32,
            dir: e.int("w14:dir").unwrap_or(0) as f32 / 60_000.0,
            blur: e.int("w14:blurRad").unwrap_or(0).clamp(0, 20_116_800) as u32,
            color,
            alpha,
        })
    }

    fn border(&self, e: &El) -> Option<Border> {
        let val = e.val().unwrap_or("nil");
        if val == "nil" {
            return Some(Border::NIL);
        }
        let style = BorderStyle::parse(val);
        Some(Border {
            style,
            size: e.int("w:sz").unwrap_or(0).clamp(0, 96) as u16,
            space: e.int("w:space").unwrap_or(0).clamp(0, 31) as u16,
            color: self.color(e, "w:color").unwrap_or(Color::Auto),
        })
    }

    fn read_divs(&self, list: Option<&El>, parent: Option<i64>, out: &mut Vec<Div>) {
        for e in list.into_iter().flat_map(|l| l.children_named("w:div")) {
            let Some(id) = e.int("w:id") else { continue };
            let margins = ["w:marLeft", "w:marRight", "w:marTop", "w:marBottom"].map(|n| e.child(n).and_then(|m| m.int("w:val")).unwrap_or(0) as i32);
            let on = |n: &str| e.child(n).is_some_and(|x| x.on());
            let borders = e.child("w:divBdr").map(|b| self.borders(b)).unwrap_or_default();
            out.push(Div { id, parent, margins, borders, quote: on("w:blockQuote"), body: on("w:bodyDiv") });
            self.read_divs(e.child("w:divsChild"), Some(id), out);
        }
    }

    fn borders(&self, e: &El) -> Borders {
        let get = |n: &[&str]| n.iter().find_map(|n| e.child(n)).and_then(|b| self.border(b));
        Borders {
            top: get(&["w:top"]),
            left: get(&["w:left", "w:start"]),
            bottom: get(&["w:bottom"]),
            right: get(&["w:right", "w:end"]),
            between: get(&["w:between", "w:insideH"]),
            inside_v: get(&["w:insideV"]),
            shadow: Self::borders_shadow(e),
        }
    }

    /// Whether every side a border element draws has a shadow.
    fn borders_shadow(e: &El) -> bool {
        let mut sides = ["w:top", "w:left", "w:start", "w:bottom", "w:right", "w:end"]
            .iter()
            .filter_map(|n| e.child(n))
            .filter(|b| !matches!(b.val(), None | Some("nil" | "none")))
            .map(|b| b.attr("w:shadow").is_some_and(|v| matches!(v, "1" | "true" | "on")))
            .peekable();
        sides.peek().is_some() && sides.all(|s| s)
    }

    /// Paragraph properties, plus the paragraph mark's run properties and a section break.
    fn read_ppr(&self, ppr: &El) -> (ParaProps, Option<CharProps>, Option<Section>) {
        let mut p = ParaProps::default();
        let mut mark = None;
        let mut sect = None;
        const KNOWN: &[&str] = &[
            "w:pStyle", "w:jc", "w:textAlignment", "w:ind", "w:spacing", "w:contextualSpacing", "w:keepNext", "w:keepLines", "w:pageBreakBefore",
            "w:widowControl", "w:suppressLineNumbers", "w:numPr", "w:tabs", "w:pBdr", "w:shd", "w:outlineLvl", "w:wordWrap", "w:autoSpaceDE", "w:autoSpaceDN", "w:bidi", "w:rPr", "w:sectPr", "w:pPrChange",
        ];
        for e in ppr.elements() {
            match e.name.as_str() {
                "w:pStyle" => p.style = e.val().map(Into::into),
                "w:jc" => p.align = e.val().map(Align::parse_ooxml),
                // A second `w:ind` or `w:spacing` only changes what it names (measured in Word).
                "w:ind" => {
                    let g = |a: &str, b: &str| e.int(a).or_else(|| e.int(b)).map(|v| v as i32);
                    p.indent_left = g("w:left", "w:start").or(p.indent_left);
                    p.indent_right = g("w:right", "w:end").or(p.indent_right);
                    if let Some(h) = e.int("w:hanging") {
                        p.indent_first = Some(-(h as i32));
                    } else if let Some(f) = e.int("w:firstLine") {
                        p.indent_first = Some(f as i32);
                    }
                    p.indent_left_chars = g("w:leftChars", "w:startChars").or(p.indent_left_chars);
                    p.indent_right_chars = g("w:rightChars", "w:endChars").or(p.indent_right_chars);
                    p.indent_first_chars = e.int("w:hangingChars").map(|h| -h as i32).or_else(|| e.int("w:firstLineChars").map(|f| f as i32)).or(p.indent_first_chars);
                }
                "w:spacing" => {
                    p.space_before = e.int("w:before").map(|v| v as i32).or(p.space_before);
                    p.space_after = e.int("w:after").map(|v| v as i32).or(p.space_after);
                    p.before_lines = e.int("w:beforeLines").map(|v| v as i32).or(p.before_lines);
                    p.after_lines = e.int("w:afterLines").map(|v| v as i32).or(p.after_lines);
                    if e.attr("w:beforeAutospacing").is_some() {
                        p.before_auto = Some(e.attr("w:beforeAutospacing").is_some_and(|v| v == "1" || v == "true"));
                    }
                    if e.attr("w:afterAutospacing").is_some() {
                        p.after_auto = Some(e.attr("w:afterAutospacing").is_some_and(|v| v == "1" || v == "true"));
                    }
                    if let Some(line) = e.int("w:line") {
                        let twips = line.unsigned_abs() as i32;
                        // Below zero, an exact height is a least one and any other an exact one
                        // (measured in Word).
                        p.line = Some(match e.attr("w:lineRule") {
                            Some("exact") if line > 0 => LineSpacing::Exact(twips),
                            Some("exact") => LineSpacing::AtLeast(twips),
                            _ if line < 0 => LineSpacing::Exact(twips),
                            Some("atLeast") => LineSpacing::AtLeast(twips),
                            _ => LineSpacing::Multiple(line as f32 / 240.0),
                        });
                    }
                }
                "w:contextualSpacing" => p.contextual_spacing = Some(e.on()),
                "w:keepNext" => p.keep_next = Some(e.on()),
                "w:keepLines" => p.keep_lines = Some(e.on()),
                "w:pageBreakBefore" => p.page_break_before = Some(e.on()),
                "w:widowControl" => p.widow_control = Some(e.on()),
                "w:suppressLineNumbers" => p.suppress_line_numbers = Some(e.on()),
                "w:suppressAutoHyphens" => p.suppress_auto_hyphens = Some(e.on()),
                "w:snapToGrid" => p.snap_to_grid = Some(e.on()),
                "w:textAlignment" => {
                    p.text_alignment = Some(match e.val() {
                        Some("top") => TextAlignment::Top,
                        Some("center") => TextAlignment::Center,
                        Some("baseline") => TextAlignment::Baseline,
                        Some("bottom") => TextAlignment::Bottom,
                        _ => TextAlignment::Auto,
                    })
                }
                "w:wordWrap" => p.word_wrap = Some(e.on()),
                "w:autoSpaceDE" => p.auto_space_de = Some(e.on()),
                "w:autoSpaceDN" => p.auto_space_dn = Some(e.on()),
                "w:numPr" => {
                    let id = e.child("w:numId").and_then(|n| n.int("w:val"));
                    let lvl = e.child("w:ilvl").and_then(|n| n.int("w:val")).unwrap_or(0);
                    p.numbering = match id {
                        Some(0) => Some(None),
                        Some(id) => Some(Some(NumRef { num_id: id as i32, level: u8::try_from(lvl).unwrap_or(u8::MAX) })),
                        None => None,
                    };
                }
                "w:tabs" => {
                    let tabs: Vec<TabStop> = e
                        .children_named("w:tab")
                        .map(|t| TabStop {
                            pos: t.int("w:pos").unwrap_or(0) as i32,
                            align: match t.val() {
                                Some("center") => TabAlign::Center,
                                Some("right" | "end") => TabAlign::Right,
                                Some("decimal") => TabAlign::Decimal,
                                Some("bar") => TabAlign::Bar,
                                Some("num") => TabAlign::Number,
                                Some("clear") => TabAlign::Clear,
                                _ => TabAlign::Left,
                            },
                            leader: match t.attr("w:leader") {
                                Some("dot") => TabLeader::Dot,
                                Some("hyphen") => TabLeader::Hyphen,
                                Some("underscore" | "heavy") => TabLeader::Underscore,
                                Some("middleDot") => TabLeader::MiddleDot,
                                _ => TabLeader::None,
                            },
                        })
                        .collect();
                    p.tabs = Some(tabs.into());
                }
                "w:pBdr" => p.borders = Some(self.borders(e)),
                "w:shd" => (p.shading, p.shade_pattern) = (self.cell_shading(e), shade_pattern(&self.themed(e))),
                "w:outlineLvl" => p.outline_level = e.int("w:val").filter(|v| (0..9).contains(v)).map(|v| v as u8),
                "w:bidi" => p.bidi = Some(e.on()),
                "w:framePr" => {
                    if let Some(dc) = e.attr("w:dropCap") {
                        let kind = match dc {
                            "drop" => Some(DropCapKind::Drop),
                            "margin" => Some(DropCapKind::Margin),
                            _ => None,
                        };
                        if let Some(kind) = kind {
                            let lines = e.int("w:lines").unwrap_or(3).clamp(2, 10) as u8;
                            p.drop_cap = Some(DropCap {
                                kind,
                                lines,
                                h_space: e.int("w:hSpace").map(|v| v as i32),
                            });
                        }
                    }
                }
                "w:rPr" => mark = Some(self.read_rpr(e)),
                "w:sectPr" => sect = Some(self.read_section_ref(e)),
                "w:pPrChange" => {
                    let prev = e.child("w:pPr").map(|pr| self.read_ppr(pr).0).unwrap_or_default();
                    p.format_change = Some(Arc::new(ParaFormatChange { rev: revision(e, RevKind::Format), prev: Arc::new(prev) }));
                }
                _ => {}
            }
        }
        p.extra = self.with_shading(ppr.extra_children(KNOWN), ppr);
        (p, mark, sect)
    }

    fn read_section_ref(&self, e: &El) -> Section {
        // Headers referenced here are read by `read_section` on the mutable reader; this
        // immutable path is only used for style pPr (which never carries sectPr).
        let mut s = Section::default();
        self.apply_section_geometry(&mut s, e);
        s
    }

    fn read_section(&mut self, e: &El) -> Section {
        let mut s = Section::default();
        self.apply_section_geometry(&mut s, e);
        for (tag, is_header) in [("w:headerReference", true), ("w:footerReference", false)] {
            for h in e.children_named(tag) {
                let Some(rid) = h.attr("r:id") else { continue };
                let Some(idx) = self.header_footer(rid, is_header) else { continue };
                let refs = if is_header { &mut s.headers } else { &mut s.footers };
                match h.attr("w:type") {
                    Some("first") => refs.first = Some(idx),
                    Some("even") => refs.even = Some(idx),
                    _ => refs.default = Some(idx),
                }
            }
        }
        const KNOWN: &[&str] = &["w:pgSz", "w:pgMar", "w:type", "w:headerReference", "w:footerReference", "w:titlePg", "w:bidi", "w:rtlGutter", "w:pgNumType", "w:cols", "w:pgBorders", "w:lnNumType", "w:footnotePr", "w:endnotePr"];
        s.extra = e.extra_children(KNOWN);
        if let Some(ln) = e.child("w:lnNumType").filter(|ln| ln.int("w:countBy").is_none_or(|n| n <= 0)) {
            s.extra = Some(format!("{}{}", s.extra.as_deref().unwrap_or(""), ln.to_xml()).into());
        }
        s
    }

    fn header_footer(&mut self, rid: &str, is_header: bool) -> Option<u32> {
        let rel = self.rel(rid)?;
        if rel.ty != (if is_header { REL_HEADER } else { REL_FOOTER }) {
            return None;
        }
        let path = self.pkg.resolve(&self.part, &rel.target);
        if let Some(&i) = self.hf_parts.get(&path) {
            return Some(i);
        }
        let x = self.pkg.xml(&path)?;
        let blocks = self.with_part(&path, |r| {
            let mut blocks = Vec::new();
            r.read_blocks(&x, &mut blocks, &mut FieldState::default(), false);
            r.end_markers(&mut blocks);
            blocks
        });
        let idx = self.hf.len() as u32;
        self.hf.push(HeaderFooter { kind: if is_header { HfKind::Header } else { HfKind::Footer }, blocks });
        self.hf_parts.insert(path, idx);
        Some(idx)
    }

    fn read_notes(&mut self, x: &El) -> Vec<Note> {
        let mut out = Vec::new();
        for n in x.elements() {
            if !matches!(n.name.as_str(), "w:footnote" | "w:endnote") {
                continue;
            }
            // Separators (type="separator"/"continuationSeparator") are regenerated.
            if n.attr("w:type").is_some_and(|t| t != "normal") {
                continue;
            }
            let id = n.int("w:id").unwrap_or(0) as u32;
            let mut blocks = Vec::new();
            let prev = self.in_note.replace(id);
            self.read_blocks(n, &mut blocks, &mut FieldState::default(), false);
            self.end_markers(&mut blocks);
            self.in_note = prev;
            let mark = self.custom_marks.iter().find(|(nid, _)| *nid == id).map(|(_, m)| m.clone());
            out.push(Note { id, blocks, mark });
        }
        out
    }

    fn read_comments(&mut self, x: &El) -> Vec<Comment> {
        let mut out = Vec::new();
        for c in x.children_named("w:comment") {
            let mut blocks = Vec::new();
            self.read_blocks(c, &mut blocks, &mut FieldState::default(), false);
            self.end_markers(&mut blocks);
            out.push(Comment {
                id: c.int("w:id").unwrap_or(0) as u32,
                author: c.attr("w:author").unwrap_or("").into(),
                initials: c.attr("w:initials").unwrap_or("").into(),
                date: c.attr("w:date").map(Into::into),
                blocks,
                done: false,
                parent: None,
                para_id: c.children_named("w:p").last().and_then(|p| p.attr("w14:paraId")).and_then(|v| u32::from_str_radix(v, 16).ok()),
                durable_id: None,
                date_utc: None,
            });
        }
        out
    }

    fn read_tblpr(&self, e: &El) -> TableProps {
        let mut t = TableProps::default();
        const KNOWN: &[&str] = &["w:tblStyle", "w:tblW", "w:jc", "w:tblInd", "w:tblBorders", "w:tblCellMar", "w:tblLayout", "w:bidiVisual", "w:shd", "w:tblLook"];
        for c in e.elements() {
            match c.name.as_str() {
                "w:tblStyle" => t.style = c.val().map(Into::into),
                "w:tblW" => t.width = read_width(c),
                "w:jc" => t.align = c.val().map(Align::parse_ooxml),
                "w:tblInd" => {
                    t.no_indent = c.attr("w:type").is_some_and(|k| k != "dxa");
                    t.indent = c.int("w:w").map(|v| v as i32).filter(|_| !t.no_indent);
                }
                "w:tblBorders" => t.borders = Some(self.borders(c)),
                "w:tblCellSpacing" if !matches!(c.attr("w:type"), Some("nil" | "auto")) => {
                    t.cell_spacing = Some(c.int("w:w").unwrap_or(0) as i32);
                }
                "w:tblCellMar" => t.cell_margins = read_margins(c),
                "w:tblLayout" => t.fixed_layout = c.attr("w:type") == Some("fixed"),
                "w:bidiVisual" => t.bidi = Some(c.on()),
                "w:shd" => t.shading = self.themed(c).attr("w:fill").filter(|f| *f != "auto").and_then(hex_or_name),
                "w:tblLook" => t.look = Some(c.to_xml().into()),
                "w:tblStyleRowBandSize" => t.row_band_size = c.int("w:val").unwrap_or(1).clamp(1, 64) as u8,
                "w:tblStyleColBandSize" => t.col_band_size = c.int("w:val").unwrap_or(1).clamp(1, 64) as u8,
                "w:tblpPr" => {
                    let anchor = |n: &str, text: AnchorRel, unsaid: AnchorRel| match c.attr(n) {
                        Some("page") => AnchorRel::Page,
                        Some("margin") => AnchorRel::Margin,
                        Some(_) => text,
                        None => unsaid,
                    };
                    let spec = |n: &str| {
                        c.attr(n).map(|v| match v {
                            "center" => PosAlign::Center,
                            "right" | "bottom" => PosAlign::End,
                            "inside" => PosAlign::Inside,
                            "outside" => PosAlign::Outside,
                            _ => PosAlign::Start,
                        })
                    };
                    let tw = |n: &str| c.int(n).unwrap_or(0) as i32;
                    t.float = Some(TableFloat {
                        x: tw("w:tblpX"),
                        y: tw("w:tblpY"),
                        x_align: spec("w:tblpXSpec"),
                        y_align: spec("w:tblpYSpec").filter(|_| c.attr("w:tblpYSpec") != Some("inline")),
                        h_anchor: anchor("w:horzAnchor", AnchorRel::Column, AnchorRel::Column),
                        // From the margin when it doesn't say (measured in Word).
                        v_anchor: anchor("w:vertAnchor", AnchorRel::Paragraph, AnchorRel::Margin),
                        dist: [tw("w:leftFromText"), tw("w:rightFromText"), tw("w:topFromText"), tw("w:bottomFromText")],
                    });
                }
                _ => {}
            }
        }
        t.no_overlap = e.child("w:tblOverlap").is_some_and(|o| o.attr("w:val") == Some("never"));
        // tblpPr stays in extra too, so it's written back as it was.
        t.extra = self.with_shading(e.extra_children(KNOWN), e);
        t
    }

    // ---- content ------------------------------------------------------------------------------

    fn read_blocks(&mut self, parent: &El, out: &mut Vec<Block>, fields: &mut FieldState, top: bool) {
        for e in parent.elements() {
            self.read_block_el(e, out, fields, top);
        }
    }

    fn read_block_el(&mut self, e: &El, out: &mut Vec<Block>, fields: &mut FieldState, top: bool) {
        match e.name.as_str() {
            "w:p" if holds_strays(e) => self.read_split_para(e, out, fields, top),
            "w:p" => {
                // A paragraph mark inside a field's instruction is hidden with it: this paragraph
                // carries on the one before, which keeps its own formatting (measured in Word).
                let joins = fields.in_instruction() && matches!(out.last(), Some(Block::Para(p)) if p.section.is_none());
                fields.block = top.then_some(out.len());
                if fields.depth > 0
                    && !fields.in_instruction()
                    && let Some(Block::Para(previous)) = out.last_mut()
                {
                    self.split_reference(Arc::make_mut(previous), fields);
                    fields.mark(Arc::make_mut(previous));
                }
                if fields.depth > 0 && !fields.result.is_empty() {
                    if let Some(Block::Para(previous)) = out.last_mut() {
                        let previous = Arc::make_mut(previous);
                        let props = fields.result_props.take().unwrap_or_default();
                        previous.insert_str(previous.len(), &std::mem::take(&mut fields.result), &props);
                    }
                }
                // (A text box in it has paragraphs too, and a section's end reads headers.)
                let before = std::mem::take(&mut self.pending_markers);
                let mut p = self.read_para(e, fields, top);
                self.pending_markers = before;
                fields.block = None;
                if let Some(ch) = self.pending_break.take() {
                    let props = p.runs.first().map(|r| r.props.clone()).unwrap_or_default();
                    p.insert_str(0, &ch.to_string(), &props);
                }
                if !self.pending_markers.is_empty() {
                    if fields.start.0 == fields.para {
                        fields.start.2 += self.pending_markers.len();
                    }
                    let mut markers: Vec<Marker> = self.pending_markers.drain(..).map(|kind| Marker { at: 0, kind }).collect();
                    markers.append(&mut p.markers);
                    p.markers = markers;
                }
                if joins && let Some(Block::Para(previous)) = out.last_mut() {
                    let base = previous.len();
                    if fields.start.0 == fields.para {
                        fields.start.1 += base;
                        fields.start.2 += previous.markers.len();
                    }
                    Arc::make_mut(previous).append(&p);
                    if let Some((block, at, _)) = &mut fields.begin
                        && *block == out.len()
                    {
                        (*block, *at) = (*block - 1, *at + base);
                    }
                    return;
                }
                out.push(Block::para(p));
            }
            "w:tbl" => {
                if fields.depth > 0
                    && !fields.in_instruction()
                    && fields.result.is_empty()
                    && let Some(Block::Para(previous)) = out.last_mut()
                {
                    fields.mark(Arc::make_mut(previous));
                }
                let brk = self.pending_break.take();
                if let Some(mut t) = self.read_table(e, fields) {
                    // A page break before a table starts the table on a new page.
                    if brk == Some(PAGE_BREAK)
                        && let Some(Block::Para(p)) = t.rows.first_mut().and_then(|r| r.cells.first_mut()).and_then(|c| c.blocks.first_mut())
                    {
                        Arc::make_mut(p).props.page_break_before = Some(true);
                    }
                    out.push(Block::Table(Arc::new(t)));
                }
            }
            "w:br" => {
                self.pending_break = Some(match e.attr("w:type") {
                    Some("page") => PAGE_BREAK,
                    Some("column") => COLUMN_BREAK,
                    _ => LINE_BREAK,
                });
            }
            // Content controls & customXml: read editable content and preserve wrapper metadata.
            "w:sdt" => {
                if let Some(c) = e.child("w:sdtContent")
                    && let Some((open, close)) = wrap_xml_tags(e)
                {
                    let start = out.len();
                    let bound = super::databind::bound_content(self.pkg, e, c);
                    self.read_blocks(bound.as_ref().unwrap_or(c), out, fields, top);
                    if out.len() > start {
                        out[start].push_sdt_open(open, close);
                        if let Some(last) = out.last_mut() {
                            last.inc_sdt_close();
                        }
                    }
                }
            }
            "w:customXml" => {
                if let Some((open, close)) = wrap_xml_tags(e) {
                    let start = out.len();
                    self.read_blocks(e, out, fields, top);
                    if out.len() > start {
                        out[start].push_sdt_open(open, close);
                        if let Some(last) = out.last_mut() {
                            last.inc_sdt_close();
                        }
                    }
                }
            }
            "w:ins" | "w:moveTo" => self.read_blocks(e, out, fields, top),
            _ => self.pending_markers.extend(marker_kind(e)),
        }
    }

    fn read_table(&mut self, e: &El, fields: &mut FieldState) -> Option<Table> {
        let props = e.child("w:tblPr").map(|p| self.read_tblpr(p)).unwrap_or_default();
        let grid = e.child("w:tblGrid").map(|g| g.children_named("w:gridCol").map(|c| c.int("w:w").unwrap_or(0) as i32).collect()).unwrap_or_default();
        let mut rows = Vec::new();
        // Collect rows with any enclosing row-level <w:sdt>/<w:customXml> wrapper boundaries. A
        // bound cell-level control yields the cell it shows. `marks` has the markers between them, each
        // with the number of the one it's before.
        fn collect_wrapped<'a>(pkg: &Package, parent: &'a El, target: &str, out: &mut Vec<(Cow<'a, El>, Option<Arc<SdtWrap>>)>, marks: &mut Vec<(usize, MarkerKind)>) {
            for c in parent.elements() {
                if c.name == target {
                    out.push((Cow::Borrowed(c), None));
                } else if let Some(m) = marker_kind(c) {
                    marks.push((out.len(), m));
                } else if matches!(c.name.as_str(), "w:sdt" | "w:customXml") {
                    let cont = if c.name == "w:sdt" {
                        match c.child("w:sdtContent") {
                            Some(sc) => sc,
                            None => continue,
                        }
                    } else {
                        c
                    };
                    let start = out.len();
                    let bound = match cont.child(target) {
                        Some(tc) if target == "w:tc" && c.name == "w:sdt" => super::databind::bound_cell(pkg, c, tc),
                        _ => None,
                    };
                    match bound {
                        Some(tc) => out.push((Cow::Owned(tc), None)),
                        None => collect_wrapped(pkg, cont, target, out, marks),
                    }
                    if out.len() > start
                        && let Some((open, close)) = wrap_xml_tags(c)
                    {
                        push_wrap_open(&mut out[start].1, open, close);
                        if let Some(last) = out.last_mut() {
                            inc_wrap_close(&mut last.1);
                        }
                    }
                }
            }
        }
        let mut row_els = Vec::new();
        let mut row_marks = Vec::new();
        collect_wrapped(self.pkg, e, "w:tr", &mut row_els, &mut row_marks);
        for (i, (tr, row_sdt)) in row_els.into_iter().enumerate() {
            self.pending_markers.extend(row_marks.extract_if(.., |m| m.0 <= i).map(|m| m.1));
            let mut rp = RowProps { sdt: row_sdt, sessions: Sessions::new(sessions(&tr, "Tr")), ..Default::default() };
            rp.align = tr.child("w:tblPrEx").and_then(|x| x.child("w:jc")).and_then(El::val).map(Align::parse_ooxml);
            rp.exceptions = tr.child("w:tblPrEx").filter(|x| x.elements().next().is_some()).map(|x| x.to_xml().into());
            rp.borders = tr.child("w:tblPrEx").and_then(|x| x.child("w:tblBorders")).map(|b| self.borders(b));
            if let Some(trpr) = tr.child("w:trPr") {
                for c in trpr.elements() {
                    match c.name.as_str() {
                        "w:ins" | "w:del" => {
                            let kind = if c.name == "w:ins" { RevKind::Insert } else { RevKind::Delete };
                            rp.revisions.push((revision(c, kind), c.to_xml().into()));
                        }
                        "w:trHeight" => {
                            let rule = match c.attr("w:hRule") {
                                Some("exact") => HeightRule::Exact,
                                Some("auto") => HeightRule::Auto,
                                _ => HeightRule::AtLeast,
                            };
                            rp.height = c.int("w:val").map(|v| (v as i32, rule));
                        }
                        "w:tblHeader" => rp.header = c.on(),
                        "w:cantSplit" => rp.cant_split = c.on(),
                        "w:cnfStyle" => rp.cnf_style = read_cnf_style(c),
                        "w:gridBefore" => rp.grid_before = c.int("w:val").unwrap_or(0).clamp(0, 63) as u16,
                        "w:gridAfter" => rp.grid_after = c.int("w:val").unwrap_or(0).clamp(0, 63) as u16,
                        "w:jc" => rp.align = c.val().map(Align::parse_ooxml),
                        "w:tblCellSpacing" if !matches!(c.attr("w:type"), Some("nil" | "auto")) => {
                            rp.cell_spacing = Some(c.int("w:w").unwrap_or(0) as i32);
                        }
                        _ => {}
                    }
                }
                // (`w:tblHeader` that's off stays there: it wins over the table style's.)
                let known = ["w:trHeight", "w:cantSplit", "w:ins", "w:del", "w:tblHeader"];
                rp.extra = trpr.extra_children(&known[..if rp.header { 5 } else { 4 }]);
            }
            let mut cells: Vec<Cell> = Vec::new();
            let mut tc_els = Vec::new();
            let mut cell_marks = Vec::new();
            collect_wrapped(self.pkg, &tr, "w:tc", &mut tc_els, &mut cell_marks);
            let mut merging = false;
            for (i, (tc, cell_sdt)) in tc_els.into_iter().enumerate() {
                self.pending_markers.extend(cell_marks.extract_if(.., |m| m.0 <= i).map(|m| m.1));
                let mut cp = CellProps { grid_span: 1, sdt: cell_sdt, ..Default::default() };
                if let Some(tcpr) = tc.child("w:tcPr") {
                    for c in tcpr.elements() {
                        match c.name.as_str() {
                            "w:tcW" => cp.width = read_width(c),
                            "w:gridSpan" => cp.grid_span = c.int("w:val").unwrap_or(1).clamp(1, 63) as u16,
                            "w:vMerge" => cp.v_merge = if c.val() == Some("restart") { VMerge::Restart } else { VMerge::Continue },
                            "w:tcBorders" => {
                                cp.borders = self.borders(c);
                                cp.diag_down = c.child("w:tl2br").and_then(|b| self.border(b));
                                cp.diag_up = c.child("w:tr2bl").and_then(|b| self.border(b));
                            }
                            "w:shd" => (cp.shading, cp.shade_pattern) = (self.cell_shading(c), shade_pattern(&self.themed(c))),
                            "w:vAlign" => {
                                cp.v_align = read_v_align(c);
                                cp.own_top = cp.v_align == VAlign::Top;
                            }
                            "w:textDirection" => {
                                cp.text_dir = match c.val() {
                                    // (`rl` and `lr` are the strict names.)
                                    Some("tbRl" | "rl") => TextDirection::TbRl,
                                    Some("tbRlV" | "rlV") => TextDirection::TbRlV,
                                    Some("btLr" | "lr") => TextDirection::BtLr,
                                    Some("tbLrV" | "lrV") => TextDirection::TbLr,
                                    _ => TextDirection::Horizontal,
                                }
                            }
                            "w:tcMar" => cp.margins = read_margins(c),
                            "w:cnfStyle" => cp.cnf_style = read_cnf_style(c),
                            "w:hideMark" => cp.hide_mark = c.on(),
                            _ => {}
                        }
                    }
                    cp.extra = self.with_shading(tcpr.extra_children(&["w:tcW", "w:gridSpan", "w:hMerge", "w:vMerge", "w:tcBorders", "w:shd", "w:vAlign", "w:textDirection", "w:tcMar"]), tcpr);
                }
                // `w:hMerge`: a restart spans the "continue" cells right after it. It keeps its own width,
                // margins and shading, and gets the last one's right border; the rest of theirs, contents
                // too, is dropped. With no restart before it, "continue" does nothing (measured in Word,
                // modes 11 to 15).
                let h_merge = tc.child("w:tcPr").and_then(|p| p.child("w:hMerge")).map(|m| m.val() == Some("restart"));
                if merging
                    && h_merge == Some(false)
                    && let Some(start) = cells.last_mut()
                {
                    start.props.grid_span = (start.props.grid_span + cp.grid_span).min(63);
                    start.props.borders.right = cp.borders.right;
                    if let Some(w) = cp.sdt {
                        let own = Arc::make_mut(start.props.sdt.get_or_insert_with(Default::default));
                        own.open.extend(w.open.iter().cloned());
                        own.close = own.close.saturating_add(w.close);
                    }
                    continue;
                }
                merging = h_merge == Some(true);
                let mut blocks = Vec::new();
                self.read_blocks(&tc, &mut blocks, fields, false);
                if !matches!(blocks.last(), Some(Block::Para(_))) {
                    blocks.push(Block::para(Paragraph::default()));
                }
                cells.push(Cell { props: cp, blocks });
            }
            self.pending_markers.extend(cell_marks.into_iter().map(|m| m.1));
            if cells.is_empty() {
                continue;
            }
            // The row's exceptions to the table's cell margins (`w:tblPrEx/w:tblCellMar`) apply to
            // its cells that don't set their own.
            if let Some(ex) = tr.child("w:tblPrEx").and_then(|x| x.child("w:tblCellMar")) {
                let m = read_margins(ex);
                for c in &mut cells {
                    let cm = &mut c.props.margins;
                    cm.top = cm.top.or(m.top);
                    cm.left = cm.left.or(m.left);
                    cm.bottom = cm.bottom.or(m.bottom);
                    cm.right = cm.right.or(m.right);
                }
            }
            rows.push(Row { props: rp, cells });
        }
        self.pending_markers.extend(row_marks.into_iter().map(|m| m.1));
        if rows.is_empty() {
            return None;
        }
        Some(Table { props, grid, rows, rev: next_rev() })
    }

    /// Marks where the outermost open `REF` or `PAGEREF` began in `previous`, when its result goes on
    /// in the next paragraph. What a nested one collected of its result stays there as text.
    fn split_reference(&mut self, previous: &mut Paragraph, fields: &mut FieldState) {
        let at = previous.len() as u32;
        let para = fields.para;
        let mut split = |instr: &str, props: Option<Arc<CharProps>>| {
            let n = self.split_refs.len() as u32;
            self.split_refs.push((instr.trim().into(), props.filter(|_| formats_by_instr(instr))));
            previous.markers.push(Marker { at, kind: MarkerKind::Raw(format!("{SPLIT_REF}{n}").into()) });
            Some(n)
        };
        if !fields.body || fields.split_ref.is_some() || fields.nested.iter().any(|n| n.split_ref.is_some()) {
        } else if is_reference(&fields.instr) {
            if !fields.spans_paragraphs && !fields.locked {
                fields.split_ref = split(&fields.instr, fields.instr_props.clone());
            }
        } else if let Some(n) = fields.nested.iter_mut().find(|n| n.collect && !n.locked && n.refreshed(para)) {
            n.split_ref = split(&n.instr, n.instr_props.clone());
        }
        for n in fields.nested.iter_mut().filter(|n| n.collect) {
            n.collect = false;
            let props = n.result_props.take().unwrap_or_default();
            previous.insert_str(previous.len(), &std::mem::take(&mut n.result), &props);
        }
    }

    /// Reads a paragraph with others (or tables) inside its text, as templates filled with whole
    /// paragraphs write. Word carries on with the inner one: what stood before it becomes its start,
    /// and it takes the outer one's direct formatting under its own, but not its style. Later inner
    /// ones stand alone, and the outer one ends as a paragraph of its own (measured in Word).
    fn read_split_para(&mut self, e: &El, out: &mut Vec<Block>, fields: &mut FieldState, top: bool) {
        let mut end = El::new(&e.name);
        end.attrs = e.attrs.clone();
        let around = self.enclosing.take().unwrap_or_default();
        let mut props = around.props.clone();
        if let Some(ppr) = e.child("w:pPr") {
            let mut own = self.read_ppr(ppr).0;
            own.style = None;
            props.merge_from(&own);
            end.children.push(Node::El(ppr.clone()));
        }
        self.enclosing = Some(Box::new(Enclosing { props, content: around.content }));
        let mut parts = Vec::new();
        split_strays(e, &mut parts);
        for part in parts {
            if matches!(part.name.as_str(), "w:p" | "w:tbl") {
                self.read_block_el(&part, out, fields, top);
            } else {
                self.enclosing.get_or_insert_default().content.children.push(Node::El(part));
            }
        }
        self.enclosing.get_or_insert_default().props = around.props;
        self.read_block_el(&end, out, fields, top);
    }

    fn read_para(&mut self, e: &El, fields: &mut FieldState, top: bool) -> Paragraph {
        let mut p = Paragraph::default();
        let enclosing = self.enclosing.take();
        p.sessions = Sessions::new(sessions(e, "RDefault"));
        let around = std::mem::replace(&mut self.seams, Seams { paragraph: p.sessions, ..Default::default() });
        if let Some(ppr) = e.child("w:pPr") {
            let (props, mark, _) = self.read_ppr(ppr);
            p.props = props;
            if let Some(m) = mark {
                p.mark = Arc::new(m);
            }
            if top && let Some(sp) = ppr.child("w:sectPr") {
                p.section = Some(Arc::new(self.read_section(sp)));
            }
        }
        if let Some(o) = &enclosing {
            let own = std::mem::replace(&mut p.props, o.props.clone());
            p.props.merge_from(&own);
        }
        if fields.in_result {
            fields.spans_paragraphs = true;
        }
        fields.para = fields.para.wrapping_add(1);
        let around_extents = std::mem::replace(&mut self.extents, Extents::new(e, fields.depth));
        if let Some(o) = &enclosing {
            self.read_inline(&o.content, &mut p, fields, None, &Arc::new(CharProps::default()));
        }
        self.read_inline(e, &mut p, fields, None, &Arc::new(CharProps::default()));
        self.extents = around_extents;
        p.normalize_runs();
        std::mem::replace(&mut self.seams, around).cut(&mut p);
        p.check();
        p
    }

    /// Reads paragraph content (runs, hyperlinks, fields, markers) into `p`.
    fn read_inline(&mut self, parent: &El, p: &mut Paragraph, fields: &mut FieldState, link: Option<&Link>, _base: &Arc<CharProps>) {
        let whole = std::ptr::from_ref(parent) as usize;
        for (i, e) in parent.children.iter().enumerate() {
            let Node::El(e) = e else { continue };
            let open = fields.depth > 0;
            match e.name.as_str() {
                "w:r" => {
                    if self.stretch.starts_at(e) {
                        self.seams.stretches.push(p.len());
                    }
                    self.read_run(e, p, fields, link)
                }
                // Outside a run (PHPWord writes breaks so) Word takes these as if in one of their own; it
                // ignores a tab, and doesn't open text (measured in Word).
                "w:br" | "w:sym" => {
                    let mut r = El::new("w:r");
                    r.children.push(Node::El(e.clone()));
                    self.read_run(&r, p, fields, link);
                }
                "w:hyperlink" => {
                    let rel = e.attr("r:id").and_then(|id| self.rel(id)).filter(|r| r.ty == REL_HYPERLINK);
                    let form = link_form(e, rel.map(|r| &*r.target));
                    let target: Option<Arc<str>> = match rel {
                        Some(r) => {
                            let mut t = r.target.clone();
                            if let Some(a) = e.attr("w:anchor") {
                                t.push('#');
                                t.push_str(a);
                            }
                            Some(t.into())
                        }
                        _ => e.attr("w:anchor").map(|a| format!("#{a}").into()),
                    };
                    let target = target.map(|t| Link::written(t, form));
                    self.read_inline(e, p, fields, target.as_ref().or(link), _base);
                }
                "w:fldSimple" => {
                    let instr = e.attr("w:instr").unwrap_or("").trim().to_owned();
                    if let Some(url) = hyperlink_instr(&instr) {
                        let instr = xml::escape(e.attr("w:instr").unwrap_or(""));
                        let form = LinkForm::Field(field_head(&instr, false).into());
                        self.read_inline(e, p, fields, Some(&Link::written(url.into(), Some(form))), _base);
                    } else if !instr.is_empty() {
                        // Its result is runs like any field's, so it's read as the characters it
                        // stands for.
                        let run = |name: &str, attrs: &[(&str, &str)], text: &str| {
                            let mut c = El::new(name);
                            c.attrs = attrs.iter().map(|&(n, v)| (n.into(), v.into())).collect();
                            c.children.push(Node::Text(text.into()));
                            let mut r = El::new("w:r");
                            r.children.push(Node::El(c));
                            r
                        };
                        let lock = e.attr("w:fldLock").unwrap_or("0");
                        self.read_run(&run("w:fldChar", &[("w:fldCharType", "begin"), ("w:fldLock", lock)], ""), p, fields, link);
                        if !open {
                            fields.began = Some((whole, i));
                        }
                        self.read_run(&run("w:instrText", &[], &instr), p, fields, link);
                        let separate = run("w:fldChar", &[("w:fldCharType", "separate")], "");
                        self.extents.closed.insert(std::ptr::from_ref(&separate) as usize, is_rich(e.elements(), true));
                        let marks = p.markers.len();
                        self.read_run(&separate, p, fields, link);
                        self.extents.closed.remove(&(std::ptr::from_ref(&separate) as usize));
                        let mark = p.markers.get_mut(marks..).and_then(|m| m.last_mut()).and_then(Marker::field_edge_mut);
                        let simple = mark.is_some();
                        if let Some(mark) = mark {
                            mark.xml = simple_field_tag(e).into();
                        }
                        self.read_inline(e, p, fields, link, _base);
                        let marks = p.markers.len();
                        self.read_run(&run("w:fldChar", &[("w:fldCharType", "end")], ""), p, fields, link);
                        if simple && let Some(end) = p.markers.get_mut(marks..).and_then(|m| m.last_mut()).and_then(Marker::field_edge_mut) {
                            end.xml = "</w:fldSimple>".into();
                        }
                    }
                }
                // Tracked changes: the runs inside carry the revision.
                "w:ins" | "w:moveTo" | "w:del" | "w:moveFrom" => {
                    let kind = if matches!(e.name.as_str(), "w:ins" | "w:moveTo") { RevKind::Insert } else { RevKind::Delete };
                    let saved = self.cur_rev.replace(revision(e, kind));
                    self.read_inline(e, p, fields, link, _base);
                    self.cur_rev = saved;
                }
                "w:dir" | "w:bdo" => {
                    // Word keeps them as the characters they stand for, and reads those alike.
                    let marks = match (e.name.as_str(), e.attr("w:val")) {
                        _ if !fields.as_text() => ["", ""],
                        ("w:dir", Some("rtl")) => ["\u{202B}", "\u{202C}"],
                        ("w:dir", _) => ["\u{202A}", "\u{202C}"],
                        (_, Some("rtl")) => ["\u{202E}", "\u{202C}"],
                        _ => ["\u{202D}", "\u{202C}"],
                    };
                    let props = Arc::new(CharProps { rev: self.cur_rev.clone(), ..Default::default() });
                    p.insert_str(p.len(), marks[0], &props);
                    self.read_inline(e, p, fields, link, _base);
                    p.insert_str(p.len(), marks[1], &props);
                }
                "w:smartTag" | "w:customXml" => {
                    let can_wrap = link.is_none() && self.cur_rev.is_none() && fields.as_text() && fields.link.is_none();
                    let open_fields = (fields.depth, fields.start);
                    if can_wrap && let Some((open, close)) = wrap_xml_tags(e) {
                        let id = self.next_wrap_id;
                        self.next_wrap_id = self.next_wrap_id.wrapping_add(1);
                        let m_idx = p.markers.len();
                        p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::WrapOpen { id, xml: open } });
                        self.read_inline(e, p, fields, link, _base);
                        if (fields.depth, fields.start) == open_fields {
                            p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::WrapClose { id, xml: close } });
                        } else {
                            p.markers.remove(m_idx);
                        }
                    } else {
                        self.read_inline(e, p, fields, link, _base);
                    }
                }
                "w:sdt" => {
                    if let Some(c) = e.child("w:sdtContent") {
                        let bound = super::databind::bound_inline(self.pkg, e, c);
                        let c = bound.as_ref().unwrap_or(c);
                        let can_wrap = link.is_none() && self.cur_rev.is_none() && fields.as_text() && fields.link.is_none();
                    let open_fields = (fields.depth, fields.start);
                        if can_wrap && let Some((open, close)) = wrap_xml_tags(e) {
                            let id = self.next_wrap_id;
                            self.next_wrap_id = self.next_wrap_id.wrapping_add(1);
                            let m_idx = p.markers.len();
                            p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::WrapOpen { id, xml: open } });
                            self.read_inline(c, p, fields, link, _base);
                            if (fields.depth, fields.start) == open_fields {
                                p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::WrapClose { id, xml: close } });
                            } else {
                                p.markers.remove(m_idx);
                            }
                        } else {
                            self.read_inline(c, p, fields, link, _base);
                        }
                    }
                }
                "m:oMath" | "m:oMathPara" => {
                    let at = p.len();
                    p.insert_object(at, Inline::Opaque(e.to_xml().into()), &Arc::default());
                }
                _ => {
                    if let Some(kind) = marker_kind(e) {
                        p.markers.push(Marker { at: p.len() as u32, kind });
                    }
                }
            }
            let done = self.finished.take();
            if e.name == "w:r" && fields.depth > 0 && (!open || done.is_some()) {
                fields.began = begins_field(e).then_some((whole, i));
            }
            if let Some(done) = done
                && done.began.0 == whole
                && done.start.0 == done.para
            {
                self.keep_whole(done, &parent.children[..=i], p, link);
            }
        }
    }

    /// Keeps the field that has just been read, if saving its result as a run of text would lose
    /// something. Its last run is the last of `nodes`.
    fn keep_whole(&mut self, done: Finished, nodes: &[Node], p: &Paragraph, link: Option<&Link>) {
        let nodes = &nodes[done.began.1..];
        let elements = || nodes.iter().filter_map(|n| if let Node::El(e) = n { Some(e) } else { None });
        let rich = match elements().next() {
            Some(e) if e.name == "w:fldSimple" => true,
            _ if !elements().last().is_some_and(ends_field) => return,
            _ => is_rich(elements(), false),
        };
        let (_, from, first_marker) = done.start;
        let Some(at) = p.len().checked_sub(OBJ.len_utf8()) else { return };
        let Some(Inline::Field(field)) = p.objects.last() else { return };
        // (Anything else in between would be text.)
        let Some(before) = p.text.get(from..at).filter(|t| t.chars().all(|c| c == OBJ)) else { return };
        let n = before.chars().count();
        let markers: Vec<Marker> = p.markers.get(first_marker..).unwrap_or_default().iter().map(|m| Marker { at: m.at.saturating_sub(from as u32), kind: m.kind.clone() }).collect();
        if !rich && n == 0 && markers.is_empty() {
            return;
        }
        let objects = p.objects[p.objects.len() - 1 - n..].iter().take(n).cloned();
        let objects = objects.enumerate().map(|(i, o)| (o, p.props_at(from + (i + 1) * OBJ.len_utf8()))).collect();
        let mut xml = String::new();
        elements().for_each(|e| e.write_to(&mut xml));
        let around = CharProps { link: link.map(|l| l.target.clone()), link_source: link.and_then(|l| l.source.clone()), rev: self.cur_rev.clone(), ..Default::default() };
        let whole = WholeField { xml: xml.into(), field: field.clone(), props: p.props_at(p.len()), around: Arc::new(around), objects, markers };
        self.field_sources.extend(done.source);
        if let Some(s) = self.field_sources.last_mut() {
            s.whole = Some(Box::new(whole));
        }
    }

    fn read_ruby(&mut self, e: &El) -> Ruby {
        let mut read = |name: &str| {
            let mut p = Paragraph::default();
            if let Some(c) = e.child(name) {
                let around = std::mem::take(&mut self.seams);
                self.read_inline(c, &mut p, &mut FieldState::default(), None, &Arc::default());
                std::mem::replace(&mut self.seams, around).cut(&mut p);
            }
            p
        };
        let (base, mut text) = (read("w:rubyBase"), read("w:rt"));
        let pr = e.child("w:rubyPr");
        let val = |name: &str| pr.and_then(|p| p.child(name)).and_then(|v| v.attr("w:val"));
        let half_points = |name: &str| val(name).and_then(|v| v.parse::<u16>().ok());
        // The reading's size wins over its runs', and it's raised by whole points, by a point less
        // than the base's size when that isn't given (measured in Word).
        if let Some(size) = half_points("w:hps") {
            for r in &mut text.runs {
                let c = Arc::make_mut(&mut r.props);
                (c.size, c.cs_size) = (Some(size), Some(size));
            }
        }
        let raise = half_points("w:hpsRaise").or_else(|| half_points("w:hpsBaseText").map(|v| v.saturating_sub(2))).unwrap_or(0) / 2;
        let align = match val("w:rubyAlign") {
            Some("distributeLetter") => RubyAlign::DistributeLetter,
            Some("distributeSpace") => RubyAlign::DistributeSpace,
            Some("left") => RubyAlign::Left,
            Some("right") => RubyAlign::Right,
            Some("rightVertical") => RubyAlign::RightVertical,
            _ => RubyAlign::Center,
        };
        Ruby { base, text, align, raise: raise.into(), source_xml: e.to_xml().into() }
    }

    /// Whether `instr` is a `STYLEREF` to a style the document doesn't have.
    fn no_style_to_refer_to(&self, instr: &str) -> bool {
        let Some((cmd, rest)) = instr.trim().split_once(char::is_whitespace) else { return false };
        let rest = rest.trim_start();
        let name = match rest.strip_prefix('"') {
            Some(r) => r.split('"').next(),
            None => rest.split_whitespace().next(),
        };
        // (A number stands for the heading of that level.)
        cmd.eq_ignore_ascii_case("STYLEREF") && name.is_some_and(|n| n.trim().parse::<u32>().is_err() && !self.style_names.contains(&n.trim().to_lowercase()))
    }

    fn read_run(&mut self, r: &El, p: &mut Paragraph, fields: &mut FieldState, link: Option<&Link>) {
        self.seams.run(r, p.len());
        self.read_run_content(r, p, fields, link);
        if fields.depth > 0 {
            fields.keep_source(r, &self.cur_rev);
        }
    }

    fn read_run_content(&mut self, r: &El, p: &mut Paragraph, fields: &mut FieldState, link: Option<&Link>) {
        let mut props = r.child("w:rPr").map(|rp| self.read_rpr(rp)).unwrap_or_default();
        if self.cur_rev.is_some() {
            props.rev = self.cur_rev.clone();
        }
        if let Some(l) = link.or(fields.link.as_ref()).or_else(|| fields.nested.iter().rev().find_map(|n| n.link.as_ref())) {
            props.link = Some(l.target.clone());
            props.link_source = l.source.clone();
            props.toc_link = fields.toc_result;
        }
        let props = Arc::new(props);
        // The custom footnote mark a `customMarkFollows` reference leaves for the run's next symbol.
        let mut custom_ref: Option<u32> = None;
        for c in r.elements() {
            // Complex fields: begin … instr … separate … result … end.
            match c.name.as_str() {
                "w:fldChar" => {
                    match c.attr("w:fldCharType") {
                        Some("begin") => {
                            fields.depth += 1;
                            if fields.depth == 1 {
                                let para = fields.para;
                                let block = fields.block;
                                let first = r.elements().find(|c| c.name != "w:rPr").is_some_and(|f| std::ptr::eq(f, c));
                                let source = first.then(String::new);
                                *fields = FieldState { depth: 1, in_instr: true, para, block, body: fields.body, form: c.child("w:ffData").map(|f| f.to_xml().into()), source, rev: self.cur_rev.clone(), start: (para, p.len(), p.markers.len()), ..Default::default() };
                                fields.begin = block.map(|b| (b, p.len(), props.clone()));
                                fields.locked = c.attr("w:fldLock").is_some_and(|v| matches!(v, "1" | "true" | "on"));
                            } else {
                                let para = fields.para;
                                let locked = c.attr("w:fldLock").is_some_and(|v| matches!(v, "1" | "true" | "on"));
                                fields.composed |= fields.in_instr;
                                // Among the text of a field that is marked, it can be too.
                                let markable = fields.as_text() && begins_field(r);
                                fields.nested.push(NestedField { in_instr: true, para, locked, source: markable.then(String::new), rev: self.cur_rev.clone(), ..Default::default() });
                            }
                        }
                        Some("separate") if fields.depth == 1 => {
                            fields.in_instr = false;
                            fields.in_result = true;
                            fields.separate_props = Some(props.clone());
                            let head = fields.head(r);
                            if let Some(url) = hyperlink_instr(&fields.instr) {
                                let form = self.cur_rev.is_none().then(|| LinkForm::Field(head.into()));
                                fields.link = Some(Link::written(url.into(), form));
                            } else if is_container_field(&fields.instr) || self.extents.left_open == Some(std::ptr::from_ref(r) as usize) && !is_reference(&fields.instr) || self.extents.stays_text(r, &fields.instr) {
                                fields.spans_paragraphs |= self.extents.left_open == Some(std::ptr::from_ref(r) as usize) && !is_container_field(&fields.instr);
                                // Keep it around its editable result: flattening a TOC on save
                                // would turn its links into ordinary styled hyperlinks on reopen.
                                fields.toc_result = fields.instr.split_whitespace().next().is_some_and(|cmd| cmd.eq_ignore_ascii_case("TOC"));
                                fields.marked = true;
                                p.markers.push(field_start(p.len(), &head, &fields.rev));
                            } else {
                                fields.source = Some(head);
                            }
                        }
                        Some("separate") => {
                            // Word refreshes a PAGEREF or REF inside a TOC or hyperlink: its result is a live field.
                            let kept = fields.marked || fields.link.is_some() || fields.spans_paragraphs || is_container_field(&fields.instr);
                            let linked = link.is_some() || fields.link.is_some();
                            let only = fields.nested.len() == 1;
                            let para = fields.para;
                            if let Some(n) = fields.nested.last_mut() {
                                n.in_instr = false;
                                let extent = self.extents.closed.get(&(std::ptr::from_ref(r) as usize));
                                n.collect = kept && only && n.refreshed(para) && extent != Some(&true);
                                let closes = r.elements().last().is_some_and(|l| std::ptr::eq(l, c));
                                if let Some(mut head) = n.source.take().filter(|s| closes && !n.collect && !s.contains(" r:")) {
                                    r.write_to(&mut head);
                                    let url = hyperlink_instr(&n.instr).filter(|_| extent.is_some() && !linked && self.cur_rev.is_none());
                                    if let Some(url) = url {
                                        n.link = Some(Link::written(url.into(), Some(LinkForm::Field(head.into()))));
                                    } else {
                                        n.marked = true;
                                        p.markers.push(field_start(p.len(), &head, &n.rev));
                                    }
                                }
                            }
                        }
                        Some("end") => {
                            if fields.depth == 1 {
                                // One without a result may still show something.
                                if fields.marked && !fields.instr.trim().is_empty() && !fields.spans_paragraphs && !is_container_field(&fields.instr) && fields.start.0 == fields.para
                                    && p.len() == fields.start.1 && p.markers.len() == fields.start.2 + 1
                                {
                                    let start = p.markers.pop().unwrap();
                                    fields.marked = false;
                                    fields.source = start.field_edge().map(|e| e.xml.to_string());
                                }
                                if fields.marked {
                                    let alone = r.elements().filter(|c| c.name != "w:rPr").count() == 1;
                                    let xml = if alone { r.to_xml().into() } else { FIELD_END.into() };
                                    p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::FieldEnd(FieldEdge { xml, rev: self.cur_rev.clone() }) });
                                }
                                if let Some(n) = fields.split_ref {
                                    p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::Raw(format!("{SPLIT_REF}{n}").into()) });
                                }
                                let kind = field_kind(fields.instr.trim());
                                let keep_text = fields.marked || fields.link.is_some() || fields.spans_paragraphs || is_container_field(&fields.instr);
                                // Word works these out whatever their result says.
                                if let Some(code) = fields.eq.take().filter(|_| !keep_text && EqField::is_one(&fields.instr)) {
                                    p.insert_object(p.len(), Inline::Eq(Arc::new(EqField { code })), &props);
                                } else if !keep_text && !fields.instr.trim().is_empty() {
                                    // An error message is set like the mark before the result.
                                    let new = if fields.button_props.is_some() {
                                        fields.button_props.take()
                                    } else if self.no_style_to_refer_to(&fields.instr) {
                                        fields.separate_props.take()
                                    } else {
                                        fields.instr_props.take().filter(|_| !fields.locked && formats_by_instr(&fields.instr))
                                    };
                                    let props = new.or(fields.result_props.take()).unwrap_or_else(|| props.clone());
                                    let at = p.len();
                                    let instr: Arc<str> = fields.instr.trim().into();
                                    let usual = fields.instr.strip_prefix(' ').and_then(|s| s.strip_suffix(' ')) == Some(&*instr);
                                    let head = fields.source.take().filter(|_| fields.composed && fields.in_result && fields.form.is_none() && fields.rev.is_none());
                                    let unusual = !(usual && fields.in_result && !fields.locked && head.is_none());
                                    if unusual || fields.began.is_some() {
                                        let source = FieldSource {
                                            instr: instr.clone(),
                                            written: std::mem::take(&mut fields.instr).into(),
                                            separated: fields.in_result,
                                            locked: fields.locked,
                                            head: head.map(Into::into),
                                            whole: None,
                                        };
                                        let source = if unusual {
                                            self.field_sources.push(source);
                                            None
                                        } else {
                                            Some(source)
                                        };
                                        self.finished = fields.began.map(|began| Finished { start: fields.start, para: fields.para, began, source });
                                    }
                                    p.insert_object(
                                        at,
                                        Inline::Field(Field { kind, instr, result: std::mem::take(&mut fields.result).into(), form: fields.form.clone() }),
                                        &props,
                                    );
                                }
                                let para = fields.para;
                                *fields = FieldState { para, body: fields.body, ..Default::default() };
                            } else {
                                fields.depth = fields.depth.saturating_sub(1);
                                let kept = fields.in_result && (fields.marked || fields.link.is_some() || fields.spans_paragraphs || is_container_field(&fields.instr));
                                let only = fields.nested.len() == 1;
                                let n = fields.nested.pop();
                                if let Some(n) = n.as_ref().and_then(|n| n.split_ref) {
                                    p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::Raw(format!("{SPLIT_REF}{n}").into()) });
                                }
                                let alone = r.elements().filter(|c| c.name != "w:rPr").count() == 1;
                                let marker = match &n {
                                    Some(n) if n.marked => Some(MarkerKind::FieldEnd(FieldEdge { xml: if alone { r.to_xml().into() } else { FIELD_END.into() }, rev: self.cur_rev.clone() })),
                                    // (One without a result, as an index entry is.)
                                    Some(n) if n.in_instr && alone && !(kept && only && n.refreshed(fields.para)) => n.source.as_ref().filter(|s| !s.contains(" r:")).map(|s| {
                                        p.markers.push(field_start(p.len(), s, &n.rev));
                                        MarkerKind::FieldEnd(FieldEdge { xml: r.to_xml().into(), rev: self.cur_rev.clone() })
                                    }),
                                    _ => None,
                                };
                                p.markers.extend(marker.map(|kind| Marker { at: p.len() as u32, kind }));
                                if let Some(n) = n
                                    // (Without a separator it never had a result.)
                                    && (n.collect || n.in_instr && kept && only && n.refreshed(fields.para))
                                {
                                    let at = p.len();
                                    let new = n.instr_props.filter(|_| formats_by_instr(&n.instr));
                                    let rprops = new.or(n.result_props).unwrap_or_else(|| props.clone());
                                    if rprops.rev.is_none() {
                                        p.insert_object(at, Inline::Field(Field { kind: FieldKind::Other, instr: n.instr.trim().into(), result: n.result.into(), form: None }), &rprops);
                                    } else {
                                        // Tracked changes keep their text (struck through or underlined) as text.
                                        p.insert_str(at, &n.result, &rprops);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                "w:instrText" | "w:delInstrText" => {
                    if fields.depth == 1 && fields.in_instr {
                        if c.name == "w:delInstrText" && fields.rev.is_none() {
                            continue;
                        }
                        let text = c.text();
                        fields.instr.push_str(&text);
                        if !text.trim().is_empty() {
                            fields.instr_props.get_or_insert_with(|| props.clone());
                            // The model has one style per field. Use the label's when
                            // it is uniform, even if the command was split.
                            let mut words = fields.instr.split_whitespace();
                            if words.next().is_some_and(|w| w.eq_ignore_ascii_case("MACROBUTTON") || w.eq_ignore_ascii_case("GOTOBUTTON"))
                                && words.nth(1).is_some()
                            {
                                let prefix = &fields.instr[..fields.instr.len() - text.len()];
                                if prefix.split_whitespace().nth(2).is_none() {
                                    fields.button_props = Some(props.clone());
                                } else if fields.button_props.as_ref() != Some(&props) {
                                    fields.button_props = None;
                                }
                            }
                        }
                        // (Its name comes in one piece, or `E` first.)
                        if fields.eq.is_some() || "eq".starts_with(&fields.instr.trim().to_ascii_lowercase()) || EqField::is_one(&fields.instr) {
                            let code = fields.eq.get_or_insert_default();
                            code.insert_str(code.len(), &text, &props);
                        }
                    } else if let Some(n) = fields.nested.last_mut()
                        && n.in_instr
                    {
                        let text = c.text();
                        n.instr.push_str(&text);
                        if !text.trim().is_empty() {
                            n.instr_props.get_or_insert_with(|| props.clone());
                        }
                    }
                    continue;
                }
                _ => {}
            }
            if fields.depth > 0 && fields.in_instr {
                continue;
            }
            if fields.nested.last().is_some_and(|n| n.in_instr) {
                continue;
            }
            // Result text of a simple, single-paragraph field is collected into the field object;
            // hyperlinks and multi-paragraph fields (TOC) keep their result as ordinary text.
            let collect = fields.depth > 0 && fields.in_result && !fields.marked && fields.link.is_none() && !fields.spans_paragraphs && !is_container_field(&fields.instr);
            let nested_collect = fields.nested.last().is_some_and(|n| n.collect);
            let push_text = |p: &mut Paragraph, s: &str, fields: &mut FieldState| {
                if nested_collect {
                    if let Some(n) = fields.nested.last_mut() {
                        n.result.push_str(s);
                        n.result_props.get_or_insert_with(|| props.clone());
                    }
                } else if collect {
                    fields.result.push_str(s);
                    fields.result_props.get_or_insert_with(|| props.clone());
                } else {
                    let at = p.len();
                    p.insert_str(at, s, &props);
                }
            };
            match c.name.as_str() {
                // A custom mark written as text (the symbol form is read above).
                "w:t" if custom_ref.is_some() => {
                    let id = custom_ref.take().unwrap_or_default();
                    self.custom_marks.push((id, run_text(c).into()));
                }
                "w:t" | "w:delText" => {
                    let mut text = run_text(c);
                    // Glyphs of a symbol font given by their private codes, much as `w:sym` gives them.
                    if text.contains(|c| ('\u{F020}'..='\u{F0FF}').contains(&c))
                        && let Some(font) = [&props.fonts.h_ansi, &props.fonts.ascii].into_iter().flatten().find_map(|f| match f {
                            FontRef::Name(n) if quire_model::symbols::is_symbol_font(n) => Some(n),
                            _ => None,
                        })
                    {
                        let glyph = |c| Some(c).filter(|c| *c >= '\u{F020}').and_then(|c| quire_model::symbols::symbol_to_unicode(font, c)).unwrap_or(c);
                        if !collect && !nested_collect {
                            for ch in text.chars() {
                                let symbol = ('\u{F020}'..='\u{F0FF}').contains(&ch).then(|| Arc::new(Symbol { font: font.clone(), code: ch as u16, text: true }));
                                p.insert_str(p.len(), glyph(ch).encode_utf8(&mut [0; 4]), &symbol.map_or_else(|| props.clone(), |s| Arc::new(CharProps { symbol: Some(s), ..(*props).clone() })));
                            }
                            continue;
                        }
                        text = text.chars().map(glyph).collect();
                    }
                    push_text(p, &text, fields)
                }
                "w:tab" => push_text(p, "\t", fields),
                "w:ruby" => {
                    let ruby = self.read_ruby(c);
                    if collect || nested_collect {
                        push_text(p, &ruby.base.plain_text(), fields);
                    } else {
                        let at = p.len();
                        p.insert_object(at, Inline::Ruby(Arc::new(ruby)), &props);
                    }
                }
                // Positional tabs keep their XML (alignment, base, leader); layout reads it. So does Word 6's
                // page number, which isn't shown.
                "w:ptab" | "w:pgNum" if !collect => {
                    let at = p.len();
                    p.insert_object(at, Inline::Opaque(c.to_xml().into()), &props);
                }
                "w:ptab" => push_text(p, "\t", fields),
                "w:br" => {
                    let ch = match c.attr("w:type") {
                        Some("page") => PAGE_BREAK,
                        Some("column") => COLUMN_BREAK,
                        _ => LINE_BREAK,
                    };
                    let clear = match c.attr("w:clear") {
                        Some("all") => Some([true, true]),
                        Some("left") => Some([true, false]),
                        Some("right") => Some([false, true]),
                        _ => None,
                    };
                    if clear.is_some() && ch == LINE_BREAK && !collect && !nested_collect {
                        let at = p.len();
                        p.insert_str(at, "\n", &Arc::new(CharProps { clear, ..(*props).clone() }));
                        continue;
                    }
                    push_text(p, &ch.to_string(), fields);
                }
                "w:cr" => push_text(p, "\n", fields),
                "w:noBreakHyphen" => push_text(p, "\u{2011}", fields),
                "w:softHyphen" => push_text(p, "\u{00AD}", fields),
                "w:sym" if custom_ref.is_some() => {
                    let id = custom_ref.take().unwrap_or_default();
                    let mark = c.attr("w:char").and_then(|h| u32::from_str_radix(h, 16).ok()).map(|v| {
                        // Symbol fonts map into the private use area F0xx.
                        let v = if (0xF000..=0xF0FF).contains(&v) { v - 0xF000 } else { v };
                        let raw = char::from_u32(v).unwrap_or('\u{25A1}');
                        c.attr("w:font").and_then(|f| quire_model::symbols::symbol_to_unicode(f, raw)).unwrap_or(raw)
                    });
                    if let Some(ch) = mark {
                        self.custom_marks.push((id, ch.to_string().into()));
                    }
                }
                "w:sym" => {
                    let code = c.attr("w:char").and_then(|h| u32::from_str_radix(h, 16).ok());
                    let ch = code.map(|v| {
                        // Symbol fonts map into the private use area F0xx. A code with no Unicode character
                        // stays there: its glyph isn't the letter of that number.
                        let raw = char::from_u32(v).unwrap_or('\u{25A1}');
                        // A Symbol or Wingdings glyph as the Unicode character it draws; its blank isn't
                        // a space to Word, which gives it a line of its font's height.
                        c.attr("w:font").and_then(|f| quire_model::symbols::symbol_to_unicode(f, raw)).map_or(raw, |c| if c == ' ' { '\u{A0}' } else { c })
                    });
                    if let Some(ch) = ch {
                        match c.attr("w:font") {
                            // In its own font, whose widths and height it keeps.
                            Some(font) if !collect && !nested_collect => {
                                let at = p.len();
                                let symbol = Arc::new(Symbol { font: font.into(), code: code.unwrap_or(0) as u16, text: false });
                                p.insert_str(at, &ch.to_string(), &Arc::new(CharProps { symbol: Some(symbol), ..(*props).clone() }));
                            }
                            _ => push_text(p, &ch.to_string(), fields),
                        }
                    }
                }
                "w:drawing" => {
                    let at = p.len();
                    if drawing_hidden(c) {
                        p.insert_object(at, Inline::Opaque(c.to_xml().into()), &props);
                    } else if let Some(img) = self.read_drawing(c) {
                        p.insert_object(at, Inline::Image(img), &props);
                    } else if let Some(sh) = self.read_shape_drawing(c, c) {
                        p.insert_object(at, Inline::Shape(Arc::new(sh)), &props);
                    } else {
                        p.insert_object(at, Inline::Opaque(c.to_xml().into()), &props);
                    }
                }
                "mc:AlternateContent" => {
                    // ECMA-376 Part 3 §10.2.1: pick the first mc:Choice whose Required prefixes
                    // we understand, otherwise mc:Fallback; always preserve the full
                    // mc:AlternateContent XML on the resulting object for lossless round-trip.
                    let chosen = c
                        .children_named("mc:Choice")
                        .find(|ch| {
                            ch.attr("Requires").is_some_and(|req| {
                                req.split_whitespace().all(|tok| {
                                    matches!(
                                        tok,
                                        "wps" | "wpg" | "wpc" | "w14" | "wp14" | "a14" | "w" | "a" | "wp" | "pic" | "m" | "c"
                                    )
                                })
                            })
                        });
                    let fallback = c.child("mc:Fallback");
                    let mut read_branch = |branch: &El| -> Option<Inline> {
                        if let Some(d) = branch.find("w:drawing") {
                            if drawing_hidden(d) {
                                return Some(Inline::Opaque(c.to_xml().into()));
                            }
                            if let Some(mut img) = self.read_drawing(d) {
                                img.source_xml = Some(c.to_xml().into());
                                return Some(Inline::Image(img));
                            }
                            if let Some(sh) = self.read_shape_drawing(d, c) {
                                return Some(Inline::Shape(Arc::new(sh)));
                            }
                        }
                        if let Some(mut img) = self.read_vml_picture(branch) {
                            img.source_xml = Some(c.to_xml().into());
                            return Some(Inline::Image(img));
                        }
                        self.note_vml_types(branch);
                        if let Some(mut sh) = Self::read_vml_textpath(branch, &self.vml_types) {
                            sh.source_xml = c.to_xml().into();
                            return Some(Inline::Shape(Arc::new(sh)));
                        }
                        if let Some(mut sh) = self.read_vml_shape(branch) {
                            sh.source_xml = c.to_xml().into();
                            return Some(Inline::Shape(Arc::new(sh)));
                        }
                        None
                    };
                    let obj = chosen
                        .and_then(&mut read_branch)
                        .or_else(|| fallback.and_then(&mut read_branch))
                        .unwrap_or_else(|| Inline::Opaque(c.to_xml().into()));
                    let at = p.len();
                    p.insert_object(at, obj, &props);
                }
                // One that only defines shape types is nothing on the page, not even an empty line's
                // height beside an object (measured in Word).
                "w:pict" if !collect && !nested_collect && c.elements().all(|e| e.name == "v:shapetype") => {
                    self.note_vml_types(c);
                    let own = r.child("w:rPr").map(El::to_xml).unwrap_or_default();
                    p.markers.push(Marker { at: p.len() as u32, kind: MarkerKind::Raw(format!("<w:r>{own}{}</w:r>", c.to_xml()).into()) });
                }
                "w:pict" | "w:object" => {
                    let at = p.len();
                    self.note_vml_types(c);
                    match self.read_vml_picture(c) {
                        Some(img) => p.insert_object(at, Inline::Image(img), &props),
                        None => match Self::read_vml_textpath(c, &self.vml_types).or_else(|| self.read_vml_shape(c)) {
                            Some(sh) => p.insert_object(at, Inline::Shape(Arc::new(sh)), &props),
                            None => p.insert_object(at, Inline::Opaque(c.to_xml().into()), &props),
                        },
                    }
                }
                "w:footnoteReference" => {
                    let at = p.len();
                    let id = c.int("w:id").unwrap_or(0) as u32;
                    // A custom mark follows in this run (a symbol): it stands in for the number, in its
                    // own font.
                    let mut props = props.clone();
                    if c.attr("w:customMarkFollows").is_some_and(|v| v == "1" || v == "true") {
                        custom_ref = Some(id);
                        let mark = r.elements().skip_while(|e| !std::ptr::eq(*e, c)).nth(1).filter(|e| e.name == "w:sym");
                        if let Some((font, code)) = mark.and_then(|m| m.attr("w:font").zip(m.attr("w:char"))).filter(|(f, _)| quire_model::symbols::is_symbol_font(f)) {
                            Arc::make_mut(&mut props).symbol = Some(Arc::new(Symbol { font: font.into(), code: u16::from_str_radix(code, 16).unwrap_or(0), text: false }));
                        }
                    }
                    p.insert_object(at, Inline::FootnoteRef(id), &props);
                }
                "w:endnoteReference" => {
                    let at = p.len();
                    p.insert_object(at, Inline::EndnoteRef(c.int("w:id").unwrap_or(0) as u32), &props);
                }
                "w:separator" | "w:continuationSeparator" => {
                    let at = p.len();
                    p.insert_object(at, Inline::Opaque(c.to_xml().into()), &props);
                }
                "w:commentReference" => {
                    let at = p.len();
                    p.insert_object(at, Inline::CommentRef(c.int("w:id").unwrap_or(0) as u32), &props);
                }
                "w:footnoteRef" | "w:endnoteRef" => {
                    let mark = match self.in_note {
                        Some(id) if c.local() == "footnoteRef" => Inline::FootnoteRef(id),
                        Some(id) => Inline::EndnoteRef(id),
                        None => Inline::Opaque(c.to_xml().into()),
                    };
                    let at = p.len();
                    p.insert_object(at, mark, &props);
                }
                _ => {}
            }
        }
    }

    /// Remembers the VML shape types `c` defines.
    fn note_vml_types(&mut self, c: &El) {
        let mut types = Vec::new();
        c.find_all("v:shapetype", &mut types);
        for t in types {
            if let Some(id) = t.attr("id") {
                self.vml_types.insert(id.to_owned(), t.clone());
            }
        }
    }

    /// The id of a VML shape's type. Only `v:shape` has one: Word ignores it on the others, like
    /// `v:rect` (measured in Word).
    fn vml_type(shape: &El) -> Option<&str> {
        shape.attr("type").filter(|_| shape.name == "v:shape").map(|t| t.trim_start_matches('#'))
    }

    /// A VML shape's type number: its own `o:spt`, its type's, or the one in a built-in type's
    /// name (`_x0000_t75` is a picture).
    fn vml_spt(&self, shape: &El) -> Option<i64> {
        shape.int("o:spt").or_else(|| {
            let id = Self::vml_type(shape)?;
            self.vml_types.get(id).and_then(|t| t.int("o:spt")).or_else(|| id.strip_prefix("_x0000_t")?.parse().ok())
        })
    }

    /// A VML shape's own attribute, or its shape type's.
    fn vml_attr<'e>(&'e self, shape: &'e El, name: &str) -> Option<&'e str> {
        shape.attr(name).or_else(|| self.vml_types.get(Self::vml_type(shape)?)?.attr(name))
    }

    /// Whether a VML shape is `filled` or `stroked`. Without a word from it or its type it is,
    /// except the built-in picture type (measured in Word).
    fn vml_on(&self, shape: &El, name: &str) -> bool {
        match self.vml_attr(shape, name) {
            Some(v) => !(v == "f" || v.eq_ignore_ascii_case("false")),
            None => self.vml_spt(shape) != Some(75),
        }
    }

    /// The ends and corners of a VML outline, its own or its type's. Rectangles and ovals have
    /// corners of their own (measured in Word).
    fn vml_pen(el: &El, types: &HashMap<String, El>) -> LinePen {
        let own = el.child("v:stroke");
        let part = |name: &str| own.and_then(|s| s.attr(name)).or_else(|| types.get(Self::vml_type(el)?)?.child("v:stroke")?.attr(name));
        let cap = match part("endcap") {
            Some("round") => PenEnd::Round,
            Some("square") => PenEnd::Sharp,
            _ => PenEnd::Flat,
        };
        let join = match (el.local(), part("joinstyle")) {
            ("rect", _) => PenEnd::Sharp,
            ("oval", _) => PenEnd::Round,
            (_, Some("miter")) => PenEnd::Sharp,
            (_, Some("bevel")) => PenEnd::Flat,
            _ => PenEnd::Round,
        };
        LinePen { cap, join, old: true }
    }

    fn vml_outline(&self, el: &El) -> Option<PictureOutline> {
        let parse_dash = |v: Option<&str>| -> LineDash {
            match v.unwrap_or("").to_ascii_lowercase().as_str() {
                "dot" | "1 3" => LineDash::Dot,
                "dash" | "4 3" => LineDash::Dash,
                "dashdot" | "4 3 1 3" => LineDash::DashDot,
                "longdash" | "8 3" => LineDash::LongDash,
                "longdashdot" | "8 3 1 3" => LineDash::LongDashDot,
                "longdashdotdot" | "8 3 1 3 1 3" => LineDash::LongDashDotDot,
                "shortdot" | "1 1" => LineDash::SysDot,
                "shortdash" | "3 1" => LineDash::SysDash,
                "shortdashdot" | "3 1 1 1" => LineDash::SysDashDot,
                "shortdashdotdot" | "3 1 1 1 1 1" => LineDash::SysDashDotDot,
                _ => LineDash::Solid,
            }
        };
        let stroke_el = el.child("v:stroke");
        let stroked = self.vml_on(el, "stroked")
            && !stroke_el.and_then(|s| s.attr("on")).is_some_and(|v| v == "f" || v.eq_ignore_ascii_case("false"));
        if !stroked {
            return None;
        }
        let rgb = stroke_el.and_then(|s| s.attr("color")).or_else(|| self.vml_attr(el, "strokecolor")).and_then(vml_color).unwrap_or(0);
        let alpha = (stroke_el.and_then(|s| s.attr("opacity")).and_then(vml_fraction).unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u32;
        let width = stroke_el
            .and_then(|s| s.attr("weight"))
            .or_else(|| self.vml_attr(el, "strokeweight"))
            .and_then(units::parse_length_twips)
            .map(units::twips_to_pt)
            .unwrap_or(0.75);
        let pen = Self::vml_pen(el, &self.vml_types);
        Some(PictureOutline { color: rgb << 8 | alpha, width, dash: parse_dash(stroke_el.and_then(|s| s.attr("dashstyle"))), pen })
    }

    /// A VML picture (`w:pict` or an OLE object's preview in `w:object`): a `v:shape` with
    /// `v:imagedata`. Kept verbatim for saving; positioned shapes become floating images.
    fn read_vml_picture(&mut self, c: &El) -> Option<Image> {
        self.note_vml_types(c);
        let shape = c.find("v:shape").or_else(|| c.find("v:rect"))?;
        if vml_hidden(shape) {
            return None;
        }
        // A picture inside a textbox belongs to its own shape, with its own dimensions.
        let data = shape.child("v:imagedata")?;
        let rid = data.attr("r:id").or_else(|| data.attr("o:relid")).or_else(|| data.attr("r:pict"))?;
        let media = self.media_for(rid)?;
        let media = self.ole_print_media(c, &media).unwrap_or(media);
        let style: Vec<(String, String)> = shape
            .attr("style")
            .unwrap_or("")
            .split(';')
            .filter_map(|kv| kv.split_once(':'))
            .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
            .collect();
        let get = |k: &str| style.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let len = |k: &str| get(k).and_then(units::parse_length_twips).map(units::twips_to_emu);
        let cx = len("width").or_else(|| c.int("w:dxaOrig").filter(|&v| v > 0).map(|v| units::twips_to_emu(v as i32)))?;
        let cy = len("height").or_else(|| c.int("w:dyaOrig").filter(|&v| v > 0).map(|v| units::twips_to_emu(v as i32)))?;
        let anchor = vml_anchor(shape, &style, 0, 0);
        let alt = shape.attr("alt").or_else(|| data.attr("o:title")).filter(|s| !s.is_empty()).map(Into::into);
        // Crops are fractions, or 1/65536ths with an "f" suffix.
        let crop = ["cropleft", "croptop", "cropright", "cropbottom"].map(|n| {
            let v = data.attr(n).unwrap_or("0").trim();
            let f = match v.strip_suffix('f') {
                Some(n) => n.parse::<f32>().map(|n| n / 65536.0),
                None => v.parse::<f32>(),
            };
            f.unwrap_or(0.0).clamp(-1.0, 0.99)
        });
        // Picture settings: gain and black level (washed out), greyscale.
        let gain = data.attr("gain").and_then(|v| match v.strip_suffix('f') {
            Some(n) => n.parse::<f32>().ok().map(|n| n / 65536.0),
            None => v.parse::<f32>().ok(),
        });
        let black = data.attr("blacklevel").and_then(|v| match v.strip_suffix('f') {
            Some(n) => n.parse::<f32>().ok().map(|n| n / 65536.0),
            None => v.parse::<f32>().ok(),
        });
        // Word strokes floating type-75 pictures outside their box, but ignores the
        // same stroke on inline pictures (measured in modes 12 and 15).
        let outline = anchor.as_ref().filter(|_| self.vml_spt(shape) == Some(75)).and_then(|_| self.vml_outline(shape));
        let back = self.vml_on(shape, "filled").then(|| self.vml_attr(shape, "fillcolor").and_then(vml_color)).flatten().map(Rgb);
        let adjust = ImageAdjust { transparency: 0.0, vml: true, back, outline, shadow: shape.child("v:shadow").and_then(|s| vml_shadow(s, 0xFFFFFF, 0.0)), bright: black.map_or(0.0, |b| (b * 2.0).clamp(-1.0, 1.0)), contrast: gain.map_or(0.0, |g| if g > 1.0 { 1.0 - 1.0 / g } else { (g - 1.0).max(-1.0) }), gray: data.attr("grayscale").is_some_and(|v| v == "t" || v == "true"), duotone: None, ..Default::default() };
        Some(Image { media, cx, cy, xfrm: [0, 0], effect: [0, 0, 0, 0], alt, crop, adjust, anchor, source_xml: Some(c.to_xml().into()) })
    }

    /// VML WordArt (`v:textpath`), as Word's classic watermarks are made: text stretched over
    /// the shape, turned by its rotation, in its fill colour faded by the fill's opacity. Kept
    /// verbatim for saving.
    fn read_vml_textpath(c: &El, types: &HashMap<String, El>) -> Option<Drawing> {
        let shape = c.find("v:shape").filter(|_| c.find("v:group").is_none())?;
        if vml_hidden(shape) {
            return None;
        }
        let style = vml_css(shape.attr("style"));
        let get = |k: &str| style.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let len = |k: &str| get(k).and_then(units::parse_length_twips).map(units::twips_to_emu);
        let (cx, cy) = (len("width")?, len("height")?);
        let mut part = Self::vml_textpath_part(shape, types, cx, cy)?;
        // Without a position it's in line with the text.
        let anchor = vml_anchor(shape, &style, 0, 0);
        // In line, it takes the room of its outline and shadow; trimmed, at least a pixel left of
        // and above it (measured in Word).
        let mut pad = [0.0; 4];
        if let Some(path) = &part.effects.text_path {
            let half = part.line_w / 2.0;
            let least = if path.trim { 0.75f32.max(half) } else { half };
            pad = [least, least, half, half];
            if let Some(s) = &part.effects.shadow {
                let (w, h) = (units::emu_to_pt(cx), units::emu_to_pt(cy));
                let half = if s.outline { half } else { 0.0 };
                for (x, y) in [(-half, -half), (w + half, -half), (-half, h + half), (w + half, h + half)] {
                    let [x, y] = s.transform_point(x, y, w, h);
                    pad = [pad[0].max(-x), pad[1].max(-y), pad[2].max(x - w), pad[3].max(y - h)];
                }
            }
        }
        let rot = part.rot;
        for (p, t) in pad.iter_mut().zip(vml_turned(&mut part, rot, cx, cy, anchor.is_none())) {
            *p += t;
        }
        Some(Drawing { cx, cy, anchor, parts: vec![part], chart_data: None, pad, source_xml: c.to_xml().into() })
    }

    /// A shape `cx`×`cy` EMUs large whose text is WordArt, filling a drawing's box.
    fn vml_textpath_part(shape: &El, types: &HashMap<String, El>, cx: units::Emu, cy: units::Emu) -> Option<ShapePart> {
        let tp = shape.find("v:textpath")?;
        let string = tp.attr("string").filter(|s| !s.trim().is_empty())?;
        // Word ignores a single trailing line break in v:textpath/@string (measured in Word).
        let string = string.strip_suffix("\r\n").or_else(|| string.strip_suffix(['\r', '\n'])).unwrap_or(string);
        let style = vml_css(shape.attr("style"));
        let get = |k: &str| style.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        // Degrees, or 1/65536ths with an "fd" suffix.
        let rot = get("rotation").and_then(|r| match r.strip_suffix("fd") {
            Some(n) => n.trim().parse::<f32>().ok().map(|v| v / 65536.0),
            None => r.trim().parse::<f32>().ok(),
        });
        let frac = |v: &str| match v.trim().strip_suffix('f') {
            Some(n) => n.parse::<f32>().ok().map(|n| n / 65536.0),
            None => v.trim().parse::<f32>().ok(),
        };
        let opacity = shape.find("v:fill").and_then(|f| f.attr("opacity")).and_then(frac).unwrap_or(1.0).clamp(0.0, 1.0);
        let off = |v: Option<&str>| v.is_some_and(|v| v == "f" || v.eq_ignore_ascii_case("false"));
        let rgb = vml_color(shape.attr("fillcolor").unwrap_or("white")).unwrap_or(0);
        let fade = |shift: u32| (((rgb >> shift) & 0xFF) as f32 * opacity + 255.0 * (1.0 - opacity)).round() as u32;
        // A picture fill (a texture, `v:fill r:id`) isn't drawn on WordArt: the text is outlined
        // in its stroke colour (black by default) over the page.
        let outlined = shape.find("v:fill").is_some_and(|f| f.attr("r:id").is_some());
        // (Unfilled, only its outline is drawn.)
        let filled = !outlined && !off(shape.attr("filled")) && !off(shape.find("v:fill").and_then(|f| f.attr("on")));
        let color = if outlined {
            let stroke = shape.find("v:stroke").and_then(|s| s.attr("color")).or_else(|| shape.attr("strokecolor"));
            stroke.and_then(vml_color).unwrap_or(0)
        } else {
            fade(16) << 16 | fade(8) << 8 | fade(0)
        };
        let tstyle = vml_css(tp.attr("style"));
        let tget = |k: &str| tstyle.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let font = tget("font-family").map(|f| f.replace("&quot;", "").trim_matches(['"', '\'', ' ']).to_owned()).filter(|f| !f.is_empty()).unwrap_or_else(|| "Arial".into());
        // Text goes between or along the lines of its type's path. What the type says of its text
        // holds for the shape's too: an arch's is kerned and fills it (measured in Word).
        let own = Self::vml_type(shape).and_then(|id| types.get(id));
        let spt = own.and_then(|t| t.int("o:spt")).or_else(|| Self::vml_type(shape)?.strip_prefix("_x0000_t")?.parse().ok());
        let builtin = super::wordart::shape_type(spt.unwrap_or(136));
        let ty = own.filter(|t| t.attr("path").is_some()).or(builtin.as_ref());
        let lines = vml_path(shape, ty).filter(|g| matches!(g, Geom::Paths(p) if p.iter().any(|p| p.2.contains(['L', 'C'])))).or_else(|| vml_path(builtin.as_ref()?, None))?;
        let ty_tp = own.and_then(|t| t.child("v:textpath")).or_else(|| builtin.as_ref()?.child("v:textpath"));
        let ty_style = vml_css(ty_tp.and_then(|t| t.attr("style")));
        let yes = |v: Option<&str>| v.is_some_and(|v| matches!(v, "t" | "true" | "True" | "1"));
        let says = |k: &str| tget(k).or_else(|| ty_style.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()));
        let text_path = Some(Arc::new(TextPath {
            lines,
            fit: yes(tp.attr("fitpath").or_else(|| ty_tp?.attr("fitpath"))),
            trim: yes(tp.attr("trim").or_else(|| ty_tp?.attr("trim"))),
            align: match says("v-text-align") {
                Some("left") => Align::Left,
                Some("right") => Align::Right,
                Some("justify" | "letter-justify" | "stretch-justify") => Align::Justify,
                _ => Align::Center,
            },
            spacing: says("v-text-spacing").and_then(frac).filter(|s| *s > 0.0).unwrap_or(1.0),
        }));
        let kern = yes(says("v-text-kern"));
        // Word outlines VML WordArt unless `stroked="f"` or `v:stroke on="f"` (0.75pt black default; measured in Word).
        let stroke = shape.find("v:stroke");
        let gradient = shape.find("v:fill").filter(|_| filled).and_then(|f| vml_gradient(f, (color << 8) | 255, cx as f32 / cy.max(1) as f32));
        let stroked = !outlined && !off(shape.attr("stroked")) && !off(stroke.and_then(|s| s.attr("on")));
        let text_stroke = stroked.then(|| TextStroke {
            width: stroke.and_then(|s| s.attr("weight")).or_else(|| shape.attr("strokeweight")).and_then(units::parse_length_twips).map_or(9_525, |w| units::twips_to_emu(w) as u32),
            color: Some(Rgb(stroke.and_then(|s| s.attr("color")).or_else(|| shape.attr("strokecolor")).and_then(vml_color).unwrap_or(0))),
            alpha: 1.0,
            gradient: None,
            pen: TextPen::default(),
        });
        let text_shadow = shape.find("v:shadow").filter(|sh| sh.attr("on").is_some_and(|v| v == "t" || v.eq_ignore_ascii_case("true"))).map(|sh| {
            let (dx, dy) = sh.attr("offset").map_or((2.0f32, 2.0f32), |off| {
                let mut it = off.split(',').map(|s| units::parse_length_twips(s).map(units::twips_to_pt));
                let dx = it.next().flatten().unwrap_or(2.0);
                let dy = it.next().flatten().unwrap_or(2.0);
                (dx, dy)
            });
            // `text_effects` scales `TextShadow::dist` by 0.62 (for w14:shadow), while VML
            // `v:shadow` offsets at full distance (2pt,2pt default; measured in Word).
            TextShadow {
                dist: (dx.hypot(dy) / 0.62 * 12_700.0).round() as u32,
                dir: dy.atan2(dx).to_degrees().rem_euclid(360.0),
                blur: 0,
                color: Rgb(sh.attr("color").and_then(vml_color).unwrap_or(0x808080)),
                alpha: sh.attr("opacity").and_then(frac).unwrap_or(1.0).clamp(0.0, 1.0),
            }
        });
        let line_w = text_stroke.as_ref().map_or(0.0, |s: &TextStroke| s.width as f32 / 12_700.0);
        let line = text_stroke.as_ref().and_then(|s| s.color).or(outlined.then_some(Rgb(color))).map(|c| c.0 << 8 | 0xFF);
        let line_w = if outlined { 0.75 } else { line_w };
        let shadow = shape.find("v:shadow").and_then(|s| vml_shadow(s, rgb, line_w));
        let (gradient, gradient_blend) = gradient.map_or((None, GradientBlend::default()), |(g, b)| (Some(g), b));
        let props = CharProps {
            fonts: Fonts::all(&font),
            size: Some(tget("font-size").and_then(units::parse_length_twips).map_or(72, |s| (s / 10).max(2) as u16)),
            kern: kern.then_some(1),
            color: Some(Color::Rgb(Rgb(color))),
            bold: tget("font-weight").map(|w| w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600)),
            italic: tget("font-style").map(|s| s == "italic"),
            outline: outlined.then_some(true),
            text_stroke,
            text_shadow,
            ..Default::default()
        };
        let mut para = Paragraph::new(&string.replace('\r', ""), Arc::new(props));
        para.mark = para.runs.first().map_or_else(Arc::default, |r| r.props.clone());
        para.props.align = Some(Align::Center);
        para.props.space_before = Some(0);
        para.props.space_after = Some(0);
        para.props.line = Some(LineSpacing::Multiple(1.0));
        let text = vec![Block::para(para)];
        Some(ShapePart {
            rect: [0.0, 0.0, 1.0, 1.0],
            rot: rot.unwrap_or(0.0),
            flip_h: get("flip").is_some_and(|f| f.contains('x')),
            flip_v: get("flip").is_some_and(|f| f.contains('y')),
            geom: Geom::Paths(Vec::new()),
            fill: filled.then_some(rgb << 8 | (opacity * 255.0).round() as u32),
            line,
            line_w,
            image: None,
            text,
            insets: [0.0; 4],
            v_align: VAlign::Center,
            fit_text: true,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: ShapeEffects { gradient, gradient_blend, shadow, text_path, pen: Self::vml_pen(shape, types), ..Default::default() },
        })
    }

    /// Legacy VML shapes, lines, groups, and text boxes (`v:rect`, `v:roundrect`, `v:oval`,
    /// `v:line`, `v:shape`, `v:group` inside `w:pict`). Kept verbatim in `source_xml` for lossless
    /// round-trip while rendering geometry, fill/stroke/dash/arrows, and `v:textbox/w:txbxContent`.
    fn read_vml_shape(&mut self, c: &El) -> Option<Drawing> {
        self.note_vml_types(c);
        fn css_get<'a>(style: &'a [(String, String)], k: &str) -> Option<&'a str> {
            style.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
        }
        let css_emu = |style: &[(String, String)], k: &str| {
            css_get(style, k).and_then(units::parse_length_twips).map(units::twips_to_emu)
        };
        let parse_frac = vml_fraction;
        let parse_rot = |style: &[(String, String)]| -> f32 {
            css_get(style, "rotation")
                .and_then(|r| match r.strip_suffix("fd") {
                    Some(n) => n.trim().parse::<f32>().ok().map(|v| v / 65536.0),
                    None => r.trim().parse::<f32>().ok(),
                })
                .unwrap_or(0.0)
        };
        let parse_arrow = |v: Option<&str>| -> ArrowEnd {
            match v.unwrap_or("").to_ascii_lowercase().as_str() {
                "block" => ArrowEnd::Triangle,
                "classic" => ArrowEnd::Stealth,
                "open" => ArrowEnd::Open,
                "diamond" => ArrowEnd::Diamond,
                "oval" => ArrowEnd::Oval,
                _ => ArrowEnd::None,
            }
        };

        let parse_pair_emu = |s: &str| -> Option<(i64, i64)> {
            let (a, b) = s.split_once(',')?;
            Some((
                units::twips_to_emu(units::parse_length_twips(a.trim())?),
                units::twips_to_emu(units::parse_length_twips(b.trim())?),
            ))
        };
        let parse_pair_f32 = |s: &str| -> Option<(f32, f32)> {
            let (a, b) = s.split_once(',')?;
            Some((a.trim().parse::<f32>().ok()?, b.trim().parse::<f32>().ok()?))
        };
        // VML `coordorigin` allows omitting either axis (e.g. `,1440` or `1440,` or `7329`),
        // defaulting omitted halves to 0 (measured in Word).
        let parse_vml_origin = |s: &str| -> Option<(f32, f32)> {
            let coord = |v: &str| {
                let v = v.trim();
                if v.is_empty() { Some(0.0) } else { v.parse::<f32>().ok() }
            };
            let s = s.trim();
            if let Some((a, b)) = s.split_once(',') {
                Some((coord(a)?, coord(b)?))
            } else {
                Some((coord(s)?, 0.0))
            }
        };

        // Canonical O(2) orientation `(rot_deg, flip_h, flip_v)` representing `R(rot) * F(fh, fv)`,
        // matching `geom::part_contours` (which flips before rotating). Word's VML applies rotation
        // before flip (`F * R(rot)`); since a single-axis flip reverses rotation direction,
        // `F * R(rot) = R(-rot) * F` when `fh ^ fv`.
        let vml_orient = |rot: f32, fh: bool, fv: bool| -> (f32, bool, bool) {
            (if fh ^ fv { -rot } else { rot }, fh, fv)
        };

        // Helper closure building one ShapePart from a VML leaf element (`v:rect`, `v:oval`, etc.).
        let build_part = |this: &mut Self, el: &El, rect: [f32; 4], (box_w, box_h): (f32, f32), line_flip_h: bool, line_flip_v: bool| -> ShapePart {
            let aspect = box_w / box_h.max(1e-3);
            let style = vml_css(el.attr("style"));
            let css_rot = parse_rot(&style);
            let css_flip = css_get(&style, "flip").unwrap_or("");
            let (rot, flip_h, flip_v) = compose_orient(
                vml_orient(css_rot, css_flip.contains('x'), css_flip.contains('y')),
                (0.0, line_flip_h, line_flip_v),
            );
            let is_line = el.name == "v:line";

            let geom = match el.name.as_str() {
                "v:rect" => Geom::Preset("rect".into(), Vec::new()),
                "v:oval" => Geom::Preset("ellipse".into(), Vec::new()),
                "v:line" => Geom::Preset("line".into(), Vec::new()),
                "v:roundrect" => {
                    let frac = el.attr("arcsize").and_then(parse_frac).unwrap_or(0.2).clamp(0.0, 0.5);
                    Geom::Preset("roundRect".into(), vec![("adj".into(), (frac * 100_000.0).round() as i64)])
                }
                // A text box, whose type has the outline of a rectangle.
                _ if el.attr("path").is_none() && this.vml_spt(el) == Some(202) => Geom::Preset("rect".into(), Vec::new()),
                _ => {
                    let st = Self::vml_type(el).and_then(|id| this.vml_types.get(id));
                    vml_path(el, st).unwrap_or_else(|| {
                        let s = crate::officeart::Shape {
                            kind: this.vml_spt(el).unwrap_or(1) as u16,
                            adj: vml_adjs(el, st),
                            ..Default::default()
                        };
                        crate::officeart::geom(&s, box_w * rect[2], box_h * rect[3])
                    })
                }
            };

            let fill_el = el.child("v:fill");
            // A picture fills the shape only when its type says how (measured in Word).
            let (image, picture) = fill_el.and_then(|f| this.vml_picture_fill(f)).unzip();
            let filled = !is_line
                && this.vml_on(el, "filled")
                && !fill_el.and_then(|f| f.attr("on")).is_some_and(|v| v == "f" || v.eq_ignore_ascii_case("false"));
            let image = image.filter(|_| filled);
            let fill = if filled && image.is_none() {
                let rgb = fill_el
                    .and_then(|f| f.attr("color"))
                    .or_else(|| this.vml_attr(el, "fillcolor"))
                    .and_then(vml_color)
                    .unwrap_or(0xFFFFFF);
                let alpha = (fill_el.and_then(|f| f.attr("opacity")).and_then(parse_frac).unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u32;
                Some((rgb << 8) | alpha)
            } else {
                None
            };

            let stroke_el = el.child("v:stroke");
            let outline = this.vml_outline(el);
            let line = outline.map(|o| o.color);
            let line_w = outline.map_or(0.0, |o| o.width);
            let [head_end, tail_end] = ["startarrow", "endarrow"].map(|a| parse_arrow(stroke_el.and_then(|s| s.attr(a))));
            let arrow_size = |arrow: &str| {
                let size = |of: &str| match stroke_el.and_then(|s| s.attr(&format!("{arrow}{of}"))) {
                    Some("short" | "narrow") => 0,
                    Some("long" | "wide") => 2,
                    _ => 1,
                };
                ArrowSize { len: size("length"), width: size("width") }
            };
            // Lines with arrows are at least 1pt wide (measured in Word).
            let arrows = (head_end, tail_end) != (ArrowEnd::None, ArrowEnd::None);
            let line_w = if line.is_some() && arrows { line_w.max(1.0) } else { line_w };

            let shadow = el.child("v:shadow").and_then(|s| vml_shadow(s, fill.map_or(0xFFFFFF, |f| f >> 8), line_w));
            let (gradient, blend) = fill_el.and_then(|f| vml_gradient(f, fill?, aspect * rect[2] / rect[3].max(f32::EPSILON))).unzip();
            let mut auto_fit_height = false;
            let mut link = None;

            let mut text = Vec::new();
            let mut insets = vml_insets("");
            let mut v_align = VAlign::Top;
            let mut text_rot = 0.0;
            let mut east_upright = false;
            if let Some(tb) = el.child("v:textbox") {
                if let Some(ins) = tb.attr("inset") {
                    insets = vml_insets(ins);
                }
                let tb_style = vml_css(tb.attr("style"));
                link = el.attr("id").map(|id| {
                    let next = css_get(&tb_style, "mso-next-textbox").and_then(|n| n.strip_prefix('#')).unwrap_or("");
                    Arc::new(TextLink { id: id.into(), next: next.into() })
                });
                auto_fit_height = css_get(&tb_style, "mso-fit-shape-to-text")
                    .is_some_and(|v| v.eq_ignore_ascii_case("t") || v.eq_ignore_ascii_case("true"));
                if let Some(va) = css_get(&tb_style, "v-text-anchor").or_else(|| css_get(&style, "v-text-anchor")) {
                    v_align = match va {
                        "middle" => VAlign::Center,
                        "bottom" => VAlign::Bottom,
                        _ => VAlign::Top,
                    };
                }
                // Vertical text: `mso-layout-flow-alt` wins over `layout-flow` (vertical is
                // top-to-bottom).
                let flow = css_get(&tb_style, "mso-layout-flow-alt").or_else(|| css_get(&tb_style, "layout-flow"));
                text_rot = match flow {
                    Some("bottom-to-top") => 270.0,
                    Some("vertical" | "top-to-bottom" | "vertical-ideographic") => 90.0,
                    _ => 0.0,
                };
                east_upright = flow == Some("vertical-ideographic");
                if let Some(content) = tb.child("w:txbxContent") {
                    let mut fs = FieldState::default();
                    this.read_blocks(content, &mut text, &mut fs, false);
                }
            }

            let effects = ShapeEffects {
                warp_adj: Vec::new(),
                gradient,
                gradient_blend: blend.unwrap_or_default(),
                gradient_path: None,
                text_path: None,
                line_dash: outline.map_or(LineDash::Solid, |o| o.dash),
                pen: outline.map_or_else(Default::default, |o| o.pen),
                dashes: None,
                head_end,
                tail_end,
                head_size: arrow_size("startarrow"),
                tail_size: arrow_size("endarrow"),
                glow: None,
                shadow,
                auto_fit_height,
                picture: picture.unwrap_or_default(),
                rule: None,
                link,
                on_side: false,
                canvas: None,
                lines_rightwards: false,
                east_upright,
                upright: Upright::WithInsets,
                clip: None,
                text_rect: None,
                ink: None,
            };

            ShapePart {
                rect,
                rot,
                flip_h,
                flip_v,
                geom,
                fill,
                line,
                line_w,
                image,
                text,
                insets,
                v_align,
                fit_text: false,
                no_wrap: css_get(&style, "mso-wrap-style") == Some("none"),
                text_rot,
                warp: None,
                effects,
            }
        };

        // 1. VML group (`v:group`) containing multiple child shapes.
        if let Some(grp) = c.elements().find(|ch| ch.name == "v:group") {
            if vml_hidden(grp) {
                return None;
            }
            let style = vml_css(grp.attr("style"));
            let (cx, cy) = (css_emu(&style, "width")?, css_emu(&style, "height")?);
            if cx <= 0 || cy <= 0 {
                return None;
            }
            let (ox, oy) = grp.attr("coordorigin").and_then(parse_vml_origin).unwrap_or((0.0, 0.0));
            let (sw, sh) = grp.attr("coordsize").and_then(parse_pair_f32).unwrap_or((21600.0, 21600.0));
            let (sw, sh) = (sw.max(1.0), sh.max(1.0));
            let (gw0, gh0) = (cx as f32, cy as f32);
            let gflip = css_get(&style, "flip").unwrap_or("");
            let root_orient = vml_orient(parse_rot(&style), gflip.contains('x'), gflip.contains('y'));
            // Children, and groups inside groups, in document order (z-order). Each group carries
            // its transformed centre and unrotated physical size in the outer group's EMU space,
            // its `[coordorigin, coordsize]` box, and its accumulated canonical O(2) orientation.
            let mut parts = Vec::new();
            let mut stack: Vec<(&El, (f32, f32), (f32, f32), [f32; 4], (f32, bool, bool))> = Vec::new();
            stack.extend(
                grp.elements()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .map(|ch| (ch, (gw0 / 2.0, gh0 / 2.0), (gw0, gh0), [ox, oy, sw, sh], root_orient)),
            );
            while let Some((el, (gcx, gcy), (gw, gh), [dox, doy, dsw, dsh], orient)) = stack.pop() {
                if vml_hidden(el) {
                    continue;
                }
                if el.name == "v:group" {
                    let cstyle = vml_css(el.attr("style"));
                    let fnum = |k: &str| css_get(&cstyle, k).and_then(|v| v.trim_end_matches("px").parse::<f32>().ok());
                    let (cox, coy) = el.attr("coordorigin").and_then(parse_vml_origin).unwrap_or((0.0, 0.0));
                    let (csw, csh) = el.attr("coordsize").and_then(parse_pair_f32).unwrap_or((dsw, dsh));
                    let (csw, csh) = (csw.max(1.0), csh.max(1.0));
                    let (cl, ct) = (fnum("left").unwrap_or(dox), fnum("top").unwrap_or(doy));
                    let (cw_u, ch_u) = (fnum("width").unwrap_or(csw), fnum("height").unwrap_or(csh));
                    let lcx = ((cl + cw_u / 2.0 - dox) / dsw - 0.5) * gw;
                    let lcy = ((ct + ch_u / 2.0 - doy) / dsh - 0.5) * gh;
                    let (dx, dy) = apply_orient(orient, lcx, lcy);
                    let child_center = (gcx + dx, gcy + dy);
                    let child_size = ((cw_u / dsw * gw).abs(), (ch_u / dsh * gh).abs());
                    let cflip = css_get(&cstyle, "flip").unwrap_or("");
                    let child_orient = compose_orient(orient, vml_orient(parse_rot(&cstyle), cflip.contains('x'), cflip.contains('y')));
                    stack.extend(
                        el.elements()
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .map(|ch| (ch, child_center, child_size, [cox, coy, csw, csh], child_orient)),
                    );
                    continue;
                }
                if !matches!(el.name.as_str(), "v:rect" | "v:roundrect" | "v:oval" | "v:line" | "v:shape") {
                    continue;
                }
                let mut part = if el.name == "v:line" {
                    let (x1, y1) = el.attr("from").and_then(parse_pair_f32).unwrap_or((dox, doy));
                    let (x2, y2) = el.attr("to").and_then(parse_pair_f32).unwrap_or((dox + dsw, doy));
                    let lx1 = ((x1 - dox) / dsw - 0.5) * gw;
                    let ly1 = ((y1 - doy) / dsh - 0.5) * gh;
                    let lx2 = ((x2 - dox) / dsw - 0.5) * gw;
                    let ly2 = ((y2 - doy) / dsh - 0.5) * gh;
                    let (dx, dy) = apply_orient(orient, (lx1 + lx2) / 2.0, (ly1 + ly2) / 2.0);
                    let (pcx, pcy) = (gcx + dx, gcy + dy);
                    let rw = (lx2 - lx1).abs() / gw0;
                    let rh = (ly2 - ly1).abs() / gh0;
                    let r = [pcx / gw0 - rw / 2.0, pcy / gh0 - rh / 2.0, rw, rh];
                    build_part(self, el, r, (units::emu_to_pt(cx), units::emu_to_pt(cy)), lx2 < lx1, ly2 < ly1)
                } else {
                    let cstyle = vml_css(el.attr("style"));
                    let fnum = |k: &str| css_get(&cstyle, k).and_then(|v| v.trim_end_matches("px").parse::<f32>().ok());
                    let lx = fnum("left").unwrap_or(dox);
                    let ly = fnum("top").unwrap_or(doy);
                    let w = fnum("width").unwrap_or(dsw);
                    let h = fnum("height").unwrap_or(dsh);
                    let lcx = ((lx + w / 2.0 - dox) / dsw - 0.5) * gw;
                    let lcy = ((ly + h / 2.0 - doy) / dsh - 0.5) * gh;
                    let (dx, dy) = apply_orient(orient, lcx, lcy);
                    let (pcx, pcy) = (gcx + dx, gcy + dy);
                    let rw = ((w / dsw * gw).abs() / gw0).max(0.0);
                    let rh = ((h / dsh * gh).abs() / gh0).max(0.0);
                    let r = [pcx / gw0 - rw / 2.0, pcy / gh0 - rh / 2.0, rw, rh];
                    let size = ((w / dsw * gw).abs() as units::Emu, (h / dsh * gh).abs() as units::Emu);
                    match Self::vml_textpath_part(el, &self.vml_types, size.0, size.1) {
                        Some(part) => ShapePart { rect: r, ..part },
                        None => build_part(self, el, r, (units::emu_to_pt(cx), units::emu_to_pt(cy)), false, false),
                    }
                };
                let (rot, flip_h, flip_v) = compose_orient(orient, (part.rot, part.flip_h, part.flip_v));
                part.rot = rot;
                part.flip_h = flip_h;
                part.flip_v = flip_v;
                parts.push(part);
            }
            if parts.is_empty() {
                return None;
            }
            let anchor = vml_anchor(grp, &style, 0, 0);
            let pad = vml_turned(&mut parts[0], root_orient.0, cx, cy, anchor.is_none());
            return Some(Drawing { cx, cy, anchor, parts, chart_data: None, pad, source_xml: c.to_xml().into() });
        }

        // 2. Standalone VML shape (`v:rect`, `v:roundrect`, `v:oval`, `v:line`, `v:shape`).
        let shape = c
            .elements()
            .find(|ch| matches!(ch.name.as_str(), "v:rect" | "v:roundrect" | "v:oval" | "v:line" | "v:shape"))?;
        if vml_hidden(shape) {
            return None;
        }
        let style = vml_css(shape.attr("style"));
        let on = |k: &str| shape.attr(k).is_some_and(|v| matches!(v, "t" | "true" | "1"));
        if on("o:hr") && css_get(&style, "position") != Some("absolute") {
            // A horizontal rule's width is its share of the paragraph's, all of it if not given; its
            // style's only counts when that's 0. Its height is 50pt if not given, and there's 2.5pt
            // of room above and below it (measured in Word).
            let share = shape.attr("o:hrpct").and_then(|v| v.parse::<f32>().ok()).map_or(1.0, |v| (v / 1000.0).min(1.0));
            let rule = HorizontalRule {
                share: (share > 0.0).then_some(share),
                align: match shape.attr("o:hralign") {
                    Some("center") => Align::Center,
                    Some("right") => Align::Right,
                    _ => Align::Left,
                },
                shaded: on("o:hrstd") && !on("o:hrnoshade"),
            };
            let cx = css_emu(&style, "width").unwrap_or(0).max(0);
            let cy = css_emu(&style, "height").unwrap_or(50 * 12_700).max(0);
            let mut part = build_part(self, shape, [0.0, 0.0, 1.0, 1.0], (units::emu_to_pt(cx), units::emu_to_pt(cy)), false, false);
            part.effects.rule = Some(rule);
            return Some(Drawing { cx, cy, anchor: None, parts: vec![part], chart_data: None, pad: [0.0, 2.5, 0.0, 2.5], source_xml: c.to_xml().into() });
        }
        let (cx, cy, extra_x, extra_y, flip_h, flip_v) = if shape.name == "v:line" {
            let (x1, y1) = shape.attr("from").and_then(parse_pair_emu).unwrap_or((0, 0));
            let (x2, y2) = shape.attr("to").and_then(parse_pair_emu)?;
            let w = (x2 - x1).abs();
            let h = (y2 - y1).abs();
            (w, h, x1.min(x2), y1.min(y2), x2 < x1, y2 < y1)
        } else {
            // 50pt if it's not given, and the other way from its position on if it's negative
            // (measured in Word).
            let [cx, cy] = ["width", "height"].map(|k| css_emu(&style, k).unwrap_or(50 * 12_700));
            if cx == 0 && cy == 0 {
                return None;
            }
            (cx.abs(), cy.abs(), cx.min(0), cy.min(0), cx < 0, cy < 0)
        };
        let anchor = vml_anchor(shape, &style, extra_x, extra_y);
        let mut part = build_part(self, shape, [0.0, 0.0, 1.0, 1.0], (units::emu_to_pt(cx), units::emu_to_pt(cy)), flip_h, flip_v);
        let mut pad = if anchor.as_ref().is_some_and(|a| a.wrap != Wrap::None) { outline_pad(&part) } else { [0.0; 4] };
        let rot = part.rot;
        for (p, t) in pad.iter_mut().zip(vml_turned(&mut part, rot, cx, cy, anchor.is_none())) {
            *p += t;
        }
        Some(Drawing { cx, cy, anchor, parts: vec![part], chart_data: None, pad, source_xml: c.to_xml().into() })
    }

    fn dml_image_fill(&mut self, sp_pr: Option<&El>) -> Option<Arc<str>> {
        if let Some(pattern) = sp_pr?.child("a:pattFill") {
            return self.dml_pattern(pattern);
        }
        let blip = sp_pr?.child("a:blipFill")?.child("a:blip")?;
        self.media_for(blip.attr("r:embed").or_else(|| blip.attr("r:link"))?)
    }

    /// The tile of an `a:pattFill`: black on white where it doesn't give its colours.
    fn dml_pattern(&mut self, fill: &El) -> Option<Arc<str>> {
        use super::pattern;
        let color = |k: &str, none: u32| fill.child(k).and_then(|c| self.dml_color(c, None)).unwrap_or(none);
        let (preset, fore, back) = (fill.attr("prst").unwrap_or("pct5"), color("a:fgClr", 0xFF), color("a:bgClr", 0xFFFFFFFF));
        let name: Arc<str> = format!("{}{preset}-{fore:08x}-{back:08x}.png", pattern::PREFIX).into();
        if !self.media.iter().any(|m| m.name == name) {
            let data = pattern::tile(preset, fore, back)?;
            self.media.push(Media { name: name.clone(), mime: "image/png".into(), data: data.into() });
        }
        Some(name)
    }

    /// How an `a:blipFill` or `a:pattFill` fills its shape.
    fn dml_picture(&self, fill: &El) -> PictureFill {
        if fill.local() == "pattFill" {
            let tile = PictureTile { size: [super::pattern::SIZE; 2], at: [0.0; 2], by: [0.0; 2], on_page: true };
            return PictureFill { tile: Some(tile), upright: true, ..Default::default() };
        }
        let share = |e: &El, k: &str| e.int(k).map_or(0.0, |v| v as f32 / 100_000.0);
        let sides = |e: Option<&El>| e.map_or([0.0; 4], |e| ["l", "t", "r", "b"].map(|k| share(e, k)));
        let blip = fill.child("a:blip");
        let rid = blip.and_then(|b| b.attr("r:embed").or_else(|| b.attr("r:link")));
        let tile = fill.child("a:tile").zip(rid.and_then(|r| self.picture_size(r))).map(|(t, (w, h))| {
            let scale = |k: &str| t.int(k).map_or(1.0, |v| v as f32 / 100_000.0);
            let size = [w * scale("sx"), h * scale("sy")];
            let algn = t.attr("algn").unwrap_or("tl");
            let at = [
                if algn.ends_with('l') { 0.0 } else if algn.ends_with('r') && algn != "ctr" { 1.0 } else { 0.5 },
                if algn.starts_with('t') { 0.0 } else if algn.starts_with('b') { 1.0 } else { 0.5 },
            ];
            let by = |k: &str| t.int(k).map_or(0.0, |v| units::emu_to_pt(v));
            PictureTile { size, at, by: [by("tx") - at[0] * size[0], by("ty") - at[1] * size[1]], on_page: false }
        });
        PictureFill {
            inset: sides(fill.child("a:stretch").and_then(|s| s.child("a:fillRect"))),
            crop: sides(fill.child("a:srcRect")),
            tile: tile.filter(|t| t.size[0] > 0.1 && t.size[1] > 0.1),
            upright: matches!(fill.attr("rotWithShape"), Some("0" | "false")),
            transparency: blip.and_then(|b| b.child("a:alphaModFix")).and_then(|a| a.int("amt")).map_or(0.0, |v| (1.0 - v as f32 / 100_000.0).clamp(0.0, 1.0)),
        }
    }

    /// The picture of a `v:fill`, and how it fills the shape: `frame` stretches it, `tile`
    /// repeats it at its own size from the shape's corner (measured in Word).
    fn vml_picture_fill(&mut self, fill: &El) -> Option<(Arc<str>, PictureFill)> {
        let rid = fill.attr("r:id")?;
        let on = |k: &str| fill.attr(k).is_some_and(|v| v == "t" || v.eq_ignore_ascii_case("true"));
        let pair = |k: &str| fill.attr(k).and_then(|v| v.split_once(','));
        let tile = match fill.attr("type")? {
            "frame" => None,
            "tile" => {
                let (w, h) = self.picture_size(rid)?;
                let len = |v: &str| units::parse_length_twips(v.trim()).map(units::twips_to_pt);
                let size = pair("size").and_then(|(w, h)| Some([len(w)?, len(h)?])).filter(|s| s[0] > 0.1 && s[1] > 0.1).unwrap_or([w, h]);
                let share = |k: &str| pair(k).map_or([0.0; 2], |(x, y)| [x, y].map(|v| vml_fraction(v.trim()).unwrap_or(0.0)));
                let origin = share("origin");
                Some(PictureTile { size, at: share("position"), by: [-origin[0] * size[0], -origin[1] * size[1]], on_page: false })
            }
            _ => return None,
        };
        let opacity = fill.attr("opacity").and_then(vml_fraction).unwrap_or(1.0).clamp(0.0, 1.0);
        Some((self.media_for(rid)?, PictureFill { tile, upright: !on("rotate"), transparency: 1.0 - opacity, ..Default::default() }))
    }

    /// The size in points a related picture has at its own resolution.
    fn picture_size(&self, rid: &str) -> Option<(f32, f32)> {
        let path = self.pkg.resolve(&self.part, &self.rel(rid)?.target);
        crate::metafile::natural_size(self.pkg.raw(&path)?)
    }

    /// A SmartArt diagram's shapes, from the drawing Word saves with it (`dsp:drawing`, found
    /// through the data part's `dsp:dataModelExt`), in a frame `cx`×`cy` EMUs.
    fn smartart_parts(&mut self, rel_ids: &El, cx: f32, cy: f32) -> Vec<ShapePart> {
        let data = rel_ids.attr("r:dm").and_then(|id| self.rel(id)).map(|r| self.pkg.resolve(&self.part, &r.target));
        let ext = data.and_then(|p| self.pkg.xml(&p)).and_then(|x| x.find("dsp:dataModelExt").and_then(|e| e.attr("relId")).map(str::to_owned));
        let drawing = ext.and_then(|id| self.rel(&id).map(|r| self.pkg.resolve(&self.part, &r.target))).or_else(|| {
            // Without the extension, the drawing that pairs with the data part by number.
            self.rels.iter().find(|r| r.ty.ends_with("/diagramDrawing")).map(|r| self.pkg.resolve(&self.part, &r.target))
        });
        let Some(path) = drawing else { return Vec::new() };
        let Some(xml) = self.pkg.xml(&path) else { return Vec::new() };
        let Some(tree) = xml.find("dsp:spTree") else { return Vec::new() };
        // Picture fills refer to relationships owned by the saved drawing.
        self.with_part(&path, |r| r.smartart_tree(tree, cx, cy))
    }

    fn smartart_tree(&mut self, tree: &El, cx: f32, cy: f32) -> Vec<ShapePart> {
        let (cx, cy) = (cx.max(1.0), cy.max(1.0));
        let mut out = Vec::new();
        let mut shapes = Vec::new();
        tree.find_all("dsp:sp", &mut shapes);
        for sp in shapes {
            let sp_pr = sp.child("dsp:spPr");
            let style = sp.child("dsp:style");
            let rect_of = |xf: Option<&El>| -> Option<([f32; 4], f32)> {
                let xf = xf?;
                let (o, e) = (xf.child("a:off")?, xf.child("a:ext")?);
                let r = [o.int("x").unwrap_or(0) as f32 / cx, o.int("y").unwrap_or(0) as f32 / cy, e.int("cx").unwrap_or(0) as f32 / cx, e.int("cy").unwrap_or(0) as f32 / cy];
                Some((r, xf.int("rot").unwrap_or(0) as f32 / 60_000.0))
            };
            let Some((rect, rot)) = rect_of(sp_pr.and_then(|p| p.child("a:xfrm"))) else { continue };
            let (line, line_w) = self.dml_line(sp_pr, style);
            let mut part = ShapePart {
                rect,
                rot,
                flip_h: false,
                flip_v: false,
                geom: Self::dml_geom(sp_pr),
                fill: self.dml_fill(sp_pr, style),
                line,
                line_w,
                image: self.dml_image_fill(sp_pr),
                text: Vec::new(),
                insets: [7.2, 3.6, 7.2, 3.6],
                v_align: VAlign::Center,
                fit_text: false,
                no_wrap: false,
                text_rot: 0.0,
                warp: None,
                effects: self.dml_effects(sp_pr, style),
            };
            let Some(body) = sp.child("dsp:txBody") else {
                out.push(part);
                continue;
            };
            // The text, in its own box when the diagram gives it one.
            let ink = style.and_then(|s| s.child("a:fontRef")).and_then(|f| self.dml_color(f, None));
            let blocks = self.dml_text(body, ink, 0.9);
            let bp = body.child("a:bodyPr");
            let ins = |n: &str, d: f32| bp.and_then(|b| b.int(n)).map_or(d, |v| v as f32 / 12_700.0);
            let insets = [ins("lIns", 7.2), ins("tIns", 3.6), ins("rIns", 7.2), ins("bIns", 3.6)];
            let v_align = match bp.and_then(|b| b.attr("anchor")) {
                Some("t") => VAlign::Top,
                Some("b") => VAlign::Bottom,
                _ => VAlign::Center,
            };
            match rect_of(sp.child("dsp:txXfrm")) {
                Some((trect, trot)) if trect != rect => {
                    out.push(part);
                    let mut t = ShapePart { rect: trect, rot: trot, geom: Geom::Preset("rect".into(), Vec::new()), fill: None, image: None, line: None, line_w: 0.0, ..out.last().cloned().unwrap() };
                    (t.text, t.insets, t.v_align) = (blocks, insets, v_align);
                    out.push(t);
                }
                _ => {
                    (part.text, part.insets, part.v_align) = (blocks, insets, v_align);
                    out.push(part);
                }
            }
        }
        out
    }

    /// Notes the kinds of fonts DrawingML text names, which tell their stand-ins.
    fn list_fonts(&mut self, body: &El) {
        let mut faces = Vec::new();
        body.find_all("a:latin", &mut faces);
        for f in faces {
            let (Some(name), Some(family @ 0x10..)) = (f.attr("typeface"), f.int("pitchFamily").map(|v| v & 0xF0)) else { continue };
            if !name.starts_with('+') && !self.shape_fonts.iter().any(|l| l.name.eq_ignore_ascii_case(name)) {
                self.shape_fonts.push(ListedFont { name: name.into(), roman: family == 0x10, charset: f.int("charset").unwrap_or(0) as u8 });
            }
        }
    }

    /// DrawingML text (`a:p` paragraphs of `a:r` runs) as document paragraphs, in `ink` unless
    /// a run says otherwise, their lines spaced by `line` unless they say.
    fn dml_text(&self, body: &El, ink: Option<u32>, line: f32) -> Vec<Block> {
        let mut blocks = Vec::new();
        let theme = self.theme.clone();
        let font_of = |v: &str| -> Arc<str> {
            match v {
                "+mn-lt" | "+mn-ea" | "+mn-cs" => theme.minor_latin.clone(),
                "+mj-lt" | "+mj-ea" | "+mj-cs" => theme.major_latin.clone(),
                f => f.into(),
            }
        };
        let list = body.child("a:lstStyle");
        for ap in body.children_named("a:p") {
            let ppr = ap.child("a:pPr");
            let level = ppr.and_then(|p| p.int("lvl")).unwrap_or(0) + 1;
            let lvl = list.and_then(|l| l.child(&format!("a:lvl{level}pPr")));
            let defs: Vec<&El> = [ppr, lvl].into_iter().flatten().filter_map(|p| p.child("a:defRPr")).collect();
            let props_of = |r: Option<&El>| -> CharProps {
                let get = |n: &str| r.into_iter().chain(defs.iter().copied()).find_map(|r| r.attr(n));
                let child = |n: &str| r.into_iter().chain(defs.iter().copied()).find_map(|r| r.child(n));
                let color = child("a:solidFill").and_then(|f| self.dml_color(f, None)).or(ink);
                let face = child("a:latin").and_then(|l| l.attr("typeface")).map(font_of).unwrap_or_else(|| theme.minor_latin.clone());
                CharProps {
                    size: get("sz").and_then(|v| v.parse::<u32>().ok()).map(|v| (v / 50).clamp(2, 3200) as u16),
                    bold: get("b").map(|v| v == "1"),
                    italic: get("i").map(|v| v == "1"),
                    caps: get("cap").map(|v| v == "all"),
                    small_caps: get("cap").map(|v| v == "small"),
                    color: color.map(|c| Color::Rgb(Rgb(c >> 8))),
                    fonts: Fonts::all(&face),
                    ..Default::default()
                }
            };
            let mark = Arc::new(props_of(ap.child("a:endParaRPr")));
            let mut p = Paragraph { mark: mark.clone(), ..Default::default() };
            for r in ap.elements() {
                match r.name.as_str() {
                    "a:r" => {
                        let t = r.child("a:t").map(|t| t.text()).unwrap_or_default();
                        let at = p.len();
                        p.insert_str(at, &t, &Arc::new(props_of(r.child("a:rPr"))));
                    }
                    "a:br" => {
                        let at = p.len();
                        p.insert_str(at, "\n", &mark);
                    }
                    _ => {}
                }
            }
            p.props.align = match ppr.and_then(|p| p.attr("algn")).or_else(|| lvl.and_then(|l| l.attr("algn"))) {
                Some("ctr") => Some(Align::Center),
                Some("r") => Some(Align::Right),
                Some("just") => Some(Align::Justify),
                _ => Some(Align::Left),
            };
            p.props.space_before = Some(0);
            p.props.space_after = Some(0);
            let own = [ppr, lvl].into_iter().flatten().find_map(|p| p.child("a:lnSpc")?.child("a:spcPct")?.int("val"));
            p.props.line = Some(LineSpacing::Multiple(own.map_or(line, |v| v as f32 / 100_000.0)));
            p.normalize_runs();
            blocks.push(Block::para(p));
        }
        blocks
    }

    /// A `wp:anchor`'s placement.
    fn read_anchor(&self, container: &El) -> Option<Anchor> {
        Some({
            let pos = |name: &str| -> (AnchorRel, i64, Option<PosAlign>, Option<i64>) {
                // Word 2010+ may wrap the position in `mc:AlternateContent` (a `wp14:pctPos*Offset`
                // choice with an absolute `wp:posOffset` fallback): use the fallback.
                let alt = || {
                    container.children_named("mc:AlternateContent").find_map(|ac| ac.child("mc:Fallback").and_then(|f| f.child(name)))
                };
                let Some(p) = container.child(name).or_else(alt) else { return (AnchorRel::Column, 0, None, None) };
                let rel = match p.attr("relativeFrom") {
                    Some("page") => AnchorRel::Page,
                    Some("leftMargin" | "topMargin") => AnchorRel::StartMargin,
                    Some("rightMargin" | "bottomMargin") => AnchorRel::EndMargin,
                    Some("insideMargin") => AnchorRel::InsideMargin,
                    Some("outsideMargin") => AnchorRel::OutsideMargin,
                    Some("margin") => AnchorRel::Margin,
                    Some("paragraph" | "character") => AnchorRel::Paragraph,
                    Some("line") => AnchorRel::Line,
                    _ => AnchorRel::Column,
                };
                let off = p.child("wp:posOffset").and_then(|o| o.text().trim().parse().ok()).unwrap_or(0);
                let pct_name = if name.contains('H') { "wp14:pctPosHOffset" } else { "wp14:pctPosVOffset" };
                let pct = p.child(pct_name).and_then(|o| o.text().trim().parse::<i64>().ok());
                let align = p.child("wp:align").map(|a| match a.text().trim() {
                    "center" => PosAlign::Center,
                    "right" | "bottom" => PosAlign::End,
                            "inside" => PosAlign::Inside,
                            "outside" => PosAlign::Outside,
                    _ => PosAlign::Start,
                });
                (rel, off, align, pct)
            };
            let (mut rel_x, mut x, align_x, pct_x) = pos("wp:positionH");
            let (mut rel_y, mut y, align_y, pct_y) = pos("wp:positionV");
            // `simplePos="1"`: `wp:simplePos` gives the place on the page, in EMUs or with a unit
            // ("10cm"), instead of the offsets; an alignment still wins (measured in Word).
            let simple = container.child("wp:simplePos").filter(|_| container.attr("simplePos").is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true")));
            if let Some(p) = simple {
                let at = |n: &str| p.int(n).or_else(|| Some(crate::xml::measure_twips(p.attr(n)?)? as i64 * 635)).unwrap_or(0);
                if align_x.is_none() && pct_x.is_none() {
                    (rel_x, x) = (AnchorRel::Page, at("x"));
                }
                if align_y.is_none() && pct_y.is_none() {
                    (rel_y, y) = (AnchorRel::Page, at("y"));
                }
            }
            let (wrap, wrap_side, wrap_polygon) = if container.child("wp:wrapNone").is_some() {
                (Wrap::None, WrapSide::BothSides, None)
            } else if container.child("wp:wrapTopAndBottom").is_some() {
                (Wrap::TopBottom, WrapSide::BothSides, None)
            } else {
                let (wrap, el) = if let Some(w) = container.child("wp:wrapTight") {
                    (Wrap::Tight, Some(w))
                } else if let Some(w) = container.child("wp:wrapThrough") {
                    (Wrap::Through, Some(w))
                } else {
                    (Wrap::Square, container.child("wp:wrapSquare"))
                };
                let side = el
                    .and_then(|w| w.attr("wrapText"))
                    .map(|s| match s {
                        "left" => WrapSide::Left,
                        "right" => WrapSide::Right,
                        "largest" => WrapSide::Largest,
                        _ => WrapSide::BothSides,
                    })
                    .unwrap_or(WrapSide::BothSides);
                let poly = el.and_then(|w| w.child("wp:wrapPolygon")).and_then(|p| {
                    let mut pts = Vec::new();
                    for ch in p.elements() {
                        if matches!(ch.name.as_str(), "wp:start" | "wp:lineTo")
                            && let (Some(px), Some(py)) = (ch.int("x"), ch.int("y"))
                        {
                            pts.push((px as i32, py as i32));
                        }
                    }
                    (pts.len() >= 3).then_some(pts)
                });
                (wrap, side, poly)
            };
            let dist = ["distT", "distB", "distL", "distR"].map(|n| container.int(n).unwrap_or(0));
            let allow_overlap = !container.attr("allowOverlap").is_some_and(|v| v == "0" || v.eq_ignore_ascii_case("false"));
            // (A simple position counts from the page even in a table, before Word 2013.)
            let layout_in_cell = !container.attr("layoutInCell").is_some_and(|v| v == "0" || v.eq_ignore_ascii_case("false"))
                && (simple.is_none() || align_x.is_some() || align_y.is_some());
            let rel = |name: &str, pct: &str| {
                let e = container.child(name)?;
                let v: u32 = e.child(pct)?.text().trim().parse().ok().filter(|&v| v > 0)?;
                let from = match e.attr("relativeFrom") {
                    Some("page") => RelSizeFrom::Page,
                    Some("leftMargin") => RelSizeFrom::LeftMargin,
                    Some("rightMargin") => RelSizeFrom::RightMargin,
                    Some("insideMargin") => RelSizeFrom::InsideMargin,
                    Some("outsideMargin") => RelSizeFrom::OutsideMargin,
                    Some("topMargin") => RelSizeFrom::TopMargin,
                    Some("bottomMargin") => RelSizeFrom::BottomMargin,
                    _ => RelSizeFrom::Margin,
                };
                Some((from, v))
            };
            // A text box sized to its (horizontal) text keeps the height that gives (Word).
            let fits = container.find_outside("a:spAutoFit", "w:txbxContent").is_some()
                && container.find_outside("wps:bodyPr", "w:txbxContent").and_then(|b| b.attr("vert")).is_none_or(|v| v == "horz");
            let rel_size = [rel("wp14:sizeRelH", "wp14:pctWidth"), rel("wp14:sizeRelV", "wp14:pctHeight").filter(|_| !fits)];
            let height = container.attr("relativeHeight").and_then(|v| v.trim().parse().ok()).map_or(Anchor::HEIGHT, Anchor::drawing_height);
            Anchor { wrap, wrap_side, behind: container.attr("behindDoc").is_some_and(|v| v == "1"), height, x, y, rel_x, rel_y, align_x, align_y, pct_x, pct_y, dist, wrap_polygon, allow_overlap, layout_in_cell, rel_size }
        })
    }

    fn read_drawing(&mut self, d: &El) -> Option<Image> {
        let (container, anchored) = match d.child("wp:inline") {
            Some(i) => (i, false),
            None => (d.child("wp:anchor")?, true),
        };
        let ext = container.child("wp:extent")?;
        let cx = ext.int("cx").unwrap_or(0);
        let cy = ext.int("cy").unwrap_or(0);
        // A nested picture in a group (or a shape's picture fill) doesn't make the whole
        // drawing an image. Only a top-level picture graphic does.
        let picture = container.find("a:graphicData")?.child("pic:pic")?;
        let blip = picture.child("pic:blipFill")?.child("a:blip")?;
        // A picture whose part is missing, or that names none, still takes its room, as in Word.
        let media = blip.attr("r:embed").or_else(|| blip.attr("r:link")).and_then(|rid| self.media_for(rid)).unwrap_or_else(|| "".into());
        let alt = container.child("wp:docPr").and_then(|dp| dp.attr("descr").or_else(|| dp.attr("title"))).filter(|s| !s.is_empty()).map(Into::into);
        let anchor = if anchored { self.read_anchor(container) } else { None };
        let crop = picture.find("a:srcRect").map_or([0.0; 4], |r| ["l", "t", "r", "b"].map(|n| r.int(n).unwrap_or(0) as f32 / 100_000.0));
        let mut adjust = self.blip_adjust(blip);
        let mut xfrm = [0, 0];
        if let Some(sp_pr) = picture.child("pic:spPr") {
            if let Some(xf) = sp_pr.child("a:xfrm") {
                if let Some(ext) = xf.child("a:ext") {
                    xfrm = [ext.int("cx").unwrap_or(0), ext.int("cy").unwrap_or(0)];
                }
                adjust.rot = xf.int("rot").unwrap_or(0) as f32 / 60_000.0;
                adjust.flip_h = xf.attr("flipH").is_some_and(|v| v == "1" || v == "true");
                adjust.flip_v = xf.attr("flipV").is_some_and(|v| v == "1" || v == "true");
            }
            // Word paints the picture's own fill under the blip (including for inline pictures).
            let fill = if let Some(g) = sp_pr.child("a:gradFill") {
                match dml_gradient(g, &|gs| self.dml_color(gs, None)) {
                    (gradient, None) => gradient,
                    _ => None,
                }
            } else {
                sp_pr.child("a:solidFill").and_then(|f| self.dml_color(f, None))
                    .map(|c| LinearGradient { angle: 0.0, stops: vec![(0.0, c)] })
            };
            adjust.background = fill.and_then(|g| {
                let (sin, cos) = g.angle.to_radians().sin_cos();
                let scaled = sp_pr.child("a:gradFill").and_then(|g| g.child("a:lin")).is_some_and(|l| matches!(l.attr("scaled"), Some("1" | "true")));
                let (x, y) = if scaled { (cos, sin) } else { (cos * cx as f32, sin * cy as f32) };
                let len = (x.abs() + y.abs()).max(f32::EPSILON);
                let [l, t, r, b] = crop;
                let dx = x / len / (1.0 - l - r).max(0.001);
                let dy = y / len / (1.0 - t - b).max(0.001);
                let start = (-x.min(0.0) - y.min(0.0)) / len - dx * l - dy * t;
                PictureBackground::new([dx, dy, start], &g.stops)
            });
            adjust.shape = PictureShape::new(Self::dml_geom(Some(sp_pr)));
            adjust.on_side = self.turns && on_side(adjust.rot);
            adjust.shadow = sp_pr.child("a:effectLst").and_then(|l| self.dml_outer_shadow(l, None));
            adjust.effects = self.picture_effects(sp_pr);
            if let (Some(color), width) = self.dml_line(Some(sp_pr), None) {
                let eff = self.dml_effects(Some(sp_pr), None);
                adjust.outline = Some(PictureOutline { color, width, dash: eff.line_dash, pen: eff.pen });
            }
        }
        let mut effect = [0; 4];
        if let Some(e) = container.child("wp:effectExtent") {
            effect = ["l", "t", "r", "b"].map(|n| e.int(n).unwrap_or(0));
        }
        Some(Image { media, cx, cy, xfrm, effect, alt, crop, adjust, anchor, source_xml: Some(d.to_xml().into()) })
    }

    /// What a picture's properties do to its pixels.
    fn picture_effects(&self, sp_pr: &El) -> PictureEffects {
        let mut out = PictureEffects { camera: sp_pr.child("a:scene3d").and_then(|s| camera_view(s.child("a:camera")?)), ..Default::default() };
        let Some(list) = sp_pr.child("a:effectLst") else { return out };
        let pt = |e: &El, k: &str| e.int(k).unwrap_or(0).max(0) as f32 / 12_700.0;
        out.soft = list.child("a:softEdge").map_or(0.0, |e| pt(e, "rad"));
        out.glow = list.child("a:glow").and_then(|e| Some((pt(e, "rad"), self.dml_color(e, None)?))).filter(|g| g.0 > 0.0);
        out.reflection = list.child("a:reflection").map(|e| {
            let part = |k: &str, or: i64| e.int(k).unwrap_or(or) as f32 / 100_000.0;
            TextReflection { blur: pt(e, "blurRad"), dist: pt(e, "dist"), start: [part("stA", 100_000), part("stPos", 0)], end: [part("endA", 0), part("endPos", 100_000)], sy: part("sy", 100_000) }
        });
        out
    }

    /// A blip's colour effects: transparency, luminance, greyscale and duotone recolouring. (Word
    /// 2010's own ones are in the picture already; measured in Word.)
    fn blip_adjust(&self, blip: &El) -> ImageAdjust {
        let pct = |e: &El, n: &str| e.int(n).unwrap_or(0) as f32 / 100_000.0;
        let mut a = ImageAdjust::default();
        if let Some(m) = blip.child("a:alphaModFix") {
            a.transparency = (1.0 - m.int("amt").unwrap_or(100_000) as f32 / 100_000.0).clamp(0.0, 1.0);
        }
        if let Some(l) = blip.child("a:lum") {
            (a.bright, a.contrast) = (pct(l, "bright"), pct(l, "contrast"));
        }
        a.gray = blip.child("a:grayscl").is_some();
        a.color_change = blip.child("a:clrChange").and_then(|change| {
            let from = self.dml_color(change.child("a:clrFrom")?, None)?;
            let to = self.dml_color(change.child("a:clrTo")?, None)?;
            let use_alpha = !matches!(change.attr("useA"), Some("0" | "false" | "off"));
            Some((from, to, use_alpha))
        });
        if let Some(d) = blip.child("a:duotone") {
            let cs: Vec<u32> = d
                .elements()
                .filter_map(|c| {
                    let mut one = El::new("x");
                    one.children.push(crate::xml::Node::El(c.clone()));
                    self.dml_color(&one, None)
                })
                .collect();
            if let [dark, light] = cs[..] {
                a.duotone = Some([Rgb(dark >> 8), Rgb(light >> 8)]);
            }
        }
        a
    }

    fn apply_section_geometry(&self, s: &mut Section, e: &El) {
        if let Some(sz) = e.child("w:pgSz") {
            s.page_w = sz.int("w:w").unwrap_or(12240) as i32;
            s.page_h = sz.int("w:h").unwrap_or(15840) as i32;
            s.landscape = sz.attr("w:orient") == Some("landscape");
        }
        if let Some(m) = e.child("w:pgMar") {
            let g = |n: &str, d: i32| m.int(n).map_or(d, |v| v as i32);
            s.margin_top = g("w:top", 1440).abs();
            s.exact_top = g("w:top", 1440) < 0;
            s.margin_right = g("w:right", 1440);
            s.margin_bottom = g("w:bottom", 1440).abs();
            s.exact_bottom = g("w:bottom", 1440) < 0;
            s.margin_left = g("w:left", 1440);
            s.header_dist = g("w:header", 720);
            s.footer_dist = g("w:footer", 720);
            s.gutter = g("w:gutter", 0);
        }
        if let Some(c) = e.child("w:cols") {
            s.columns = c.int("w:num").unwrap_or(1).clamp(1, 16) as u16;
            s.column_space = c.int("w:space").unwrap_or(720) as i32;
            s.column_sep = c.attr("w:sep").is_some_and(|v| v != "0" && v != "false");
            if c.attr("w:equalWidth").is_some_and(|v| v == "0" || v == "false") {
                s.column_widths = c.children_named("w:col").map(|col| (col.int("w:w").unwrap_or(0) as i32, col.int("w:space").unwrap_or(0) as i32)).collect();
            }
        }
        if let Some(pb) = e.child("w:pgBorders") {
            let borders = Borders {
                top: pb.child("w:top").and_then(|x| self.border(x)),
                bottom: pb.child("w:bottom").and_then(|x| self.border(x)),
                left: pb.child("w:left").and_then(|x| self.border(x)),
                right: pb.child("w:right").and_then(|x| self.border(x)),
                shadow: Self::borders_shadow(pb),
                ..Default::default()
            };
            if !borders.is_empty() {
                let offset_from = match pb.attr("w:offsetFrom") {
                    Some("page") => PageBorderOffset::Page,
                    _ => PageBorderOffset::Text,
                };
                let (first_page_only, not_first_page) = match pb.attr("w:display") {
                    Some("firstPage") => (true, false),
                    Some("notFirstPage") => (false, true),
                    _ => (false, false),
                };
                s.page_borders = Some(PageBorders { borders, offset_from, first_page_only, not_first_page });
            }
        }
        // Without w:countBy, or by 0, Word numbers no lines (it keeps the other settings for later).
        if let Some(ln) = e.child("w:lnNumType").filter(|ln| ln.int("w:countBy").is_some_and(|n| n > 0)) {
            let count_by = ln.int("w:countBy").unwrap_or(1).clamp(1, 100) as u16;
            let start = ln.int("w:start").map_or(1, |v| (v.max(0) + 1) as u32);
            let distance = ln.int("w:distance").map(|v| v.max(0) as i32);
            let restart = match ln.attr("w:restart") {
                Some("continuous") => LineNumberRestart::Continuous,
                Some("newSection") => LineNumberRestart::NewSection,
                _ => LineNumberRestart::NewPage,
            };
            s.line_numbers = Some(LineNumbers { count_by, start, distance, restart });
        }
        if let Some(t) = e.child("w:type") {
            s.start = match t.val() {
                Some("continuous") => SectionStart::Continuous,
                Some("evenPage") => SectionStart::EvenPage,
                Some("oddPage") => SectionStart::OddPage,
                Some("nextColumn") => SectionStart::NextColumn,
                _ => SectionStart::NextPage,
            };
        }
        s.title_page = e.child("w:titlePg").is_some_and(|t| t.on());
        s.bidi = e.child("w:bidi").map(|t| t.on());
        s.rtl_gutter = e.child("w:rtlGutter").is_some_and(|t| t.on());
        if let Some(fp) = e.child("w:footnotePr") {
            s.footnote_pr = Some(read_note_props(fp));
        }
        if let Some(ep) = e.child("w:endnotePr") {
            s.endnote_pr = Some(read_note_props(ep));
        }
        if let Some(pn) = e.child("w:pgNumType") {
            s.page_num_start = pn.int("w:start").map(|v| v.max(0) as u32);
            s.page_num_chapter = pn.int("w:chapStyle").and_then(|l| u8::try_from(l).ok()).filter(|l| (1..=9).contains(l)).map(|level| {
                let sep = match pn.attr("w:chapSep") {
                    Some("period") => '.',
                    Some("colon") => ':',
                    Some("emDash") => '—',
                    Some("enDash") => '–',
                    _ => '-',
                };
                (level, sep)
            });
            s.page_num_format = match pn.attr("w:fmt") {
                Some("lowerRoman") => NumberFormatKind::LowerRoman,
                Some("upperRoman") => NumberFormatKind::UpperRoman,
                Some("lowerLetter") => NumberFormatKind::LowerLetter,
                Some("upperLetter") => NumberFormatKind::UpperLetter,
                Some("none") => NumberFormatKind::None,
                other => {
                    s.page_num_other = other.filter(|f| *f != "decimal").map(Into::into);
                    NumberFormatKind::Decimal
                }
            };
        }
    }
}

fn read_width(e: &El) -> TblWidth {
    let kind = match e.attr("w:type") {
        Some("dxa") => WidthType::Dxa,
        Some("pct") => WidthType::Pct,
        Some("nil") => WidthType::Nil,
        // Without a type the width is in twips, or a percentage when it says so (Word).
        None if e.attr("w:w").is_some_and(|v| v.trim().ends_with('%')) => WidthType::Pct,
        None if e.attr("w:w").is_some() => WidthType::Dxa,
        _ => WidthType::Auto,
    };
    let mut w = e.attr("w:w").map_or(0, |v| {
        let v = v.trim();
        // Strict OOXML writes percentages as "50%".
        if let Some(p) = v.strip_suffix('%') { (p.parse::<f32>().unwrap_or(0.0) * 50.0) as i32 } else { xml::measure_twips(v).unwrap_or(0) }
    });
    if kind == WidthType::Pct && e.attr("w:w").is_some_and(|v| v.ends_with('%')) {
        w = w.max(0);
    }
    TblWidth { w, kind }
}

fn read_v_align(e: &El) -> VAlign {
    match e.val() {
        Some("center") => VAlign::Center,
        Some("bottom") => VAlign::Bottom,
        _ => VAlign::Top,
    }
}

fn read_margins(e: &El) -> Margins {
    let g = |names: &[&str]| names.iter().find_map(|n| e.child(n)).and_then(|c| c.int("w:w")).map(|v| v as i32);
    Margins { top: g(&["w:top"]), left: g(&["w:left", "w:start"]), bottom: g(&["w:bottom"]), right: g(&["w:right", "w:end"]) }
}

fn field_kind(instr: &str) -> FieldKind {
    let first = instr.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
    match first.as_str() {
        "PAGE" => FieldKind::Page,
        "NUMPAGES" => FieldKind::NumPages,
        _ => FieldKind::Other,
    }
}

/// Fields whose result spans structure we keep as ordinary content.
fn is_container_field(instr: &str) -> bool {
    let first = instr.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
    matches!(first.as_str(), "TOC" | "INDEX" | "BIBLIOGRAPHY" | "HYPERLINK")
}

fn hyperlink_instr(instr: &str) -> Option<String> {
    let mut it = instr.split_whitespace();
    if !it.next()?.eq_ignore_ascii_case("HYPERLINK") {
        return None;
    }
    let rest: Vec<&str> = it.collect();
    let mut anchor = None;
    let mut url = None;
    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "\\l" => {
                anchor = rest.get(i + 1).map(|s| s.trim_matches('"').to_owned());
                i += 2;
            }
            s if s.starts_with('\\') => i += 2,
            s => {
                if url.is_none() {
                    url = Some(s.trim_matches('"').to_owned());
                }
                i += 1;
            }
        }
    }
    match (url, anchor) {
        (Some(u), Some(a)) => Some(format!("{u}#{a}")),
        (Some(u), None) => Some(u),
        (None, Some(a)) => Some(format!("#{a}")),
        _ => None,
    }
}

impl Package {
    pub(crate) fn xml(&self, path: &str) -> Option<El> {
        xml::parse(self.raw(path)?).ok()
    }
}

#[allow(dead_code)]
fn text_of(n: &Node) -> String {
    match n {
        Node::Text(t) => t.clone(),
        Node::El(e) => e.text(),
    }
}

// ---- shapes ---------------------------------------------------------------------------------

/// `rgb` (0xRRGGBB) through DrawingML colour modifiers (lumMod, lumOff, shade, tint, alpha).
fn color_mods(rgb: u32, e: &El) -> u32 {
    let (mut r, mut g, mut b) = (((rgb >> 16) & 255) as f32 / 255.0, ((rgb >> 8) & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0);
    let mut alpha = 1.0f32;
    for m in e.elements() {
        // Strict DrawingML writes percentages like "85%" instead of "85000".
        let v = match m.attr("val").and_then(|s| s.strip_suffix('%')) {
            Some(p) => p.parse::<f32>().unwrap_or(100.0) / 100.0,
            None => m.int("val").unwrap_or(100_000) as f32 / 100_000.0,
        };
        match m.local() {
            "lumMod" | "lumOff" | "satMod" => {
                // In HSL.
                let mx = r.max(g).max(b);
                let mn = r.min(g).min(b);
                let mut l = (mx + mn) / 2.0;
                let d = mx - mn;
                let mut s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
                let h = if d == 0.0 {
                    0.0
                } else if mx == r {
                    ((g - b) / d).rem_euclid(6.0)
                } else if mx == g {
                    (b - r) / d + 2.0
                } else {
                    (r - g) / d + 4.0
                };
                if m.local() == "satMod" {
                    s = (s * v).clamp(0.0, 1.0);
                } else if m.local() == "lumMod" {
                    l *= v;
                } else {
                    l += v;
                }
                let l = l.clamp(0.0, 1.0);
                let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
                let x = c * (1.0 - ((h).rem_euclid(2.0) - 1.0).abs());
                let (r1, g1, b1) = match h as i32 {
                    0 => (c, x, 0.0),
                    1 => (x, c, 0.0),
                    2 => (0.0, c, x),
                    3 => (0.0, x, c),
                    4 => (x, 0.0, c),
                    _ => (c, 0.0, x),
                };
                let m0 = l - c / 2.0;
                (r, g, b) = (r1 + m0, g1 + m0, b1 + m0);
            }
            // Tints and shades mix in linear RGB (measured in Word).
            "tint" | "shade" => {
                for c in [&mut r, &mut g, &mut b] {
                    let linear = if *c <= 0.04045 { *c / 12.92 } else { ((*c + 0.055) / 1.055).powf(2.4) };
                    let mixed = linear * v + if m.local() == "tint" { 1.0 - v } else { 0.0 };
                    *c = if mixed <= 0.0031308 { mixed * 12.92 } else { 1.055 * mixed.powf(1.0 / 2.4) - 0.055 };
                }
            }
            "alpha" => alpha = v,
            _ => {}
        }
    }
    let q = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u32;
    q(r) << 24 | q(g) << 16 | q(b) << 8 | q(alpha)
}

impl Reader<'_> {
    fn chart_look(&self) -> super::chart::Look<'_> {
        // (Word would have Aptos in files without a theme, whose stand-in is as wide as Calibri.)
        let fonts = if self.chart_line.is_some() { [&*self.theme.minor_latin, &*self.theme.major_latin] } else { ["Calibri"; 2] };
        super::chart::Look { line: self.chart_line, fonts: Some(fonts), old: self.word_2007 }
    }

    /// A colour element's value (`a:srgbClr`, `a:schemeClr`, …) inside `parent`, as RGBA.
    fn dml_color(&self, parent: &El, placeholder: Option<u32>) -> Option<u32> {
        for c in parent.elements() {
            let base = match c.local() {
                "srgbClr" => c.attr("val").and_then(|v| u32::from_str_radix(v, 16).ok()),
                "sysClr" => c.attr("lastClr").and_then(|v| u32::from_str_radix(v, 16).ok()).or(Some(0)),
                "prstClr" => Some(match c.attr("val").unwrap_or("black") {
                    "white" => 0xFFFFFF,
                    "red" => 0xFF0000,
                    "green" => 0x008000,
                    "blue" => 0x0000FF,
                    "yellow" => 0xFFFF00,
                    "gray" | "grey" => 0x808080,
                    _ => 0,
                }),
                "schemeClr" => {
                    let v = c.attr("val").unwrap_or("");
                    if v == "phClr" {
                        placeholder.map(|p| p >> 8)
                    } else {
                        self.theme.color(v).map(|r| r.0)
                    }
                }
                _ => continue,
            };
            return base.map(|b| color_mods(b, c));
        }
        None
    }

    /// Fill from `a:solidFill`/`a:gradFill`/`a:noFill` in `sp_pr`, else from the style's
    /// `a:fillRef`. `Some(None)` is an explicit no fill.
    fn dml_fill(&self, sp_pr: Option<&El>, style: Option<&El>) -> Option<u32> {
        if let Some(p) = sp_pr {
            for c in p.elements() {
                match c.local() {
                    "noFill" => return None,
                    "solidFill" => return self.dml_color(c, None),
                    "gradFill" => {
                        // The middle stop stands in for the gradient.
                        let stops: Vec<&El> = c.find("a:gsLst").map(|l| l.children_named("a:gs").collect()).unwrap_or_default();
                        return stops.get(stops.len() / 2).and_then(|s| self.dml_color(s, None));
                    }
                    "blipFill" | "pattFill" => return None,
                    "grpFill" => return Some(0xD0D0D0FF),
                    _ => {}
                }
            }
        }
        let r = style?.child("a:fillRef")?;
        if r.int("idx").unwrap_or(0) == 0 {
            return None;
        }
        self.dml_color(r, None)
    }

    /// The width a shape's outline has, drawn or not: its own, else that of the theme's line style.
    fn dml_line_width(&self, sp_pr: Option<&El>, style: Option<&El>) -> Option<f32> {
        let width = |l: &El| l.int("w").map(|w| w as f32 / 12_700.0);
        sp_pr.and_then(|p| p.child("a:ln")).and_then(width).or_else(|| {
            let idx = style?.child("a:lnRef")?.int("idx")? as usize;
            match &self.line_styles {
                Some(l) => l.children_named("a:ln").take(idx).last().and_then(width),
                // (Those of a document without a theme.)
                None => Some([1.0, 1.5, 2.0][idx.checked_sub(1)?.min(2)]),
            }
        })
    }

    /// Outline colour and width (points).
    fn dml_line(&self, sp_pr: Option<&El>, style: Option<&El>) -> (Option<u32>, f32) {
        let ln = sp_pr.and_then(|p| p.child("a:ln"));
        // The theme's one-based line style, or its last, gives the width and the shade of the
        // style's colour that the shape doesn't have itself (measured in Word).
        let r = style.and_then(|s| s.child("a:lnRef"));
        let idx = r.and_then(|r| r.int("idx")).unwrap_or(0) as usize;
        let themed = idx.checked_sub(1).and_then(|i| self.line_styles.as_ref()?.children_named("a:ln").take(i + 1).last());
        let w = self.dml_line_width(sp_pr, style);
        if let Some(l) = ln {
            if l.child("a:noFill").is_some() {
                return (None, 0.0);
            }
            if let Some(f) = l.child("a:solidFill") {
                return (self.dml_color(f, None), w.unwrap_or(0.75));
            }
            if let Some(f) = l.child("a:gradFill").and_then(|g| g.find("a:gs")) {
                return (self.dml_color(f, None), w.unwrap_or(0.75));
            }
        }
        if let Some(r) = r.filter(|_| idx > 0) {
            let color = self.dml_color(r, None);
            let shaded = themed.and_then(|l| l.child("a:solidFill")).and_then(|f| self.dml_color(f, color));
            return (shaded.or(color), w.unwrap_or([0.5, 0.75, 1.5][(idx - 1).min(2)]));
        }
        (None, 0.0)
    }

    /// The ends and corners of an outline: its own, or the theme's.
    fn dml_pen(&self, sp_pr: &El, style: Option<&El>) -> LinePen {
        let idx = style.and_then(|s| s.child("a:lnRef")).and_then(|r| r.int("idx")).unwrap_or(0) as usize;
        let themed = idx.checked_sub(1).and_then(|i| self.line_styles.as_ref()?.children_named("a:ln").take(i + 1).last());
        let lines = [sp_pr.child("a:ln"), themed];
        let cap = match lines.iter().flatten().find_map(|l| l.attr("cap")) {
            Some("rnd") => PenEnd::Round,
            Some("sq") => PenEnd::Sharp,
            _ => PenEnd::Flat,
        };
        let join = match lines.iter().flatten().flat_map(|l| l.elements()).map(|e| e.local()).find(|n| matches!(*n, "round" | "bevel" | "miter")) {
            Some("bevel") => PenEnd::Flat,
            Some("miter") => PenEnd::Sharp,
            _ => PenEnd::Round,
        };
        LinePen { cap, join, old: false }
    }

    /// Extra DrawingML shape effects: linear gradient fills, dashed outlines, arrow heads, outer drop shadow.
    fn dml_effects(&self, sp_pr: Option<&El>, style: Option<&El>) -> ShapeEffects {
        let Some(p) = sp_pr else { return ShapeEffects::default() };
        let mut eff = ShapeEffects { picture: p.child("a:blipFill").or_else(|| p.child("a:pattFill")).map(|f| self.dml_picture(f)).unwrap_or_default(), ..Default::default() };
        // Direct fills, including noFill, override the theme's one-based style index.
        let direct = p.elements().find(|e| matches!(e.local(), "solidFill" | "gradFill" | "noFill" | "blipFill" | "pattFill" | "grpFill"));
        let fill = direct.map(|e| (e, None)).or_else(|| {
            let r = style?.child("a:fillRef")?;
            let idx = usize::try_from(r.int("idx")?).ok()?.checked_sub(1)?;
            Some((self.fill_styles.as_ref()?.elements().nth(idx)?, self.dml_color(r, None)))
        });
        if let Some((g, placeholder)) = fill.filter(|(e, _)| e.local() == "gradFill") {
            (eff.gradient, eff.gradient_path) = dml_gradient(g, &|gs| self.dml_color(gs, placeholder));
        }
        eff.pen = self.dml_pen(p, style);
        if let Some(ln) = p.child("a:ln") {
            if let Some(d) = ln.child("a:prstDash") {
                eff.line_dash = preset_dash(d.attr("val"));
            }
            // Lengths in line widths, in thousandths of a percent or with a percent sign; no
            // lengths are a solid line (measured in Word).
            if let Some(own) = ln.child("a:custDash") {
                let len = |ds: &El, k: &str| ds.attr(k).and_then(|v| match v.strip_suffix('%') {
                    Some(v) => v.parse::<f32>().ok().map(|v| v / 100.0),
                    None => v.parse::<f32>().ok().map(|v| v / 100_000.0),
                }).unwrap_or(0.0).max(0.001);
                let dashes: Arc<[f32]> = own.children_named("a:ds").flat_map(|ds| [len(ds, "d"), len(ds, "sp")]).collect();
                eff.dashes = (!dashes.is_empty()).then_some(dashes);
            }
            let arrow = |tag: &str| match ln.child(tag).and_then(|e| e.attr("type")) {
                Some("triangle") => ArrowEnd::Triangle,
                Some("stealth") => ArrowEnd::Stealth,
                Some("arrow") => ArrowEnd::Open,
                Some("diamond") => ArrowEnd::Diamond,
                Some("oval") => ArrowEnd::Oval,
                _ => ArrowEnd::None,
            };
            eff.head_end = arrow("a:headEnd");
            eff.tail_end = arrow("a:tailEnd");
            let size = |tag: &str| {
                let of = |k: &str| match ln.child(tag).and_then(|e| e.attr(k)) {
                    Some("sm") => 0,
                    Some("lg") => 2,
                    _ => 1,
                };
                ArrowSize { len: of("len"), width: of("w") }
            };
            eff.head_size = size("a:headEnd");
            eff.tail_size = size("a:tailEnd");
        }
        // Effects of its own, even none, replace those of the theme's one-based style; numbers past
        // the last one mean that (measured in Word).
        let themed = || {
            let r = style?.child("a:effectRef")?;
            let idx = usize::try_from(r.int("idx")?).ok()?.checked_sub(1)?;
            let styles: Vec<&El> = self.effect_styles.as_ref()?.children_named("a:effectStyle").collect();
            Some((styles.get(idx).or(styles.last())?.child("a:effectLst")?, Some(self.dml_color(r, None).unwrap_or(0x0000_00FF))))
        };
        if let Some((list, placeholder)) = p.child("a:effectLst").map(|l| (l, None)).or_else(themed) {
            eff.shadow = self.dml_outer_shadow(list, placeholder);
            eff.glow = list.child("a:glow").and_then(|g| Some((g.int("rad").unwrap_or(0) as f32 / 12_700.0, self.dml_color(g, placeholder)?)));
        }
        eff
    }

    /// The outer drop shadow (`a:outerShdw`) of an `a:effectLst`.
    fn dml_outer_shadow(&self, effects: &El, placeholder: Option<u32>) -> Option<ShapeShadow> {
        let sh = effects.child("a:outerShdw")?;
        let dist = sh.int("dist").unwrap_or(0) as f32 / 12_700.0;
        let dir = (sh.int("dir").unwrap_or(0) as f32 / 60_000.0).to_radians();
        let [sx, sy] = ["sx", "sy"].map(|k| sh.int(k).unwrap_or(100_000) as f32 / 100_000.0);
        let skew = ["kx", "ky"].map(|k| (sh.int(k).unwrap_or(0) as f32 / 60_000.0).to_radians().tan());
        let turns = !matches!(sh.attr("rotWithShape"), Some("0" | "false"));
        let (ax, ay) = rect_align(sh.attr("algn"));
        let blur = sh.int("blurRad").unwrap_or(0).max(0) as f32 / 12_700.0;
        let col = self.dml_color(sh, placeholder).unwrap_or(0x0000_0055);
        Some(ShapeShadow { dx: dist * dir.cos(), dy: dist * dir.sin(), color: col, sx, sy, ax, ay, blur, skew, recede: [0.0; 2], turns, outline: true })
    }

    fn dml_geom(sp_pr: Option<&El>) -> Geom {
        let Some(p) = sp_pr else { return Geom::Preset("rect".into(), Vec::new()) };
        if let Some(g) = p.child("a:prstGeom") {
            return Geom::Preset(g.attr("prst").unwrap_or("rect").into(), adjust_values(g));
        }
        if let Some(cg) = p.child("a:custGeom") {
            let mut paths = Vec::new();
            let guides = Guides::of(p, cg);
            for path in cg.find("a:pathLst").map(|l| l.children_named("a:path").collect::<Vec<_>>()).unwrap_or_default() {
                // (Without a size of its own, a path is in the shape's.)
                let side = |k: &str, own: f64| path.int(k).filter(|v| *v > 0).map_or(own as f32, |v| v as f32);
                let (w, h) = (side("w", guides.size[0]), side("h", guides.size[1]));
                let mut d = String::new();
                let at = |e: &El, k: &str| guides.value(e.attr(k)?).map(|v| v as f32);
                let pt = |e: &El| -> Option<(f32, f32)> { Some((at(e, "x")?, at(e, "y")?)) };
                let mut cur = (0.0f32, 0.0f32);
                for c in path.elements() {
                    let pts: Vec<(f32, f32)> = c.children_named("a:pt").filter_map(pt).collect();
                    match c.local() {
                        "moveTo" => {
                            if let Some(&(x, y)) = pts.first() {
                                d.push_str(&format!("M{x} {y} "));
                                cur = (x, y);
                            }
                        }
                        "lnTo" => {
                            if let Some(&(x, y)) = pts.first() {
                                d.push_str(&format!("L{x} {y} "));
                                cur = (x, y);
                            }
                        }
                        "cubicBezTo" if pts.len() == 3 => {
                            d.push_str(&format!("C{} {} {} {} {} {} ", pts[0].0, pts[0].1, pts[1].0, pts[1].1, pts[2].0, pts[2].1));
                            cur = pts[2];
                        }
                        "quadBezTo" if pts.len() == 2 => {
                            d.push_str(&format!("Q{} {} {} {} ", pts[0].0, pts[0].1, pts[1].0, pts[1].1));
                            cur = pts[1];
                        }
                        "arcTo" => {
                            // wR, hR, stAng, swAng (60000ths of a degree) from the current point.
                            let (wr, hr) = (at(c, "wR").unwrap_or(0.0), at(c, "hR").unwrap_or(0.0));
                            let st = at(c, "stAng").unwrap_or(0.0) / 60_000.0;
                            let sw = at(c, "swAng").unwrap_or(0.0) / 60_000.0;
                            let (a0, a1) = (st.to_radians(), (st + sw).to_radians());
                            let (cx, cy) = (cur.0 - wr * a0.cos(), cur.1 - hr * a0.sin());
                            // Flattened into line segments.
                            let n = ((sw.abs() / 10.0).ceil() as usize).max(2);
                            for k in 1..=n {
                                let a = a0 + (a1 - a0) * k as f32 / n as f32;
                                d.push_str(&format!("L{} {} ", cx + wr * a.cos(), cy + hr * a.sin()));
                            }
                            cur = (cx + wr * a1.cos(), cy + hr * a1.sin());
                        }
                        "close" => d.push_str("Z "),
                        _ => {}
                    }
                }
                let filled = path.attr("fill") != Some("none");
                let stroked = path.attr("stroke") != Some("0") && path.attr("stroke") != Some("false");
                paths.push((w, h, d.into(), filled, stroked));
            }
            return Geom::Paths(paths);
        }
        Geom::Preset("rect".into(), Vec::new())
    }

    /// One `wps:wsp` (or `pic:pic`) as a part placed at `rect` in the drawing.
    fn dml_part(&mut self, sp: &El, rect: [f32; 4], rot: f32, flips: (bool, bool)) -> Option<ShapePart> {
        let sp_pr = sp.child("wps:spPr").or_else(|| sp.child("pic:spPr")).or_else(|| sp.child("a:spPr"));
        let style = sp.child("wps:style").or_else(|| sp.child("a:style"));
        let mut part = ShapePart {
            rect,
            rot,
            flip_h: flips.0,
            flip_v: flips.1,
            geom: Self::dml_geom(sp_pr),
            fill: None,
            line: None,
            line_w: 0.0,
            image: None,
            text: Vec::new(),
            insets: [7.2, 3.6, 7.2, 3.6],
            v_align: VAlign::Top,
            fit_text: false,
            no_wrap: false,
            text_rot: 0.0,
            warp: None,
            effects: ShapeEffects::default(),
        };
        if sp.local() == "pic" {
            let rid = sp.find("a:blip").and_then(|b| b.attr("r:embed").or_else(|| b.attr("r:link")))?;
            part.image = self.media_for(rid);
        } else {
            part.fill = self.dml_fill(sp_pr, style);
            part.image = self.dml_image_fill(sp_pr);
            (part.line, part.line_w) = self.dml_line(sp_pr, style);
            part.effects = self.dml_effects(sp_pr, style);
            let body = sp.child("a:txSp").and_then(|t| t.child("a:txBody")).or_else(|| sp.child("a:txBody"));
            // The boxes of a chain have its number and their places in it.
            let chained = sp.child("wps:txbx").map(|t| (t, 0)).or_else(|| sp.child("wps:linkedTxbx").map(|t| (t, t.int("seq").unwrap_or(1))));
            part.effects.link = chained.and_then(|(t, seq)| Some((t.attr("id")?, seq))).map(|(id, seq)| {
                Arc::new(TextLink { id: format!("{id}/{seq}").into(), next: format!("{id}/{}", seq + 1).into() })
            });
            if let Some(tb) = sp.find("w:txbxContent") {
                let mut blocks = Vec::new();
                self.read_blocks(tb, &mut blocks, &mut FieldState::default(), false);
                part.text = blocks;
            } else if let Some(body) = body {
                let ink = style.and_then(|s| s.child("a:fontRef")).and_then(|f| self.dml_color(f, None));
                self.list_fonts(body);
                part.text = self.dml_text(body, ink, 1.0);
            }
            if let Some(b) = sp.child("wps:bodyPr").or_else(|| body.and_then(|t| t.child("a:bodyPr"))) {
                let ins = |n: &str, d: f32| b.int(n).map_or(d, |v| v as f32 / 12_700.0);
                part.insets = [ins("lIns", 7.2), ins("tIns", 3.6), ins("rIns", 7.2), ins("bIns", 3.6)];
                part.v_align = match b.attr("anchor") {
                    Some("ctr") => VAlign::Center,
                    Some("b") => VAlign::Bottom,
                    _ => VAlign::Top,
                };
                if let Some(warp) = b.child("a:prstTxWarp")
                    && let Some(name) = warp.attr("prst").filter(|w| *w != "textNoShape")
                {
                    part.warp = Some(name.into());
                    part.effects.warp_adj = adjust_values(warp);
                }
                part.no_wrap = b.attr("wrap") == Some("none");
                part.effects.text_rect = sp_pr.and_then(|p| custom_text_rect(p, p.child("a:custGeom")?));
                part.text_rot = match b.attr("vert") {
                    Some("vert" | "eaVert" | "mongolianVert") => 90.0,
                    Some("vert270") => 270.0,
                    _ => 0.0,
                };
                part.effects.lines_rightwards = b.attr("vert") == Some("mongolianVert");
                part.effects.east_upright = b.attr("vert") == Some("eaVert");
                if matches!(b.attr("upright"), Some("1" | "true")) {
                    part.effects.upright = Upright::InsideInsets;
                }
            }
            if sp.child("wps:txbx").is_some() {
                part.effects.ink = style.and_then(|s| s.child("a:fontRef")).and_then(|f| self.dml_color(f, None)).map(|c| Rgb(c >> 8));
                // Text keeps clear of an outline that isn't drawn too (measured in Word).
                if part.line.is_none() {
                    let width = self.dml_line_width(sp_pr, style).unwrap_or(0.0);
                    part.insets = part.insets.map(|i| i + width / 2.0);
                }
            }
        }
        Some(part)
    }

    /// The parts of a group, mapped from its child coordinates into `outer` (fractions).
    /// `emu` is the drawing's own size, which is the child coordinate space of a canvas
    /// (`wpc:wpc` has no `grpSpPr`, so its shapes are placed in the drawing's coordinates).
    fn dml_group(&mut self, g: &El, outer: [f32; 4], emu: (f32, f32), out: &mut Vec<ShapePart>) {
        let xf = g.child("wpg:grpSpPr").or_else(|| g.child("a:grpSpPr")).and_then(|p| p.child("a:xfrm"));
        let v = |e: Option<&El>, a: &str| e.and_then(|e| e.int(a)).unwrap_or(0) as f32;
        let (cox, coy) = match xf {
            Some(x) => (v(x.child("a:chOff"), "x"), v(x.child("a:chOff"), "y")),
            None => (0.0, 0.0),
        };
        // With a zero-sized locked canvas Word uses wp:extent and places the
        // top-left of the flattened shapes at the drawing origin.
        let auto_origin = g.local() == "lockedCanvas" && xf.is_some_and(|x| {
            v(x.child("a:chExt"), "cx") == 0.0 && v(x.child("a:chExt"), "cy") == 0.0
        });
        let start = out.len();
        let (cex, cey) = match xf.filter(|_| !auto_origin) {
            Some(x) => {
                // Without a size of its own the space of the group's shapes isn't scaled
                // (measured in Word).
                let size = |a, i: usize| Some(v(x.child("a:chExt"), a)).filter(|&s| s > 0.0).unwrap_or(outer[2 + i] * [emu.0, emu.1][i]).max(1.0);
                (size("cx", 0), size("cy", 1))
            }
            None => (emu.0.max(1.0), emu.1.max(1.0)),
        };
        for c in g.elements() {
            let (pr, is_group) = match c.name.as_str() {
                "wps:wsp" => (c.child("wps:spPr"), false),
                "pic:pic" => (c.child("pic:spPr"), false),
                "wpg:grpSp" => (c.child("wpg:grpSpPr"), true),
                "a:grpSp" => (c.child("a:grpSpPr"), true),
                "a:sp" | "a:cxnSp" | "a:pic" => (c.child("a:spPr"), false),
                "wpg:graphicFrame" => (None, false),
                _ => continue,
            };
            if c.name == "wpg:graphicFrame" {
                let Some(xf) = c.child("wpg:xfrm") else { continue };
                let (ox, oy) = (v(xf.child("a:off"), "x"), v(xf.child("a:off"), "y"));
                let (ex, ey) = (v(xf.child("a:ext"), "cx"), v(xf.child("a:ext"), "cy"));
                let rect = [
                    outer[0] + (ox - cox) / cex * outer[2],
                    outer[1] + (oy - coy) / cey * outer[3],
                    ex / cex * outer[2],
                    ey / cey * outer[3],
                ];
                let Some(chart) = c.find("c:chart") else { continue };
                let Some(path) = chart
                    .attr("r:id")
                    .and_then(|id| self.rel(id))
                    .map(|r| self.pkg.resolve(&self.part, &r.target))
                else {
                    continue;
                };
                let Some(cs) = self.pkg.xml(&path) else { continue };
                let accents: [u32; 6] =
                    std::array::from_fn(|i| self.theme.colors[4 + i].0 << 8 | 0xFF);
                let color = |e: &El| self.dml_color(e, None);
                out.extend(
                    super::chart::themed_chart_parts(
                        &cs,
                        units::emu_to_pt(ex as i64),
                        units::emu_to_pt(ey as i64),
                        &color,
                        accents,
                        self.chart_look(),
                    )
                    .into_iter()
                    .map(|mut part| {
                        part.rect = [
                            rect[0] + part.rect[0] * rect[2],
                            rect[1] + part.rect[1] * rect[3],
                            part.rect[2] * rect[2],
                            part.rect[3] * rect[3],
                        ];
                        part
                    }),
                );
                continue;
            }
            let xf = pr.and_then(|p| p.child("a:xfrm"));
            let (ox, oy) = (v(xf.and_then(|x| x.child("a:off")), "x"), v(xf.and_then(|x| x.child("a:off")), "y"));
            let (ex, ey) = (v(xf.and_then(|x| x.child("a:ext")), "cx"), v(xf.and_then(|x| x.child("a:ext")), "cy"));
            let rect = [outer[0] + (ox - cox) / cex * outer[2], outer[1] + (oy - coy) / cey * outer[3], ex / cex * outer[2], ey / cey * outer[3]];
            let rot = xf.and_then(|x| x.int("rot")).unwrap_or(0) as f32 / 60_000.0;
            let flips = (xf.and_then(|x| x.attr("flipH")) == Some("1"), xf.and_then(|x| x.attr("flipV")) == Some("1"));
            if is_group {
                self.dml_group(c, rect, emu, out);
            } else if let Some(p) = self.dml_part(c, rect, rot, flips) {
                out.push(p);
            }
        }
        // The group is mirrored and then turned as one, about its centre.
        let on = |a: &str| xf.and_then(|x| x.attr(a)).is_some_and(|v| matches!(v, "1" | "true"));
        let orient = (xf.and_then(|x| x.int("rot")).unwrap_or(0) as f32 / 60_000.0, on("flipH"), on("flipV"));
        if orient != (0.0, false, false) {
            for p in &mut out[start..] {
                let at = |axis: usize| (p.rect[axis] + (p.rect[axis + 2] - outer[axis + 2]) / 2.0 - outer[axis]) * [emu.0, emu.1][axis];
                let (dx, dy) = apply_orient(orient, at(0), at(1));
                p.rect[0] = outer[0] + (outer[2] - p.rect[2]) / 2.0 + dx / emu.0.max(1.0);
                p.rect[1] = outer[1] + (outer[3] - p.rect[3]) / 2.0 + dy / emu.1.max(1.0);
                (p.rot, p.flip_h, p.flip_v) = compose_orient(orient, (p.rot, p.flip_h, p.flip_v));
            }
        }
        if auto_origin {
            for axis in 0..2 {
                let min = out[start..].iter().map(|p| p.rect[axis]).fold(f32::INFINITY, f32::min);
                for p in &mut out[start..] {
                    p.rect[axis] -= min;
                }
            }
        }
    }

    /// A drawing that isn't a single picture: a shape, text box, group or canvas.
    fn read_shape_drawing(&mut self, d: &El, source: &El) -> Option<Drawing> {
        let (container, anchored) = match d.child("wp:inline") {
            Some(i) => (i, false),
            None => (d.child("wp:anchor")?, true),
        };
        let ext = container.child("wp:extent")?;
        let (cx, cy) = (ext.int("cx").unwrap_or(0), ext.int("cy").unwrap_or(0));
        let data = container.find("a:graphicData")?;
        let mut parts = Vec::new();
        let mut chart_data: Option<ChartData> = None;
        for c in data.elements() {
            match c.name.as_str() {
                "wps:wsp" => {
                    let xf = c.child("wps:spPr").and_then(|p| p.child("a:xfrm"));
                    let rot = xf.and_then(|x| x.int("rot")).unwrap_or(0) as f32 / 60_000.0;
                    let flips = (xf.and_then(|x| x.attr("flipH")) == Some("1"), xf.and_then(|x| x.attr("flipV")) == Some("1"));
                    if let Some(p) = self.dml_part(c, [0.0, 0.0, 1.0, 1.0], rot, flips) {
                        parts.push(p);
                    }
                }
                "wpg:wgp" => {
                    // A group is as big as it says itself, whatever the drawing does (measured in Word).
                    let own = c.child("wpg:grpSpPr").and_then(|p| p.child("a:xfrm")).and_then(|x| x.child("a:ext"));
                    let share = |n: &str, of: i64| own.and_then(|e| e.int(n)).filter(|&v| v > 0 && of > 0).map_or(1.0, |v| v as f32 / of as f32);
                    self.dml_group(c, [0.0, 0.0, share("cx", cx), share("cy", cy)], (cx as f32, cy as f32), &mut parts);
                }
                "wpc:wpc" | "lc:lockedCanvas" => self.dml_group(c, [0.0, 0.0, 1.0, 1.0], (cx as f32, cy as f32), &mut parts),
                "dgm:relIds" | "a:relIds" => {
                    // SmartArt: drawn from the diagram's saved drawing.
                    parts.extend(self.smartart_parts(c, cx as f32, cy as f32));
                }
                "c:chart" | "cx:chart" => {
                    // Drawn from the chart part's cached data (legacy DrawingML `c:` or Office 2016+ `cx:`).
                    let path = c.attr("r:id").and_then(|id| self.rel(id)).map(|r| self.pkg.resolve(&self.part, &r.target));
                    if let Some(cs) = path.as_deref().and_then(|p| self.pkg.xml(p)) {
                        let accents: [u32; 6] = std::array::from_fn(|i| self.theme.colors[4 + i].0 << 8 | 0xFF);
                        let color = |e: &El| self.dml_color(e, None);
                        parts.extend(super::chart::themed_chart_parts(&cs, units::emu_to_pt(cx), units::emu_to_pt(cy), &color, accents, self.chart_look()));
                        if let Some(sp) = cs.child("c:spPr").filter(|p| p.child("a:pattFill").is_some())
                            && let Some(tile) = self.dml_image_fill(Some(sp))
                            && let Some(ground) = parts.first_mut()
                        {
                            ground.image = Some(tile);
                            ground.effects.picture = self.dml_picture(sp.child("a:pattFill").unwrap());
                        }
                        chart_data = super::chart::extract_chart_data(&cs, path);
                    }
                }
                _ => {}
            }
        }
        if parts.is_empty() {
            return None;
        }
        let anchor = if anchored { self.read_anchor(container) } else { None };
        let pr = data.child("wps:wsp").and_then(|s| s.child("wps:spPr")).or_else(|| data.child("wpg:wgp").and_then(|g| g.child("wpg:grpSpPr")));
        let rot = pr.and_then(|p| p.child("a:xfrm")).and_then(|x| x.int("rot")).unwrap_or(0) as f32 / 60_000.0;
        parts[0].effects.on_side = self.turns && on_side(rot);
        if let Some(c) = data.child("lc:lockedCanvas") {
            let own = c.child("a:grpSpPr").and_then(|p| p.child("a:xfrm")).and_then(|x| x.child("a:ext"));
            let side = |n: &str, box_: i64| units::emu_to_pt(own.and_then(|e| e.int(n)).filter(|v| *v > 0).unwrap_or(box_));
            parts[0].effects.canvas = Some([side("cx", cx), side("cy", cy)]);
        }
        // The room for an in-line group with text in it is worked out anew, whatever the file says.
        let text_group = !anchored && data.child("wpg:wgp").is_some() && parts.iter().any(|p| !p.text.is_empty());
        let pad = match container.child("wp:effectExtent") {
            _ if text_group => group_pad(&parts, units::emu_to_pt(cx), units::emu_to_pt(cy), self.legacy),
            Some(e) => ["l", "t", "r", "b"].map(|n| (e.int(n).unwrap_or(0) as f32 / 12_700.0).max(0.0)),
            _ => [0.0; 4],
        };
        Some(Drawing { cx, cy, anchor, parts, chart_data, pad, source_xml: source.to_xml().into() })
    }
}

/// A list level numbers one paragraph style: the one it names if that one is on it, or else the first
/// that is. The others, but for ones based on it in the same list, only get its indents (measured in
/// Word).
fn levels_to_one_style(styles: &mut StyleSheet, numbering: &Numbering) {
    let level = |s: &Style| {
        let nr = s.para.numbering.flatten().filter(|_| s.kind == StyleKind::Paragraph)?;
        Some((numbering.resolved_abstract(numbering.abstract_of(nr.num_id)).map_or(i32::MIN ^ nr.num_id, |a| a.id), nr.level))
    };
    let mut owners: HashMap<(i32, u8), &Style> = HashMap::new();
    for s in &styles.styles {
        let Some(at) = level(s) else { continue };
        let named = numbering.abstract_num(at.0).and_then(|a| a.levels.iter().find(|l| l.ilvl == at.1)).is_some_and(|l| l.p_style.as_ref() == Some(&s.id));
        if named {
            owners.insert(at, s);
        } else {
            owners.entry(at).or_insert(s);
        }
    }
    let lost: Vec<(usize, ParaProps)> = (styles.styles.iter().enumerate())
        .filter_map(|(i, s)| {
            let owner = owners[&level(s)?];
            if styles.chain(&s.id).iter().any(|b| b.id == owner.id && b.para.numbering == s.para.numbering) {
                return None;
            }
            let nr = s.para.numbering.flatten()?;
            let mut para = numbering.level(nr.num_id, nr.level).map(|l| l.para.clone()).unwrap_or_default();
            para.merge_from(&s.para);
            para.numbering = Some(None);
            Some((i, para))
        })
        .collect();
    for (i, para) in lost {
        styles.styles[i].para = para;
    }
}

fn drawing_hidden(d: &El) -> bool {
    let props = d.child("wp:anchor").or_else(|| d.child("wp:inline")).and_then(|e| e.child("wp:docPr"));
    matches!(props.and_then(|p| p.attr("hidden")), Some("1" | "true" | "on"))
}

/// The orientation (turn in degrees, then flips, applied first) of something in `o2` inside something
/// in `o1`.
fn compose_orient((r1, h1, v1): (f32, bool, bool), (r2, h2, v2): (f32, bool, bool)) -> (f32, bool, bool) {
    (if h1 ^ v1 { r1 - r2 } else { r1 + r2 }, h1 ^ h2, v1 ^ v2)
}

fn apply_orient((rot, fh, fv): (f32, bool, bool), dx: f32, dy: f32) -> (f32, f32) {
    let x = if fh { -dx } else { dx };
    let y = if fv { -dy } else { dy };
    let (s, c) = rot.to_radians().sin_cos();
    (x * c - y * s, x * s + y * c)
}

/// Marks a turned VML drawing, by its first part, as on its side, and gives the room its corners
/// take beyond that box: whole pixels of 0.75pt, in line all on its right and bottom, with the
/// corners at its left and top standing out (measured in Word).
fn vml_turned(part: &mut ShapePart, rot: f32, cx: units::Emu, cy: units::Emu, inline: bool) -> [f32; 4] {
    if rot.rem_euclid(180.0).min(180.0 - rot.rem_euclid(180.0)) < 0.01 {
        return [0.0; 4];
    }
    part.effects.on_side = on_side(rot);
    let (w, h) = (units::emu_to_pt(cx), units::emu_to_pt(cy));
    let (sin, cos) = rot.to_radians().sin_cos();
    let spare = |size: f32, turned: f32, upright: f32| {
        let (lo, hi) = ((size - turned) / 1.5, (size + turned) / 1.5);
        (((hi - 0.01).ceil() - (lo + 0.01).floor()) * 0.75 - upright).max(0.0)
    };
    let (sw, sh) = if part.effects.on_side { (h, w) } else { (w, h) };
    let x = spare(w, (w * cos).abs() + (h * sin).abs(), sw);
    let y = spare(h, (w * sin).abs() + (h * cos).abs(), sh);
    if inline { [0.0, 0.0, x, y] } else { [x / 2.0, y / 2.0, x / 2.0, y / 2.0] }
}

fn preset_dash(name: Option<&str>) -> LineDash {
    match name {
        Some("dot") => LineDash::Dot,
        Some("dash") => LineDash::Dash,
        Some("dashDot") => LineDash::DashDot,
        Some("lgDash") => LineDash::LongDash,
        Some("lgDashDot") => LineDash::LongDashDot,
        Some("lgDashDotDot") => LineDash::LongDashDotDot,
        Some("sysDot") => LineDash::SysDot,
        Some("sysDash") => LineDash::SysDash,
        Some("sysDashDot") => LineDash::SysDashDot,
        Some("sysDashDotDot") => LineDash::SysDashDotDot,
        _ => LineDash::Solid,
    }
}

/// Where a VML shape with `style` floats, `extra_x` and `extra_y` off its position; `None` if it's in
/// line with the text.
fn vml_anchor(el: &El, style: &[(String, String)], extra_x: i64, extra_y: i64) -> Option<Anchor> {
    fn css_get<'a>(style: &'a [(String, String)], k: &str) -> Option<&'a str> {
        style.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    let css_emu = |style: &[(String, String)], k: &str| css_get(style, k).and_then(units::parse_length_twips).map(units::twips_to_emu);
    if css_get(style, "position") != Some("absolute") {
        return None;
    }
    let wrap_el = el.find("w10:wrap");
    // (Word doesn't go by `w10:wrap`'s `anchorx` and `anchory`.)
    let rel = |k: &str, text: AnchorRel| match css_get(style, k) {
        Some("left-margin-area" | "top-margin-area") => AnchorRel::StartMargin,
        Some("right-margin-area" | "bottom-margin-area") => AnchorRel::EndMargin,
        Some("inner-margin-area") => AnchorRel::InsideMargin,
        Some("outer-margin-area") => AnchorRel::OutsideMargin,
        Some("page") => AnchorRel::Page,
        Some("margin") => AnchorRel::Margin,
        Some("column") => AnchorRel::Column,
        Some("char") => AnchorRel::Paragraph,
        Some("line") => AnchorRel::Line,
        _ => text,
    };
    let align = |k: &str| match css_get(style, k) {
        Some("center") => Some(PosAlign::Center),
        Some("left" | "top") => Some(PosAlign::Start),
        Some("right" | "bottom") => Some(PosAlign::End),
        Some("inside") => Some(PosAlign::Inside),
        Some("outside") => Some(PosAlign::Outside),
        _ => None,
    };
    let wrap = match wrap_el.and_then(|w| w.attr("type")) {
        Some("topAndBottom") => Wrap::TopBottom,
        Some("tight") => Wrap::Tight,
        Some("through") => Wrap::Through,
        Some("square") => Wrap::Square,
        _ => Wrap::None,
    };
    let wrap_side = match wrap_el.and_then(|w| w.attr("side")) {
        Some("left") => WrapSide::Left,
        Some("right") => WrapSide::Right,
        Some("largest") => WrapSide::Largest,
        _ => WrapSide::BothSides,
    };
    let dist = [
        css_emu(style, "mso-wrap-distance-top").unwrap_or(0),
        css_emu(style, "mso-wrap-distance-bottom").unwrap_or(0),
        css_emu(style, "mso-wrap-distance-left").unwrap_or(114_300),
        css_emu(style, "mso-wrap-distance-right").unwrap_or(114_300),
    ];
    let fits = el.child("v:textbox").is_some_and(|tb| {
        let tb_style = vml_css(tb.attr("style"));
        css_get(&tb_style, "mso-fit-shape-to-text").is_some_and(|v| v.eq_ignore_ascii_case("t") || v.eq_ignore_ascii_case("true"))
    });
    let css_last = |k: &str| style.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let rel_size_dim = |pct_k: &str, rel_k: &str| -> Option<(RelSizeFrom, u32)> {
        let pct = css_last(pct_k)?.trim().parse::<u32>().ok().filter(|&v| v > 0)?;
        // VML `mso-{width,height}-percent` is in tenths of a percent; Anchor stores
        // thousandths of a percent (`wp14:pctWidth`). When omitted, VML relative sizing
        // defaults to the page (measured in Word).
        let from = match css_last(rel_k) {
            Some("margin") => RelSizeFrom::Margin,
            Some("left-margin-area") => RelSizeFrom::LeftMargin,
            Some("right-margin-area") => RelSizeFrom::RightMargin,
            Some("top-margin-area") => RelSizeFrom::TopMargin,
            Some("bottom-margin-area") => RelSizeFrom::BottomMargin,
            Some("inner-margin-area") => RelSizeFrom::InsideMargin,
            Some("outer-margin-area") => RelSizeFrom::OutsideMargin,
            _ => RelSizeFrom::Page,
        };
        Some((from, pct.saturating_mul(100)))
    };
    let rel_size = [
        rel_size_dim("mso-width-percent", "mso-width-relative"),
        rel_size_dim("mso-height-percent", "mso-height-relative").filter(|_| !fits),
    ];
    Some(Anchor {
        wrap,
        wrap_side,
        behind: css_get(style, "z-index").is_some_and(|z| z.starts_with('-')),
            height: vml_height(css_get(style, "z-index")),
        x: css_emu(style, "margin-left").or_else(|| css_emu(style, "left")).unwrap_or(0) + extra_x,
        y: css_emu(style, "margin-top").or_else(|| css_emu(style, "top")).unwrap_or(0) + extra_y,
        rel_x: rel("mso-position-horizontal-relative", AnchorRel::Column),
        rel_y: rel("mso-position-vertical-relative", AnchorRel::Paragraph),
        align_x: align("mso-position-horizontal"),
        align_y: align("mso-position-vertical"),
        pct_x: None,
        pct_y: None,
        dist,
        wrap_polygon: el.attr("wrapcoords").and_then(parse_vml_wrapcoords),
        allow_overlap: !el.attr("o:allowoverlap").is_some_and(|v| v == "f" || v.eq_ignore_ascii_case("false")),
        layout_in_cell: !el.attr("o:allowincell").is_some_and(|v| v == "f" || v.eq_ignore_ascii_case("false")),
        rel_size,
    })
}

/// The properties of a VML `style`, names in lower case.
fn vml_css(s: Option<&str>) -> Vec<(String, String)> {
    s.unwrap_or("").split(';').filter_map(|kv| kv.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned())).collect()
}

/// The room Word gives a legacy floating shape's outline: the half of it outside the box, in whole
/// pixels of 0.75pt (0.75pt a side for lines of 0.25 to 1.5pt, 1.5 for 3, 3 for 6), and its shadow's
/// reach (measured in Word).
pub(crate) fn outline_pad(part: &ShapePart) -> [f32; 4] {
    let outline = if part.line.is_some() { (part.line_w / 1.5).ceil() * 0.75 } else { 0.0 };
    part.effects.shadow.map_or([0.0; 4], |s| s.room()).map(|s| outline + s)
}

/// The room Word leaves around an in-line group with text in it, `w`×`h` points: for outlines that
/// stand out of its box, in steps of 1.5pt (measured in Word).
fn group_pad(parts: &[ShapePart], w: f32, h: f32, legacy: bool) -> [f32; 4] {
    const STEP: f32 = 1.5;
    let mut pad = [0.0f32; 4];
    for p in parts.iter().filter(|p| p.line.is_some() && p.rot == 0.0) {
        let half = p.line_w / 2.0;
        for (axis, size) in [(0, w), (1, h)] {
            let (start, end) = (p.rect[axis] * size - half, (p.rect[axis] + p.rect[axis + 2]) * size + half);
            pad[axis] = pad[axis].max((-start / STEP + 0.01).floor() * STEP);
            if end > size + 0.01 {
                pad[axis + 2] = pad[axis + 2].max((end / STEP - 0.01).ceil() * STEP - size);
            }
        }
    }
    if legacy {
        pad[2] = (pad[2] - STEP).max(0.0);
        pad[3] = (pad[3] - STEP).max(0.0);
    }
    pad
}

// Hidden VML stays in the original XML for round-trip, without a painted object.
fn vml_hidden(el: &El) -> bool {
    el.attr("style").unwrap_or("").rsplit(';')
        .filter_map(|kv| kv.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("visibility"))
        .is_some_and(|(_, v)| v.trim().eq_ignore_ascii_case("hidden"))
}

/// A VML colour: `#rgb`, `#rrggbb` or a named colour, ignoring any `[index]` suffix.
/// VML wrap coordinates use the shape's 21600-unit coordinate space, like DrawingML
/// `wp:wrapPolygon`. Preserve the contour so tight/through-wrapped legacy pictures do not
/// unnecessarily exclude text from the whole rectangular image box.
fn parse_vml_wrapcoords(s: &str) -> Option<Vec<(i32, i32)>> {
    let values: Vec<i32> = s
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|v| !v.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if values.len() < 6 || values.len() % 2 != 0 {
        return None;
    }
    Some(values.chunks_exact(2).map(|p| (p[0], p[1])).collect())
}

#[cfg(test)]
mod vml_wrap_tests {
    use super::parse_vml_wrapcoords;

    #[test]
    fn parses_vml_tight_wrap_contour() {
        assert_eq!(
            parse_vml_wrapcoords("-212 0 -212 21273 21600 21273 21600 0"),
            Some(vec![(-212, 0), (-212, 21273), (21600, 21273), (21600, 0)])
        );
        assert_eq!(
            parse_vml_wrapcoords("0,0 21600,0 21600,21600"),
            Some(vec![(0, 0), (21600, 0), (21600, 21600)])
        );
        assert_eq!(parse_vml_wrapcoords("0 0 21600 0"), None);
    }
}

/// VML `adj` values from a shape and its `v:shapetype`, where a shape's non-empty entries override
/// its type's defaults and omitted entries inherit them (measured in Word).
fn vml_adjs(el: &El, st: Option<&El>) -> [Option<i32>; 8] {
    let mut out = [None; 8];
    for src in [st.and_then(|t| t.attr("adj")), el.attr("adj")].into_iter().flatten() {
        for (i, tok) in src.split(',').enumerate().take(8) {
            if let Ok(v) = tok.trim().parse::<i32>() {
                out[i] = Some(v);
            }
        }
    }
    out
}

/// Evaluates VML `<v:formulas>` against `adjs` and the shape's `coordsize` (`w`, `h`).
fn eval_vml_formulas(el: &El, st: Option<&El>, adjs: &[Option<i32>; 8], w: f64, h: f64) -> Vec<Option<f64>> {
    let Some(fs) = el.child("v:formulas").or_else(|| st.and_then(|t| t.child("v:formulas"))) else {
        return Vec::new();
    };
    let mut vals: Vec<Option<f64>> = Vec::new();
    for f in fs.elements().filter(|e| e.name == "v:f") {
        let mut toks = f.attr("eqn").unwrap_or("").split_ascii_whitespace();
        let op = toks.next().unwrap_or("");
        let mut arg = |vals: &[Option<f64>]| -> Option<f64> {
            let t = toks.next()?;
            if let Some(i) = t.strip_prefix('#').and_then(|n| n.parse::<usize>().ok()) {
                Some(adjs.get(i).copied().flatten().unwrap_or(0) as f64)
            } else if let Some(i) = t.strip_prefix('@').and_then(|n| n.parse::<usize>().ok()) {
                vals.get(i).copied().flatten()
            } else {
                match t {
                    "width" => Some(w),
                    "height" => Some(h),
                    "xcenter" => Some(w / 2.0),
                    "ycenter" => Some(h / 2.0),
                    _ => t.parse::<f64>().ok(),
                }
            }
        };
        let res = match op {
            "val" => arg(&vals),
            "sum" => arg(&vals).and_then(|a| arg(&vals).and_then(|b| arg(&vals).map(|c| a + b - c))),
            "prod" => arg(&vals).and_then(|a| arg(&vals).and_then(|b| arg(&vals).map(|c| if c != 0.0 { a * b / c } else { 0.0 }))),
            "mid" => arg(&vals).and_then(|a| arg(&vals).map(|b| (a + b) / 2.0)),
            "abs" => arg(&vals).map(f64::abs),
            "min" => arg(&vals).and_then(|a| arg(&vals).map(|b| a.min(b))),
            "max" => arg(&vals).and_then(|a| arg(&vals).map(|b| a.max(b))),
            "if" => arg(&vals).and_then(|a| arg(&vals).and_then(|b| arg(&vals).map(|c| if a > 0.0 { b } else { c }))),
            "mod" => arg(&vals).and_then(|a| arg(&vals).and_then(|b| arg(&vals).map(|c| (a * a + b * b + c * c).sqrt()))),
            "atan2" => arg(&vals).and_then(|a| arg(&vals).map(|b| b.atan2(a).to_degrees() * 65536.0)),
            "sin" => arg(&vals).and_then(|a| arg(&vals).map(|b| a * (b / 65536.0).to_radians().sin())),
            "cos" => arg(&vals).and_then(|a| arg(&vals).map(|b| a * (b / 65536.0).to_radians().cos())),
            "cosatan2" => arg(&vals).and_then(|a| arg(&vals).and_then(|b| arg(&vals).map(|c| a * c.atan2(b).cos()))),
            "sinatan2" => arg(&vals).and_then(|a| arg(&vals).and_then(|b| arg(&vals).map(|c| a * c.atan2(b).sin()))),
            "sqrt" => arg(&vals).map(|a| a.max(0.0).sqrt()),
            "sumangle" => arg(&vals).and_then(|a| arg(&vals).and_then(|b| arg(&vals).map(|c| a + (b - c) * 65536.0))),
            "ellipse" => arg(&vals).and_then(|a| arg(&vals).and_then(|b| arg(&vals).map(|c| if b != 0.0 { c * (1.0 - (a / b).powi(2)).max(0.0).sqrt() } else { 0.0 }))),
            "tan" => arg(&vals).and_then(|a| arg(&vals).map(|b| a * (b / 65536.0).to_radians().tan())),
            _ => None,
        };
        vals.push(res);
    }
    vals
}

/// Parses VML path parameter list where `,` separates values (omitted values are `0`) and `@N`/`#N`
/// or a leading sign starts a new value even without a preceding comma.
fn parse_vml_path_args(raw: &str, formulas: &[Option<f64>], adjs: &[Option<i32>; 8]) -> Option<Vec<f32>> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Some(Vec::new());
    }
    let bytes = raw.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let mut need_val = true;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        match bytes[i] {
            b',' => {
                if need_val {
                    out.push(0.0);
                }
                i += 1;
                need_val = true;
            }
            b'@' | b'#' => {
                let kind = bytes[i];
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let idx: usize = raw[start..i].parse().ok()?;
                let v = if kind == b'@' {
                    formulas.get(idx)?.as_ref().copied()?
                } else {
                    adjs.get(idx).copied().flatten().unwrap_or(0) as f64
                };
                out.push(v as f32);
                need_val = false;
            }
            b'-' | b'+' | b'0'..=b'9' => {
                let start = i;
                if matches!(bytes[i], b'-' | b'+') {
                    i += 1;
                }
                let digits = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i == digits {
                    return None;
                }
                out.push(raw[start..i].parse::<i32>().ok()? as f32);
                need_val = false;
            }
            _ => return None,
        }
    }
    if need_val {
        out.push(0.0);
    }
    Some(out)
}

/// VML path from a shape or its `v:shapetype`, evaluating `v:formulas` and `adj`.
/// Leaves unsupported commands or unresolved formulas to the preset fallback.
fn vml_path(el: &El, st: Option<&El>) -> Option<Geom> {
    use std::fmt::Write;
    let own_path = el.attr("path").or_else(|| el.child("v:path").and_then(|p| p.attr("v")));
    let mut s = own_path.or_else(|| st.and_then(|t| t.attr("path").or_else(|| t.child("v:path").and_then(|p| p.attr("v")))))?.trim();
    let pair = |s: &str| {
        let (x, y) = s.split_once(',')?;
        Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?))
    };
    let (w, h) = pair(el.attr("coordsize").or_else(|| st.and_then(|t| t.attr("coordsize"))).unwrap_or("21600,21600"))?;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let origin_pair = |s: &str| {
        let coord = |v: &str| {
            let v = v.trim();
            if v.is_empty() { Some(0.0) } else { v.parse::<f32>().ok() }
        };
        let s = s.trim();
        if let Some((x, y)) = s.split_once(',') { Some((coord(x)?, coord(y)?)) } else { Some((coord(s)?, 0.0)) }
    };
    let (ox, oy) = origin_pair(el.attr("coordorigin").or_else(|| st.and_then(|t| t.attr("coordorigin"))).unwrap_or("0,0"))?;
    let adjs = vml_adjs(el, st);
    let formulas = eval_vml_formulas(el, st, &adjs, w as f64, h as f64);
    let mut paths = Vec::new();
    let mut d = String::new();
    let (mut fill, mut stroke) = (true, true);
    let (mut x, mut y) = (0., 0.);
    while !s.is_empty() {
        let cmd = ["nf", "ns", "al", "ar", "wr", "at", "wa", "qx", "qy", "m", "l", "c", "v", "r", "t", "x", "e"].into_iter().find(|c| s.starts_with(c))?;
        s = s[cmd.len()..].trim_start();
        match cmd {
            "nf" => fill = false,
            "ns" => stroke = false,
            "x" => d.push_str("Z "),
            "e" => {
                if !d.is_empty() {
                    paths.push((w, h, std::mem::take(&mut d).into(), fill, stroke));
                }
                (fill, stroke) = (true, true);
            }
            _ => {
                let end = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
                let vals = parse_vml_path_args(&s[..end], &formulas, &adjs)?;
                s = &s[end..];
                let mut args = vals.into_iter();
                let mut flat = cmd == "qx";
                while let Some(a) = args.next() {
                    let b = args.next()?;
                    if cmd == "al" {
                        // Around a centre, from an angle on by another, anticlockwise from the right.
                        let (rx, ry) = (args.next()?, args.next()?);
                        let [start, sweep] = [args.next()?, args.next()?].map(|a| (a / 65_536.0).to_radians());
                        let n = (sweep.to_degrees().abs().ceil() as usize).clamp(2, 720);
                        for i in 0..=n {
                            let t = start + sweep * i as f32 / n as f32;
                            (x, y) = (a + rx * t.cos() - ox, b - ry * t.sin() - oy);
                            write!(d, "{}{x} {y} ", if i == 0 { 'M' } else { 'L' }).ok()?;
                        }
                    } else if matches!(cmd, "c" | "v") {
                        let (px, py) = if cmd == "v" { (x, y) } else { (-ox, -oy) };
                        write!(d, "C{} {} {} {} ", px + a, py + b, px + args.next()?, py + args.next()?).ok()?;
                        (x, y) = (px + args.next()?, py + args.next()?);
                        write!(d, "{x} {y} ").ok()?;
                    } else if matches!(cmd, "qx" | "qy") {
                        // Quarters of ellipses, setting off level and upright in turn.
                        const K: f32 = 0.552_284_8;
                        let (tx, ty) = (a - ox, b - oy);
                        let (dx, dy) = ((tx - x) * K, (ty - y) * K);
                        let [bx, by, cx, cy] = if flat { [x + dx, y, tx, ty - dy] } else { [x, y + dy, tx - dx, ty] };
                        write!(d, "C{bx} {by} {cx} {cy} {tx} {ty} ").ok()?;
                        (x, y) = (tx, ty);
                        flat = !flat;
                    } else if matches!(cmd, "ar" | "wr" | "at" | "wa") {
                        // The last two pairs are rays from the ellipse centre.
                        let (rx, ry) = ((args.next()? - a) / 2., (args.next()? - b) / 2.);
                        if rx <= 0. || ry <= 0. { return None; }
                        let (cx, cy) = (a + rx, b + ry);
                        let angle = |u: f32, v: f32| ((v - cy) / ry).atan2((u - cx) / rx);
                        let start = angle(args.next()?, args.next()?);
                        let end = angle(args.next()?, args.next()?);
                        let dir = if matches!(cmd, "wr" | "wa") { 1. } else { -1. };
                        let sweep = dir * ((end - start) * dir).rem_euclid(std::f32::consts::TAU);
                        // Match DrawingML's ten-degree arc subdivision.
                        let n = ((sweep.to_degrees().abs() / 10.).ceil() as usize).max(2);
                        for i in 0..=n {
                            let t = start + sweep * i as f32 / n as f32;
                            (x, y) = (cx + rx * t.cos() - ox, cy + ry * t.sin() - oy);
                            let op = if d.is_empty() { 'M' } else { 'L' };
                            write!(d, "{op}{x} {y} ").ok()?;
                        }
                    } else {
                        (x, y) = if matches!(cmd, "r" | "t") { (x + a, y + b) } else { (a - ox, b - oy) };
                        let op = if matches!(cmd, "m" | "t") { 'M' } else { 'L' };
                        write!(d, "{op}{x} {y} ").ok()?;
                    }
                }
            }
        }
    }
    if !d.is_empty() {
        paths.push((w, h, d.into(), fill, stroke));
    }
    (!paths.is_empty()).then_some(Geom::Paths(paths))
}

pub(super) fn vml_fraction(v: &str) -> Option<f32> {
    let v = v.trim();
    if let Some(n) = v.strip_suffix('f') {
        n.parse::<f32>().ok().map(|n| n / 65536.0)
    } else if let Some(n) = v.strip_suffix('%') {
        n.parse::<f32>().ok().map(|n| n / 100.0)
    } else {
        v.parse::<f32>().ok()
    }
}

/// The colours of an `a:gradFill` along its line, or how it goes outwards (measured in Word, which
/// draws circles from the middle whatever the file says).
pub(super) fn dml_gradient(g: &El, color: &dyn Fn(&El) -> Option<u32>) -> (Option<LinearGradient>, Option<GradientPath>) {
    let angle = g.child("a:lin").and_then(|l| l.int("ang")).map_or(90.0, |v| v as f32 / 60_000.0);
    let stop = |gs: &El| Some(((gs.int("pos").unwrap_or(0) as f32 / 100_000.0).clamp(0.0, 1.0), color(gs)?));
    let mut stops: Vec<(f32, u32)> = g.child("a:gsLst").map(|l| l.children_named("a:gs").filter_map(stop).collect()).unwrap_or_default();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    if stops.len() < 2 {
        return (None, None);
    }
    let path = g.child("a:path").map(|p| {
        let to = |k: &str| p.child("a:fillToRect").and_then(|r| r.int(k)).map_or(0.0, |v| v as f32 / 100_000.0);
        let at = [(to("l") + 1.0 - to("r")) / 2.0, (to("t") + 1.0 - to("b")) / 2.0];
        match p.attr("path") {
            Some("rect") => GradientPath::Box(at),
            Some("shape") => GradientPath::Shape(at),
            _ => GradientPath::Circle,
        }
    });
    (Some(LinearGradient { angle, stops }), path)
}

fn vml_gradient(f: &El, start: u32, aspect: f32) -> Option<(LinearGradient, GradientBlend)> {
    if f.attr("type") != Some("gradient") {
        return None;
    }
    // VML zero runs upwards, ±90 runs left. Word scales the direction to the shape.
    let a = f.attr("angle").and_then(vml_fraction).unwrap_or(0.0).rem_euclid(180.0).to_radians();
    let angle = (-a.cos() * aspect).atan2(-a.sin()).to_degrees();
    let (stops, mut blend) = super::background::stops(f, start);
    // Only page backgrounds' colours go by brightness then (measured in Word).
    blend.bright &= blend.bell;
    Some((LinearGradient { angle, stops }, blend))
}

/// A `v:shadow` that's on. Its offset is on the page, however the shape is turned, and a filled
/// shape's outline has a part in it from 1.5pt (measured in Word). (The second copy of a double or
/// embossed one isn't drawn.)
fn vml_shadow(s: &El, fill: u32, line_w: f32) -> Option<ShapeShadow> {
    if !matches!(s.attr("on"), Some("t" | "true" | "True" | "1")) {
        return None;
    }
    let color = s.attr("color").and_then(|c| super::background::shade(c, fill).or_else(|| vml_color(c))).unwrap_or(0x808080);
    let opacity = s.attr("opacity").and_then(vml_fraction).unwrap_or(1.0).clamp(0.0, 1.0);
    let list = |k: &str| s.attr(k).unwrap_or("").split(',').map(|v| v.trim().to_owned()).collect::<Vec<_>>();
    let offset = list("offset");
    let [dx, dy] = [0, 1].map(|i| offset.get(i).and_then(|v| units::parse_length_twips(v)).map_or(2.0, units::twips_to_pt));
    let mut shadow = ShapeShadow { outline: line_w >= 1.5, ..ShapeShadow::new(dx, dy, color << 8 | (opacity * 255.0).round() as u32) };
    if s.attr("type") == Some("perspective") {
        let (matrix, origin) = (list("matrix"), list("origin"));
        let number = |l: &[String], i: usize, or: f32| l.get(i).and_then(|v| vml_fraction(v)).unwrap_or(or);
        (shadow.sx, shadow.sy) = (number(&matrix, 0, 1.0), number(&matrix, 3, 1.0));
        shadow.skew = [number(&matrix, 1, 0.0), number(&matrix, 2, 0.0)];
        // (The last two go by the EMU.)
        shadow.recede = [number(&matrix, 4, 0.0) * 12_700.0, number(&matrix, 5, 0.0) * 12_700.0];
        (shadow.ax, shadow.ay) = (0.5 + number(&origin, 0, 0.0), 0.5 + number(&origin, 1, 0.0));
    }
    Some(shadow)
}

pub(super) fn vml_color(v: &str) -> Option<u32> {
    let v = v.split_whitespace().next()?.to_ascii_lowercase();
    if let Some(h) = v.strip_prefix('#') {
        return match h.len() {
            3 => u32::from_str_radix(&h.chars().flat_map(|c| [c, c]).collect::<String>(), 16).ok(),
            6 => u32::from_str_radix(h, 16).ok(),
            _ => None,
        };
    }
    Some(match v.as_str() {
        "black" | "windowtext" => 0x000000,
        "white" | "window" => 0xFFFFFF,
        "infobackground" => 0xFFFFE1,
        "silver" => 0xC0C0C0,
        "gray" | "grey" => 0x808080,
        "red" => 0xFF0000,
        "maroon" => 0x800000,
        "yellow" => 0xFFFF00,
        "olive" => 0x808000,
        "lime" => 0x00FF00,
        "green" => 0x008000,
        "aqua" | "cyan" => 0x00FFFF,
        "teal" => 0x008080,
        "blue" => 0x0000FF,
        "navy" => 0x000080,
        "fuchsia" | "magenta" => 0xFF00FF,
        "purple" => 0x800080,
        _ => return None,
    })
}

/// A text watermark as Word makes one (VML WordArt in the header, named so Word's Watermark
/// dialog finds it): `width` points wide, a quarter as tall, centred on the margins, turned 315°
/// when `diagonal`, in `color` (RGB) at `opacity`.
pub fn watermark(text: &str, font: &str, color: u32, opacity: f32, diagonal: bool, width: f32) -> Option<Drawing> {
    let esc = crate::xml::escape;
    let formulas: String = ["sum #0 0 10800", "prod #0 2 1", "sum 21600 0 @1", "sum 0 0 @2", "sum 21600 0 @3", "if @0 @3 0", "if @0 21600 @1", "if @0 0 @2", "if @0 @4 21600", "mid @5 @6", "mid @8 @5", "mid @7 @8", "mid @6 @7", "sum @6 0 @5"]
        .iter()
        .map(|f| format!("<v:f eqn=\"{f}\"/>"))
        .collect();
    let rot = if diagonal { "rotation:315;" } else { "" };
    let pict = format!(
        concat!(
            "<w:pict><v:shapetype id=\"_x0000_t136\" coordsize=\"21600,21600\" o:spt=\"136\" adj=\"10800\" path=\"m@7,l@8,m@5,21600l@6,21600e\"><v:formulas>{formulas}</v:formulas>",
            "<v:path textpathok=\"t\" o:connecttype=\"custom\" o:connectlocs=\"@9,0;@10,10800;@11,21600;@12,10800\" o:connectangles=\"270,180,90,0\"/><v:textpath on=\"t\" fitshape=\"t\"/>",
            "<v:handles><v:h position=\"#0,bottomRight\" xrange=\"6629,14971\"/></v:handles><o:lock v:ext=\"edit\" text=\"t\" shapetype=\"t\"/></v:shapetype>",
            "<v:shape id=\"PowerPlusWaterMarkObject{id}\" o:spid=\"_x0000_s2049\" type=\"#_x0000_t136\" style=\"position:absolute;margin-left:0;margin-top:0;width:{w:.1}pt;height:{h:.1}pt;{rot}z-index:-251657216;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin\" o:allowincell=\"f\" fillcolor=\"#{color:06X}\" stroked=\"f\">",
            "<v:fill opacity=\"{opacity:.2}\"/><v:textpath style=\"font-family:&quot;{font}&quot;;font-size:1pt\" string=\"{text}\"/><w10:wrap anchorx=\"margin\" anchory=\"margin\"/></v:shape></w:pict>"
        ),
        formulas = formulas,
        id = 357_476_642u32,
        w = width,
        h = width / 4.0,
        rot = rot,
        color = color & 0xFF_FFFF,
        opacity = opacity.clamp(0.0, 1.0),
        font = esc(font),
        text = esc(text),
    );
    text_path_drawing(&pict)
}

/// The WordArt of a `w:pict` that comes with its shape type.
pub(crate) fn text_path_drawing(pict: &str) -> Option<Drawing> {
    let root = crate::xml::parse(format!("<x{}>{pict}</x>", crate::xml::all_ooxml_decls()).as_bytes()).ok()?;
    let el = root.child("w:pict")?;
    let ty = el.child("v:shapetype")?;
    Reader::read_vml_textpath(el, &HashMap::from([(ty.attr("id")?.to_owned(), ty.clone())]))
}

/// Parses `w:cnfStyle` into a 12-bit mask (ECMA-376 §17.4.8):
/// bit 0=firstRow, 1=lastRow, 2=firstColumn, 3=lastColumn, 4=oddVBand, 5=evenVBand,
/// 6=oddHBand, 7=evenHBand, 8=firstRowLastColumn (NE), 9=firstRowFirstColumn (NW),
/// 10=lastRowLastColumn (SE), 11=lastRowFirstColumn (SW).
fn read_cnf_style(e: &El) -> u16 {
    let mut mask = 0u16;
    if let Some(v) = e.val() {
        for (i, b) in v.bytes().take(12).enumerate() {
            if b == b'1' {
                mask |= 1 << i;
            }
        }
    }
    const ATTRS: &[(&str, u16)] = &[
        ("w:firstRow", 1 << 0),
        ("w:lastRow", 1 << 1),
        ("w:firstColumn", 1 << 2),
        ("w:lastColumn", 1 << 3),
        ("w:oddVBand", 1 << 4),
        ("w:evenVBand", 1 << 5),
        ("w:oddHBand", 1 << 6),
        ("w:evenHBand", 1 << 7),
        ("w:firstRowLastColumn", 1 << 8),
        ("w:firstRowFirstColumn", 1 << 9),
        ("w:lastRowLastColumn", 1 << 10),
        ("w:lastRowFirstColumn", 1 << 11),
    ];
    for &(name, bit) in ATTRS {
        if let Some(v) = e.attr(name) {
            if matches!(v, "0" | "false" | "off") {
                mask &= !bit;
            } else {
                mask |= bit;
            }
        }
    }
    mask
}

fn parse_note_restart(v: &str) -> NoteRestart {
    match v {
        "eachSect" => NoteRestart::EachSect,
        "eachPage" => NoteRestart::EachPage,
        _ => NoteRestart::Continuous,
    }
}

fn read_note_props(e: &El) -> NoteProps {
    NoteProps {
        pos: e.child("w:pos").and_then(|c| c.val()).map(Into::into),
        fmt: e.child("w:numFmt").and_then(|c| c.val()).map(NumFormat::parse),
        start: e.child("w:numStart").and_then(|c| c.int("w:val")).map(|v| v.max(1) as u32),
        restart: e.child("w:numRestart").and_then(|c| c.val()).map(parse_note_restart),
    }
}

/// Whether a drawing is a watermark Word's Watermark dialog made (or this one).
pub fn is_watermark(d: &Drawing) -> bool {
    d.source_xml.contains("PowerPlusWaterMarkObject")
}

/// Sizes drawings given as a share of a page measure (`wp14:sizeRelH`/`sizeRelV`) from the page
/// geometry of the section each sits in, as Word does.
fn resolve_rel_sizes(blocks: &mut [Block], hfs: &mut [HeaderFooter], final_sect: &Section, settings: &Settings) {
    let margins = |s: &Section| s.effective_margins(false, settings.mirror_margins, settings.gutter_at_top);
    let resolve_hf = |hfs: &mut [HeaderFooter], sect: &Section| {
        for idx in [sect.headers.default, sect.headers.first, sect.headers.even, sect.footers.default, sect.footers.first, sect.footers.even].into_iter().flatten() {
            if let Some(hf) = hfs.get_mut(idx as usize) {
                for b in &mut hf.blocks {
                    rel_size_block(b, sect, margins(sect));
                }
            }
        }
    };
    // A paragraph carrying a section's properties ends that section.
    let mut start = 0;
    for i in 0..blocks.len() {
        let sect = match &blocks[i] {
            Block::Para(p) => p.section.clone(),
            Block::Table(_) => None,
        };
        if let Some(sect) = sect {
            for b in &mut blocks[start..=i] {
                rel_size_block(b, &sect, margins(&sect));
            }
            resolve_hf(hfs, &sect);
            start = i + 1;
        }
    }
    for b in &mut blocks[start..] {
        rel_size_block(b, final_sect, margins(final_sect));
    }
    resolve_hf(hfs, final_sect);
}

/// Left, right, top and bottom.
type PageMargins = (i32, i32, i32, i32);

fn rel_size_block(b: &mut Block, sect: &Section, margins: PageMargins) {
    let has = |a: &Option<Anchor>| a.as_ref().is_some_and(|a| a.rel_size.iter().any(Option::is_some));
    match b {
        Block::Para(p) => {
            let nested = |o: &Inline| matches!(o, Inline::Shape(d) if d.parts.iter().any(|pt| !pt.text.is_empty()));
            if !p.objects.iter().any(|o| match o {
                Inline::Image(i) => has(&i.anchor),
                Inline::Shape(d) => has(&d.anchor),
                _ => false,
            } || nested(o))
            {
                return;
            }
            for o in &mut Arc::make_mut(p).objects {
                match o {
                    Inline::Image(i) => {
                        if let Some(a) = &i.anchor {
                            let (cx, cy) = rel_extent(a, sect, margins, i.cx, i.cy);
                            i.set_size(cx, cy);
                        }
                    }
                    Inline::Shape(d) => {
                        let d = Arc::make_mut(d);
                        if let Some(a) = &d.anchor {
                            (d.cx, d.cy) = rel_extent(a, sect, margins, d.cx, d.cy);
                        }
                        for part in &mut d.parts {
                            for b in &mut part.text {
                                rel_size_block(b, sect, margins);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Block::Table(t) => {
            for row in &mut Arc::make_mut(t).rows {
                for cell in &mut row.cells {
                    for b in &mut cell.blocks {
                        rel_size_block(b, sect, margins);
                    }
                }
            }
        }
    }
}

/// A drawing's (width, height) in EMUs, effects included, with its relative sizes on an odd page
/// applied, whole twips to the nearest (measured in Word).
fn rel_extent(a: &Anchor, s: &Section, margins: PageMargins, cx: i64, cy: i64) -> (i64, i64) {
    let (left, right, top, bottom) = margins;
    let share = |rel: Option<(RelSizeFrom, u32)>, own: i64, size: i32, start: i32, end: i32, down: bool| {
        rel.map_or(own, |(from, pct)| (from.length(size as f32, start as f32, end as f32, down, false) as i64 * pct as i64 + 50_000) / 100_000 * 635)
    };
    (share(a.rel_size[0], cx, s.page_w, left, right, false), share(a.rel_size[1], cy, s.page_h, top, bottom, true))
}

/// `rgb` with `share` (of 255) of its lightness left, up to white for a tint or down to black for a
/// shade. Word reckons in whole steps, 1530 (six times 255) to a turn of hue, full saturation and
/// white, and cuts off every remainder: right for all 2400 colours measured, in text, fills and rules.
fn lightened(rgb: Rgb, share: u8, tint: bool) -> Rgb {
    const FULL: i32 = 1530;
    let [r, g, b] = [16, 8, 0].map(|at| (rgb.0 >> at & 0xFF) as i32);
    let (max, min, share) = (r.max(g).max(b), r.min(g).min(b), share as i32);
    if share == 255 {
        return rgb;
    }
    let (d, sum) = (max - min, max + min);
    let (hue, sat) = if d == 0 {
        (0, 0)
    } else {
        let hue = if max == r {
            (g - b) * 255 / d
        } else if max == g {
            510 + (b - r) * 255 / d
        } else {
            1020 + (r - g) * 255 / d
        };
        (hue, d * FULL / sum.min(510 - sum))
    };
    let light = 3 * sum * share / 255 + if tint { FULL - 6 * share } else { 0 };
    let high = light + if 2 * light <= FULL { light * sat / FULL } else { sat - light * sat / FULL };
    let low = 2 * light - high;
    let channel = |hue: i32| {
        let v = match hue.rem_euclid(FULL) {
            h @ ..255 => low + (high - low) * h / 255,
            255..765 => high,
            h @ 765..1020 => low + (high - low) * (1020 - h) / 255,
            _ => low,
        };
        (v / 6) as u32
    };
    Rgb(channel(hue + 510) << 16 | channel(hue) << 8 | channel(hue - 510))
}

/// Hue (0..1), saturation and lightness (0..1) of an RGB colour.
fn rgb_to_hsl(r: u32, g: u32, b: u32) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s, l)
}

/// The RGB colour of a hue, saturation and lightness (see [`rgb_to_hsl`]).
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u32, u32, u32) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(1.0) * 6.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let ch = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    (ch(r), ch(g), ch(b))
}

/// A VML text box's `inset` (left, top, right, bottom in points). A number without a unit is in EMUs,
/// one left out keeps its default, and spaces and semicolons separate too (measured in Word).
fn vml_insets(inset: &str) -> [f32; 4] {
    let mut out = [7.2, 3.6, 7.2, 3.6];
    let mut side = 0;
    for part in inset.split([',', ';']) {
        if part.trim().is_empty() {
            side += 1;
        }
        for v in part.split_whitespace() {
            let pt = match v.parse::<f32>() {
                Ok(emu) => Some(emu / 12700.0),
                Err(_) => units::parse_length_twips(v).map(units::twips_to_pt),
            };
            if let (Some(pt), Some(o)) = (pt, out.get_mut(side)) {
                *o = pt;
                side += 1;
            }
        }
    }
    out
}

/// What a paragraph gives the first one inside it: its direct formatting and the text before it.
#[derive(Default)]
struct Enclosing {
    props: ParaProps,
    content: El,
}

/// Whether a paragraph (or a link or run in it) has paragraphs, tables or runs where only text belongs.
fn holds_strays(e: &El) -> bool {
    e.elements().any(|c| match c.name.as_str() {
        "w:p" | "w:tbl" => true,
        "w:r" => e.name == "w:r" || holds_strays(c),
        "w:hyperlink" => holds_strays(c),
        "w:t" => c.elements().next().is_some(),
        _ => false,
    })
}

/// The content of a paragraph, link or run that `holds_strays`, in order: paragraphs and tables as they
/// are, the rest as proper runs and links. A run inside another keeps only its own formatting, a break
/// inside `w:t` breaks and a tab there is ignored (measured in Word).
fn split_strays(e: &El, out: &mut Vec<El>) {
    let run = |c: El| {
        let mut r = El::new("w:r");
        r.children.extend(e.child("w:rPr").cloned().map(Node::El));
        r.children.push(Node::El(c));
        r
    };
    for c in e.elements() {
        match c.name.as_str() {
            "w:pPr" | "w:rPr" => {}
            "w:hyperlink" if holds_strays(c) => {
                let mut parts = Vec::new();
                split_strays(c, &mut parts);
                out.extend(parts.into_iter().map(|part| {
                    if matches!(part.name.as_str(), "w:p" | "w:tbl") {
                        return part;
                    }
                    let mut link = El::new(&c.name);
                    link.attrs = c.attrs.clone();
                    link.children.push(Node::El(part));
                    link
                }));
            }
            "w:r" if holds_strays(c) => split_strays(c, out),
            "w:t" if e.name == "w:r" && c.elements().next().is_some() => split_text(c, &run, out),
            _ if e.name != "w:r" || matches!(c.name.as_str(), "w:p" | "w:tbl" | "w:r") => out.push(c.clone()),
            _ => out.push(run(c.clone())),
        }
    }
}

/// `split_strays` for a `w:t`, whose own text `run` makes a run of.
fn split_text(t: &El, run: &impl Fn(El) -> El, out: &mut Vec<El>) {
    let keep = t.attr("xml:space") == Some("preserve");
    for (i, n) in t.children.iter().enumerate() {
        match n {
            Node::Text(s) => {
                // Spaces after a break stay, those at the ends don't (measured in Word).
                let mut s = s.replace(['\r', '\n'], " ");
                if !keep {
                    s = s.trim_end_matches([' ', '\t']).replace('\t', " ");
                    if i == 0 {
                        s = s.trim_start().to_owned();
                    }
                }
                let mut own = El::new("w:t");
                own.attrs.push(("xml:space".into(), "preserve".into()));
                own.children.push(Node::Text(s));
                out.push(run(own));
            }
            Node::El(c) => match c.name.as_str() {
                "w:tab" => {}
                "w:t" => split_text(c, run, out),
                "w:r" if holds_strays(c) => split_strays(c, out),
                "w:p" | "w:tbl" | "w:r" => out.push(c.clone()),
                _ => out.push(run(c.clone())),
            },
        }
    }
}

/// Without an explicit or inherited `xml:space="preserve"`, edge spaces go and tabs become spaces.
fn run_text(t: &El) -> String {
    let text = t.text().replace(['\r', '\n'], " ");
    if t.attr("xml:space") == Some("preserve") {
        return text;
    }
    text.trim_matches([' ', '\t']).replace('\t', " ")
}

/// The colour of a `w:shd`: its pattern's share of `w:color` over `w:fill`, automatically black and
/// white, unless there's nothing but an automatic fill (measured in Word).
pub(super) fn shading(shd: &El) -> Option<Rgb> {
    let color = |k: &str| shd.attr(k).filter(|c| *c != "auto").and_then(hex_or_name);
    let (fore, back) = (color("w:color"), color("w:fill"));
    let share = match shd.val().unwrap_or("clear") {
        "nil" => return None,
        "clear" => 0,
        "solid" => 1000,
        "pct12" => 125,
        "pct37" => 375,
        "pct62" => 625,
        "pct87" => 875,
        "diagCross" => 750,
        "thinHorzStripe" | "thinVertStripe" | "thinReverseDiagStripe" | "thinDiagStripe" => 250,
        "thinHorzCross" | "thinDiagCross" => 430,
        "horzStripe" | "vertStripe" | "reverseDiagStripe" | "diagStripe" | "horzCross" => 500,
        v => v.strip_prefix("pct").and_then(|p| p.parse::<u32>().ok()).filter(|p| *p <= 100).map_or(0, |p| p * 10),
    };
    if share == 0 && fore.is_none() && back.is_none() {
        return None;
    }
    Some(crate::halftone(fore.unwrap_or(Rgb(0)), back.unwrap_or(Rgb(0xFFFFFF)), share))
}

/// The stripes of a `w:shd`, as Word prints them; the shares of `w:color` print as one colour.
fn shade_pattern(shd: &El) -> Option<ShadePattern> {
    let dots = match shd.val()? {
        "horzStripe" => 0xFFFF_FFFF_0000_0000,
        "vertStripe" => 0xF0F0_F0F0_F0F0_F0F0,
        "reverseDiagStripe" => 0xF078_3C1E_0F87_C3E1,
        "diagStripe" => 0x0F1E_3C78_F0E1_C387,
        "horzCross" => 0xF0F0_F0F0_0F0F_0F0F,
        "diagCross" => 0xFF7E_3C7E_FFE7_C3E7,
        "thinHorzStripe" => 0xFFFF_0000_0000_0000,
        "thinVertStripe" => 0xC0C0_C0C0_C0C0_C0C0,
        "thinReverseDiagStripe" => 0xC060_3018_0C06_0381,
        "thinDiagStripe" => 0x0306_0C18_3060_C081,
        "thinHorzCross" => 0xFFFF_C0C0_C0C0_C0C0,
        "thinDiagCross" => 0xD870_70D8_8D07_078D,
        _ => return None,
    };
    let color = |k: &str| shd.attr(k).filter(|c| *c != "auto").and_then(hex_or_name);
    Some(ShadePattern { dots, fore: color("w:color").unwrap_or(Rgb::BLACK), back: color("w:fill").unwrap_or(Rgb::WHITE), mean: shading(shd)? })
}

/// Where a camera sees the points of what it looks at (the matrix's rows), if it's not in front of
/// it. Those that see things smaller further away aren't followed. (The angles of the named ones are
/// measured in Word.)
fn camera_view(c: &El) -> Option<[[f32; 2]; 2]> {
    let prst = c.attr("prst")?;
    if prst.starts_with("perspective") || prst.starts_with("legacyPerspective") {
        return None;
    }
    if let Some(r) = c.child("a:rot") {
        let [lat, lon, rev] = ["lat", "lon", "rev"].map(|k| (r.int(k).unwrap_or(0) as f32 / 60_000.0).to_radians().sin_cos());
        let (x, y) = ([lon.1, lon.0 * lat.0], [0.0, lat.1]);
        let spin = |[x, y]: [f32; 2]| [x * rev.1 + y * rev.0, y * rev.1 - x * rev.0];
        let (x, y) = (spin(x), spin(y));
        let m = [[x[0], y[0]], [x[1], y[1]]];
        return (m != [[1.0, 0.0], [0.0, 1.0]]).then_some(m);
    }
    // Seen from 35.26 degrees above and 45 to a side, or from 18 above and 26 or 64 to it.
    const ISO: [f32; 3] = [0.7071, 0.4082, 0.8165];
    const NEAR: [f32; 3] = [0.8988, 0.1355, 0.9511];
    const WIDE: [f32; 3] = [0.4384, 0.2777, 0.9511];
    let side = |[x, down, y]: [f32; 3], by: f32| Some([[x, 0.0], [by * down, y]]);
    let flat = |a: [f32; 3], b: [f32; 3], by: f32| Some([[a[0], -by * b[0]], [by * a[1], b[1]]]);
    match prst.strip_prefix("isometric")? {
        "LeftDown" | "RightDown" => side(ISO, 1.0),
        "LeftUp" | "RightUp" => side(ISO, -1.0),
        "TopUp" | "BottomUp" => flat(ISO, ISO, -1.0),
        "TopDown" | "BottomDown" => flat(ISO, ISO, 1.0),
        "OffAxis1Left" | "OffAxis4Right" => side(WIDE, 1.0),
        "OffAxis2Right" | "OffAxis3Left" => side(WIDE, -1.0),
        "OffAxis2Left" | "OffAxis3Right" => side(NEAR, 1.0),
        "OffAxis1Right" | "OffAxis4Left" => side(NEAR, -1.0),
        "OffAxis1Top" | "OffAxis4Bottom" => flat(NEAR, WIDE, -1.0),
        "OffAxis2Top" | "OffAxis3Bottom" => flat(NEAR, WIDE, 1.0),
        _ => None,
    }
}

/// The point of a box an `algn` names, as shares of its width and height.
fn rect_align(algn: Option<&str>) -> (f32, f32) {
    match algn.unwrap_or("b") {
        "tl" => (0.0, 0.0),
        "t" => (0.5, 0.0),
        "tr" => (1.0, 0.0),
        "l" => (0.0, 0.5),
        "ctr" => (0.5, 0.5),
        "r" => (1.0, 0.5),
        "bl" => (0.0, 1.0),
        "br" => (1.0, 1.0),
        _ => (0.5, 1.0),
    }
}

/// A length of a Word 2010 text effect, in points.
fn w14_pt(e: &El, key: &str) -> f32 {
    e.int(key).unwrap_or(0).clamp(0, 20_116_800) as f32 / 12_700.0
}

fn with_alpha(c: Rgb, alpha: f32) -> u32 {
    (c.0 << 8) | (alpha * 255.0).round() as u32
}

/// A colour of WordprocessingML's: `RRGGBB`, or a name.
fn hex_or_name(v: &str) -> Option<Rgb> {
    Rgb::from_hex(v).or_else(|| Rgb::from_name(v))
}

/// The named values of a custom geometry (`a:avLst`, `a:gdLst`) in a shape of a size.
struct Guides<'a> {
    size: [f64; 2],
    named: HashMap<&'a str, f64>,
}

impl<'a> Guides<'a> {
    fn of(sp_pr: &El, geom: &'a El) -> Self {
        let ext = sp_pr.child("a:xfrm").and_then(|x| x.child("a:ext"));
        let mut guides = Guides { size: ["cx", "cy"].map(|k| ext.and_then(|e| e.int(k)).unwrap_or(0) as f64), named: HashMap::new() };
        for gd in ["a:avLst", "a:gdLst"].into_iter().filter_map(|l| geom.child(l)).flat_map(|l| l.children_named("a:gd")) {
            if let Some((name, v)) = gd.attr("name").zip(gd.attr("fmla").and_then(|f| guides.formula(f))) {
                guides.named.insert(name, v);
            }
        }
        guides
    }

    /// A number, one of the names given, or one of those every shape has.
    fn value(&self, name: &str) -> Option<f64> {
        if let Some(v) = name.parse().ok().or_else(|| self.named.get(name).copied()) {
            return Some(v);
        }
        let [w, h] = self.size;
        let part = |prefix: &str, of: f64| name.strip_prefix(prefix)?.parse::<f64>().ok().filter(|d| *d > 0.0).map(|d| of / d);
        Some(match name {
            "l" | "t" => 0.0,
            "r" | "w" => w,
            "b" | "h" => h,
            "hc" => w / 2.0,
            "vc" => h / 2.0,
            "ss" => w.min(h),
            "ls" => w.max(h),
            "3cd4" => 16_200_000.0,
            "3cd8" => 8_100_000.0,
            "5cd8" => 13_500_000.0,
            "7cd8" => 18_900_000.0,
            _ => return part("wd", w).or_else(|| part("hd", h)).or_else(|| part("ssd", w.min(h))).or_else(|| part("cd", 21_600_000.0)),
        })
    }

    fn formula(&self, f: &str) -> Option<f64> {
        let mut words = f.split_whitespace();
        let op = words.next()?;
        let v: Vec<f64> = words.map(|w| self.value(w)).collect::<Option<_>>()?;
        let turn = |a: f64| (a / 60_000.0).to_radians();
        let angle = |r: f64| r.to_degrees() * 60_000.0;
        Some(match (op, &v[..]) {
            ("val", [x]) => *x,
            ("*/", [x, y, z]) => if *z == 0.0 { 0.0 } else { x * y / z },
            ("+-", [x, y, z]) => x + y - z,
            ("+/", [x, y, z]) => if *z == 0.0 { 0.0 } else { (x + y) / z },
            ("?:", [x, y, z]) => if *x > 0.0 { *y } else { *z },
            ("abs", [x]) => x.abs(),
            ("max", [x, y]) => x.max(*y),
            ("min", [x, y]) => x.min(*y),
            ("pin", [x, y, z]) => y.min(*z).max(*x),
            ("sqrt", [x]) => x.max(0.0).sqrt(),
            ("mod", [x, y, z]) => (x * x + y * y + z * z).sqrt(),
            ("sin", [x, y]) => x * turn(*y).sin(),
            ("cos", [x, y]) => x * turn(*y).cos(),
            ("tan", [x, y]) => x * turn(*y).tan(),
            ("at2", [x, y]) => angle(y.atan2(*x)),
            ("cat2", [x, y, z]) => x * z.atan2(*y).cos(),
            ("sat2", [x, y, z]) => x * z.atan2(*y).sin(),
            _ => return None,
        })
    }
}

/// The text box of a custom geometry, in fractions of the shape.
fn custom_text_rect(sp_pr: &El, geom: &El) -> Option<[f32; 4]> {
    let rect = geom.child("a:rect")?;
    let guides = Guides::of(sp_pr, geom);
    let mut r = [0.0; 4];
    for (i, side) in ["l", "t", "r", "b"].into_iter().enumerate() {
        r[i] = (guides.value(rect.attr(side)?)? / Some(guides.size[i % 2]).filter(|s| *s > 0.0)?) as f32;
    }
    (r[2] > r[0] && r[3] > r[1] && r != [0.0, 0.0, 1.0, 1.0]).then_some(r)
}

/// A preset's named adjust values (`a:avLst`).
fn adjust_values(preset: &El) -> Vec<(Arc<str>, i64)> {
    let value = |gd: &El| {
        let val = gd.attr("fmla").and_then(|f| f.strip_prefix("val ")).and_then(|v| v.trim().parse().ok())?;
        Some((Arc::from(gd.attr("name").unwrap_or("")), val))
    };
    preset.find("a:avLst").map(|l| l.children_named("a:gd").filter_map(value).collect()).unwrap_or_default()
}

/// All of a `w14:shadow`, whose offset and colour are `s`.
fn text_cast(e: &El, s: &TextShadow) -> ShapeShadow {
    let (dist, dir) = (s.dist as f32 / 12_700.0, s.dir.to_radians());
    let [sx, sy] = ["w14:sx", "w14:sy"].map(|k| e.int(k).unwrap_or(100_000) as f32 / 100_000.0);
    let skew = ["w14:kx", "w14:ky"].map(|k| (e.int(k).unwrap_or(0) as f32 / 60_000.0).to_radians().tan());
    let (ax, ay) = rect_align(e.attr("w14:algn"));
    ShapeShadow { sx, sy, ax, ay, blur: s.blur as f32 / 12_700.0, skew, ..ShapeShadow::new(dist * dir.cos(), dist * dir.sin(), with_alpha(s.color, s.alpha)) }
}

/// The height of a VML shape in the stack; one that doesn't say is at 0.
fn vml_height(z: Option<&str>) -> u32 {
    Anchor::vml_height(z.and_then(|z| z.trim().parse().ok()).unwrap_or(0))
}
