//! The document canvas: pages drawn from the layout's display list, pointer selection, caret.

use std::sync::Arc;

use quire_layout::{DrawStyle, Item, Kind, ObjBox, Page, ParaPlace};
use quire_model::units;
use quire_model::*;
use rune::tok::{Family, TextStyle};
use rune::{Color, Cursor, Cx, Drag, El, GrowthSpec, Phase, ScrollSpec, Tx, col, el, row, text, text_input};

use crate::state::{App, DOC_SCROLL, PAGE_GAP};
use crate::theme;

/// A document colour for text and lines (see `theme::ink`).
pub fn rgb(c: Rgb) -> Color {
    theme::ink(c.0)
}

/// A document colour for fills (see `theme::paper`).
fn fill_rgb(c: Rgb) -> Color {
    theme::paper(c.0)
}

/// One run of text drawn with its baseline at `baseline` (page points).
fn frag(s: &str, st: &DrawStyle, x: f32, baseline: f32, k: f32, out: &mut Vec<El>) {
    frag_marked(s, st, x, 0.0, baseline, k, &[], &[], out);
}

/// Spelling and grammar marks as Docs draws them: red and blue waves under the words.
fn proof_marks(misspelled: &[(usize, usize)], grammar: &[(usize, usize)], k: f32) -> Vec<rune::text::TextDecoration> {
    let wave = |a: usize, b: usize, c: Color| rune::text::TextDecoration::underline(a..b).wavy().color(c).thickness((0.9 * k).max(1.0));
    let blue = if theme::dark_pages() { Color::srgb(0x8AB4F8) } else { Color::srgb(0x1A73E8) };
    grammar.iter().map(|&(a, b)| wave(a, b, blue)).chain(misspelled.iter().map(|&(a, b)| wave(a, b, Color::srgb(0xD93025)))).collect()
}

/// `frag` with misspelled and grammar-flagged byte ranges (relative to `s`) underlined.
#[allow(clippy::too_many_arguments)]
fn frag_marked(s: &str, st: &DrawStyle, x: f32, frag_w: f32, baseline: f32, k: f32, misspelled: &[(usize, usize)], grammar: &[(usize, usize)], out: &mut Vec<El>) {
    if s.is_empty() || st.hidden {
        return;
    }
    let lh = (st.css_ascent + st.css_descent).max(st.size * 0.5);
    let mut ts = TextStyle::new(st.size * k, if st.bold { 700.0 } else { 400.0 }).family(Family::Named(st.family)).lh(lh * k);
    if st.italic {
        ts = ts.italic();
    }
    if st.letter_spacing != 0.0 {
        ts = ts.tracking(st.letter_spacing * k);
    }
    let base = baseline - st.shift;
    let y0 = (base - st.css_ascent) * k;
    // Rune's `scale_xy` scales around the element's center; shift right so the scaled left edge stays at `x`.
    let sx_shift = if (st.scale_x - 1.0).abs() > 0.005 && frag_w > 0.0 {
        frag_w * (1.0 - 1.0 / st.scale_x) * 0.5
    } else {
        0.0
    };
    let make = |dx: f32, dy: f32, col: Color| {
        let mut el = text(s.to_owned()).font(ts).color(col).absolute((x + sx_shift + dx) * k, y0 + dy * k);
        if (st.scale_x - 1.0).abs() > 0.005 {
            el = el.scale_xy(st.scale_x, 1.0);
        }
        el
    };
    if st.shadow {
        let off = (st.size * 0.06).clamp(0.5, 2.0);
        out.push(make(off, off, Color::srgba_u8(0, 0, 0, 72)));
    }
    if st.outline {
        let o = (st.size * 0.035).clamp(0.35, 1.0);
        let col = rgb(st.color);
        for (dx, dy) in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o)] {
            out.push(make(dx, dy, col));
        }
        let mut e = make(0.0, 0.0, Color::WHITE);
        if !misspelled.is_empty() || !grammar.is_empty() {
            e = e.text_decorations(proof_marks(misspelled, grammar, k));
        }
        out.push(e);
        return;
    }
    let mut e = make(0.0, 0.0, rgb(st.color));
    if !misspelled.is_empty() || !grammar.is_empty() {
        e = e.text_decorations(proof_marks(misspelled, grammar, k));
    }
    out.push(e);
}

fn rect(x: f32, y: f32, w: f32, h: f32, c: Color, k: f32) -> El {
    el().absolute(x * k, y * k).size((w * k).max(0.5), (h * k).max(0.5)).fill(c)
}

/// Draws a placed paragraph's lines: highlights, text, decorations, list label and objects.
fn draw_para(app: &App, pp: &ParaPlace, k: f32, out: &mut Vec<El>, images: &mut Vec<El>) {
    let pl = &pp.layout;
    let sh = &pl.shaped;
    // Bookmarks people made show as a flag in the margin beside their line.
    if pp.story == Story::Body
        && let Some(p) = app.ed.doc.para(Story::Body, &pp.path)
    {
        for m in &p.markers {
            if let MarkerKind::BookmarkStart { name, .. } = &m.kind
                && !name.starts_with('_')
            {
                let li = pl.lines.iter().position(|l| (m.at as usize) < l.bytes.end as usize).unwrap_or(pl.lines.len().saturating_sub(1));
                if pp.lines.contains(&(li as u32)) {
                    let y = pp.line_top(li) + 1.0;
                    out.push(rune::icon(&crate::icons::BOOKMARK, (12.0 * k).max(9.0)).color(theme::accent()).absolute((pp.x - 16.0) * k, y * k).help(name.to_string()));
                }
            }
        }
    }
    let misspelled = if app.prefs.spellcheck { crate::proof::misspelled(&sh.text) } else { std::rc::Rc::from([]) };
    let grammar: Vec<(usize, usize)> = if app.prefs.grammar && app.prefs.spellcheck && crate::cmd::checks_grammar(app, pp.story, &pp.path) {
        crate::proof::grammar(&sh.text).iter().filter(|i| !app.grammar_ignored.contains(&(sh.text[i.start..i.end].to_owned(), i.message.clone()))).map(|i| (i.start, i.end)).collect()
    } else {
        Vec::new()
    };
    for li in pp.lines.clone() {
        let li = li as usize;
        let line = &pl.lines[li];
        let top = pp.line_top(li);
        let baseline = top + line.baseline;
        if li == 0
            && let Some((label, lx)) = &pl.label
        {
            frag(&label.text, &label.style, pp.x + lx, baseline, k, out);
        }
        for ld in pl.leaders.iter().filter(|ld| ld.line as usize == li) {
            let st = &sh.styles[ld.style as usize];
            frag(&ld.text, st, pp.x + ld.x, baseline, k, out);
        }
        for (x, y, w, h, c, style) in quire_layout::char_border_edges(pl, li) {
            for (x, y, w, h) in quire_layout::dashes(pp.x + x, baseline + y, w, h, style) {
                out.push(rect(x, y, w, h, rgb(c), k));
            }
        }
        for f in pl.frags.iter().filter(|f| f.line as usize == li) {
            let st = &sh.styles[f.style as usize];
            let x = pp.x + f.x;
            if let Some(h) = st.highlight {
                out.push(rect(x, baseline - st.css_ascent - st.shift, f.w, st.css_ascent + st.css_descent, fill_rgb(h), k));
            }
            let (fa, fb) = (f.bytes.start as usize, f.bytes.end as usize);
            let s = &sh.text[fa..fb];
            // The caret's own word isn't marked while it's being typed.
            let typing_at = (app.ed.sel.is_collapsed() && app.ed.sel.focus.story == pp.story && app.ed.sel.focus.path == pp.path).then(|| app.ed.sel.focus.off());
            let clip = |list: &[(usize, usize)]| -> Vec<(usize, usize)> {
                list.iter().filter(|&&(a, b)| a < fb && b > fa && typing_at.is_none_or(|c| c < a || c > b)).map(|&(a, b)| (a.max(fa) - fa, b.min(fb) - fa)).collect()
            };
            frag_marked(s, st, x, f.w, baseline, k, &clip(&misspelled), &clip(&grammar), out);
            let thick = st.underline_thickness.max(0.6);
            if st.underline != Underline::None {
                let y = baseline - st.shift - st.underline_pos;
                let ucol = rgb(st.underline_color.unwrap_or(st.color));
                for (ux, uw) in quire_layout::underline_spans(pl, f, st.underline) {
                    let ux = pp.x + ux;
                    match st.underline {
                        Underline::None => {}
                        Underline::Single | Underline::Words => {
                            out.push(rect(ux, y, uw, thick, ucol, k));
                        }
                        Underline::Double => {
                            let t = (thick * 0.85).max(0.5);
                            out.push(rect(ux, y, uw, t, ucol, k));
                            out.push(rect(ux, y + t * 2.1, uw, t, ucol, k));
                        }
                        Underline::Thick => {
                            out.push(rect(ux, y, uw, thick * 1.9, ucol, k));
                        }
                        Underline::Dotted => {
                            for (dx, dy, dw, dh) in quire_layout::dashes(ux, y, uw, thick, BorderStyle::Dotted) {
                                out.push(rect(dx, dy, dw, dh, ucol, k));
                            }
                        }
                        Underline::Dashed => {
                            for (dx, dy, dw, dh) in quire_layout::dashes(ux, y, uw, thick, BorderStyle::Dashed) {
                                out.push(rect(dx, dy, dw, dh, ucol, k));
                            }
                        }
                        Underline::Wave => {
                            let pts: Vec<[f32; 2]> = quire_layout::wave_points(0.0, 0.0, uw, (thick * 1.1).max(0.9), (thick * 2.2).max(1.8))
                                .into_iter()
                                .map(|p| [p[0] * k, p[1] * k])
                                .collect();
                            let sh = rune::Shape::new().stroke_with(pts, false, (thick * 0.85 * k).max(0.75), rune::LineCap::Round, ucol);
                            out.push(el().absolute(ux * k, (y + thick * 0.5) * k).size(1.0, 1.0).shape(sh).inert());
                        }
                    }
                }
            }
            if st.strike || st.dstrike {
                let y = baseline - st.shift - st.size * 0.28;
                out.push(rect(x, y, f.w, thick, rgb(st.color), k));
                if st.dstrike {
                    out.push(rect(x, y - thick * 2.0, f.w, thick, rgb(st.color), k));
                }
            }
        }
        for o in pl.objs.iter().filter(|o| o.line as usize == li) {
            match sh.objects.get(o.index as usize) {
                Some(ObjBox::Image { w, h, media, crop, adjust, floating: false }) => {
                    images.push(cropped_image_el(app, media, pp.x + o.x, baseline - h, *w, *h, *crop, adjust, k));
                }
                Some(ObjBox::Text { text: t, style, .. }) => {
                    let st = &sh.styles[*style as usize];
                    frag(t, st, pp.x + o.x, baseline, k, out);
                }
                Some(ObjBox::Math { parts, .. }) => {
                    let x0 = pp.x + o.x;
                    let ink = parts.iter().find_map(|(_, _, p)| if let quire_layout::math::Piece::Text(_, st) = p { Some(rgb(st.color)) } else { None }).unwrap_or(Color::BLACK);
                    for (px, py, piece) in parts.iter() {
                        let (x, y) = (x0 + px, baseline + py);
                        match piece {
                            quire_layout::math::Piece::Text(t, st) => frag(t, st, x, y, k, out),
                            quire_layout::math::Piece::Rule(w, h) => out.push(rect(x, y, *w, *h, ink, k)),
                            quire_layout::math::Piece::Line(pts, w) => {
                                let pts: Vec<[f32; 2]> = pts.iter().map(|p| [p[0] * k, p[1] * k]).collect();
                                let sh = rune::Shape::new().stroke_with(pts, false, (w * k).max(0.75), rune::LineCap::Round, ink);
                                out.push(el().absolute(x * k, y * k).size(1.0, 1.0).shape(sh).inert());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // Non-printing characters: spaces, tabs, breaks and the paragraph mark.
        if app.prefs.nonprinting {
            let mark = Color::srgb(0x7BAAF7);
            let st = &sh.styles[sh.mark_style as usize];
            let ms = TextStyle::new(st.size * k, 400.0).lh((st.css_ascent + st.css_descent) * k);
            let glyph = |g: &str, x: f32, out: &mut Vec<El>| out.push(text(g.to_owned()).font(ms).color(mark).absolute(x * k, (baseline - st.css_ascent) * k).inert());
            for c in line.clusters.clone() {
                let cl = &sh.clusters[c as usize];
                let x = pp.x + pl.xs[c as usize];
                match cl.kind {
                    Kind::Space => glyph("·", x + pl.advs[c as usize] / 2.0 - st.size * 0.12, out),
                    Kind::Tab => glyph("→", x + (pl.advs[c as usize] - st.size * 0.6).max(0.0) / 2.0, out),
                    Kind::LineBreak => glyph("↵", x, out),
                    _ => {}
                }
            }
            if li + 1 == pl.lines.len() {
                glyph("¶", pp.x + line.right.max(line.left) + 1.0, out);
            }
        }
    }
}

fn draw_items(app: &App, items: &[Item], k: f32, out: &mut Vec<El>, faded: bool) {
    let mut images = Vec::new();
    let mut text_layer = Vec::new();
    let mut front = Vec::new();
    for it in items {
        match it {
            Item::Para(pp) => draw_para(app, pp, k, &mut text_layer, &mut images),
            // Thin rectangles are rules and borders (ink); the rest are fills (shading, cells).
            Item::Rect { x, y, w, h, color } => out.push(rect(*x, *y, *w, *h, if w.min(*h) < 2.5 { rgb(*color) } else { fill_rgb(*color) }, k)),
            Item::Line { x, y, w, h, color, style } => {
                for (x, y, w, h) in quire_layout::dashes(*x, *y, *w, *h, *style) {
                    out.push(rect(x, y, w, h, rgb(*color), k));
                }
            }
            Item::Image { x, y, w, h, media, crop, adjust, front: f, .. } => {
                let e = cropped_image_el(app, media, *x, *y, *w, *h, *crop, adjust, k);
                if *f { front.push(e) } else { images.push(e) }
            }
            Item::Shape { x, y, w, h, drawing, text, front: f, .. } => {
                let target = if *f { &mut front } else { &mut images };
                drawing_els(app, drawing, *x, *y, *w, *h, k, target);
                // The shape's own text sits on its fill, in its layer, turned and stretched with it.
                for t in text {
                    if t.upright() || t.cx <= 0.0 || t.cy <= 0.0 {
                        draw_items(app, &t.items, k, target, false);
                        continue;
                    }
                    let mut els = Vec::new();
                    draw_items(app, &t.items, k, &mut els, false);
                    // A box centred on the turning point, so its default origin is that point.
                    target.push(el().absolute(0.0, 0.0).size(2.0 * t.cx * k, 2.0 * t.cy * k).rotate(t.rot.to_radians()).scale_xy(t.scale[0], t.scale[1]).children(els).inert());
                }
            }
            Item::Label { x, baseline, text, style } => frag(text, style, *x, *baseline, k, &mut text_layer),
        }
    }
    out.extend(images);
    if faded {
        out.extend(text_layer.into_iter().map(|e| e.opacity(0.45)));
        out.extend(front.into_iter().map(|e| e.opacity(0.45)));
    } else {
        out.extend(text_layer);
        out.extend(front);
    }
}

fn rgba(c: u32) -> Color {
    if theme::dark_pages() {
        return theme::paper(c >> 8).alpha(c as u8 as f32 / 255.0);
    }
    Color::srgba_u8((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// A drawing's parts: filled and stroked outlines, and pictures.
#[allow(clippy::too_many_arguments)]
fn drawing_els(app: &App, d: &Drawing, x: f32, y: f32, w: f32, h: f32, k: f32, out: &mut Vec<El>) {
    for part in &d.parts {
        let [rx, ry, rw, rh] = part.rect;
        let (px, py, pw, ph) = (x + rx * w, y + ry * h, (rw * w).max(0.1), (rh * h).max(0.1));
        if let Some(media) = &part.image {
            out.push(image_el(app, media, px, py, pw, ph, k));
            continue;
        }
        let mut sh = rune::Shape::new();
        let contours = quire_layout::geom::part_contours(part, pw * k, ph * k);
        let lw = (part.line_w * k).max(0.75);
        // Drop shadow behind the shape.
        if let Some(shadow) = part.effects.shadow {
            let (sdx, sdy) = (shadow.dx * k, shadow.dy * k);
            for c in &contours {
                let shifted: Vec<[f32; 2]> = c.points.iter().map(|p| [p[0] + sdx, p[1] + sdy]).collect();
                if c.fill && c.closed && (part.fill.is_some() || part.effects.gradient.is_some()) {
                    sh = sh.fill(shifted, rgba(shadow.color));
                } else if c.stroke && part.line.is_some() {
                    sh = sh.stroke_with(shifted, c.closed, lw, rune::LineCap::Butt, rgba(shadow.color));
                }
            }
        }
        for c in contours {
            if c.fill && c.points.len() >= 3 {
                if let Some(grad) = &part.effects.gradient {
                    for (strip, col) in quire_layout::geom::gradient_strips(&c.points, grad, 24) {
                        sh = sh.fill(strip, rgba(c.fill_mod.apply(col)));
                    }
                } else if let Some(f) = part.fill {
                    sh = sh.fill(c.points.clone(), rgba(c.fill_mod.apply(f)));
                }
            }
            if c.stroke
                && let Some(l) = part.line
            {
                if part.effects.line_dash == LineDash::Solid {
                    sh = sh.stroke_with(c.points.clone(), c.closed, lw, rune::LineCap::Butt, rgba(l));
                } else {
                    for seg in quire_layout::geom::dash_polyline(&c.points, c.closed, part.effects.line_dash, lw) {
                        sh = sh.stroke_with(seg, false, lw, rune::LineCap::Butt, rgba(l));
                    }
                }
                if !c.closed && (part.effects.head_end != ArrowEnd::None || part.effects.tail_end != ArrowEnd::None) {
                    for ah in quire_layout::geom::arrow_heads(&c.points, lw, part.effects.head_end, part.effects.tail_end) {
                        if ah.fill && ah.closed {
                            sh = sh.fill(ah.points, rgba(l));
                        } else if ah.stroke {
                            sh = sh.stroke_with(ah.points, ah.closed, lw, rune::LineCap::Butt, rgba(l));
                        }
                    }
                }
            }
        }
        out.push(el().absolute(px * k, py * k).size(pw * k, ph * k).shape(sh).inert());
    }
}

/// An image at page box `(x, y, w, h)`: its pixels once decoded, a placeholder before, and a
/// labelled box for formats we can't show.
fn image_el(app: &App, media: &Arc<str>, x: f32, y: f32, w: f32, h: f32, k: f32) -> El {
    let e = el().absolute(x * k, y * k).size((w * k).max(1.0), (h * k).max(1.0));
    match app.decoded.get(media) {
        Some(img) if img.error().is_none() => e.pixels(img.pixels()),
        None if app.rastering.contains(media) && !app.raster_failed.contains(media) => e.fill(Color::srgb(0xF8F9FA)),
        None if !app.raster_failed.contains(media) && app.ed.doc.media(media).is_some() => {
            app.want_media.borrow_mut().push(media.clone());
            e.fill(Color::srgb(0xF8F9FA))
        }
        _ => e.fill(Color::srgb(0xF1F3F4)).outline(1.0, 0.0, Color::srgb(0xDADCE0)).center().clip_soft(0.0).child(
            rune::icon(&crate::icons::IMAGE, (h * k * 0.4).clamp(8.0, 32.0)).color(Color::srgb(0x9AA0A6)),
        ),
    }
}

/// An image cropped by `crop`: the whole picture, offset inside a box that clips it; recoloured
/// and see-through as `adjust` says.
#[allow(clippy::too_many_arguments)]
fn cropped_image_el(app: &App, media: &Arc<str>, x: f32, y: f32, w: f32, h: f32, crop: [f32; 4], adjust: &ImageAdjust, k: f32) -> El {
    // A recoloured picture is its own decoded image, asked for until a worker makes it.
    let shown = if adjust.recolors() {
        let key = App::adjusted_key(media, adjust);
        if !app.decoded.contains_key(&key) && !app.raster_failed.contains(&key) {
            app.want_adjusted.borrow_mut().push((media.clone(), *adjust));
        }
        if app.decoded.contains_key(&key) { key } else { media.clone() }
    } else {
        media.clone()
    };
    let e = if crop.iter().all(|c| c.abs() <= 1e-4) {
        image_el(app, &shown, x, y, w, h, k)
    } else {
        let (fx, fy, fw, fh) = Image::uncropped(crop, x, y, w, h);
        el().absolute(x * k, y * k).size((w * k).max(1.0), (h * k).max(1.0)).clip_rounded(0.0).child(image_el(app, &shown, fx - x, fy - y, fw, fh, k))
    };
    if adjust.transparency > 1e-4 { e.opacity(1.0 - adjust.transparency.clamp(0.0, 1.0)) } else { e }
}

fn page_el(app: &App, i: usize) -> El {
    let k = app.k();
    let page: &Page = &app.layout.pages[i];
    let mut kids: Vec<El> = Vec::with_capacity(256);
    let in_hf = matches!(app.ed.sel.focus.story, Story::HeaderFooter(_));
    if let Some(bg) = app.ed.doc.settings.page_color() {
        kids.push(rect(0.0, 0.0, page.w, page.h, fill_rgb(bg), k));
    }
    draw_items(app, &page.hf_items, k, &mut kids, !in_hf);
    draw_items(app, &page.items, k, &mut kids, in_hf);
    // Header/footer editing guides, and the options bar under the one being edited.
    if in_hf {
        kids.push(rect(0.0, page.header_bottom + 4.0, page.w, 0.75, theme::accent(), k));
        kids.push(rect(0.0, page.footer_top - 4.0, page.w, 0.75, theme::accent(), k));
        if let Story::HeaderFooter(idx) = app.ed.sel.focus.story
            && let Some(hf) = app.ed.doc.header_footers.get(idx as usize)
            && (page.header == Some(idx) || page.footer == Some(idx))
        {
            let is_header = hf.kind == HfKind::Header;
            let y = if is_header { (page.header_bottom + 8.0) * k } else { (page.footer_top - 8.0) * k - 34.0 };
            let first = app.ed.doc.section_at(0).title_page || app.ed.doc.final_section.title_page;
            let chip = |label: &'static str, on: Option<bool>, f: fn(&mut App, &mut Tx)| {
                row()
                    .h(28.0)
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .radius(4.0)
                    .hover(theme::hover())
                    .cursor(Cursor::Pointer)
                    .children(on.map(|on| {
                        el().size(14.0, 14.0)
                            .radius(2.0)
                            .outline(1.5, 0.0, if on { theme::accent() } else { theme::icon() })
                            .fill(if on { theme::accent() } else { Color::TRANSPARENT })
                            .center()
                            .children(on.then(|| text("✓").font(TextStyle::new(10.0, 700.0)).color(Color::WHITE)))
                    }))
                    .child(text(label).font(TextStyle::new(13.0, 400.0)).color(theme::text()))
                    .on_press(f)
            };
            kids.push(
                row()
                    .key("hf-bar")
                    .absolute(page.margin_left * k, y)
                    .h(34.0)
                    .px(4.0)
                    .gap(4.0)
                    .center_y()
                    .radius(6.0)
                    .fill(Color::WHITE)
                    .shadow(1.0, 6.0, Color::srgba_u8(60, 64, 67, 60))
                    .child(chip("Different first page", Some(first), |s, tx| crate::cmd::run(s, crate::cmd::Cmd::FirstPageHeader, tx)))
                    .child(el().w(1.0).h(18.0).fill(theme::divider()))
                    .child(chip("Options", None, |s, tx| crate::cmd::run(s, crate::cmd::Cmd::HeaderFooterOptions, tx)))
                    .child(el().w(1.0).h(18.0).fill(theme::divider()))
                    .child(chip(if is_header { "Remove header" } else { "Remove footer" }, None, |s, tx| crate::cmd::run(s, crate::cmd::Cmd::RemoveHeaderFooter, tx))),
            );
        }
    }
    crate::comments::highlights(app, i, k, &mut kids);
    // Table column edges: a resize cursor, and the guide while dragging.
    for t in app.layout.tables.iter().filter(|t| t.page as usize == i) {
        for e in t.edges.iter().skip(1) {
            kids.push(el().absolute(e * k - 3.0, t.top * k).size(6.0, ((t.bottom - t.top) * k).max(1.0)).cursor(Cursor::ResizeColumn));
        }
    }
    if let Some((t, _, x)) = &app.col_drag
        && t.page as usize == i
    {
        kids.push(el().absolute(x * k - 0.5, t.top * k).size(1.5, ((t.bottom - t.top) * k).max(1.0)).fill(Color::srgb(0x1A73E8)).inert());
    }
    // Find matches: all in pale yellow, the current one stronger.
    if (app.find_bar || app.dialog == Some(crate::state::Dialog::FindReplace)) && !app.find.matches.is_empty() {
        for (n, (path, r)) in app.find.matches.iter().enumerate() {
            let a = Pos::new(Story::Body, path.clone(), r.start);
            let b = Pos::new(Story::Body, path.clone(), r.end);
            let c = if n == app.find.current { Color::srgba_u8(249, 171, 0, 140) } else { Color::srgba_u8(252, 232, 178, 200) };
            for (p, x, y, w, h) in app.layout.selection_rects(&app.ed.doc, &a, &b) {
                if p as usize == i {
                    kids.push(rect(x, y, w, h, c, k));
                }
            }
        }
    }
    // Selection and caret; a selected image or shape gets a frame with handles instead.
    let sel = &app.ed.sel;
    let image = app.ed.selected_image().and_then(|(pos, img)| app.layout.image_box(&pos, app.caret_page).map(|b| (pos, img.clone(), b)));
    let shape = if image.is_none() {
        app.ed.selected_shape().and_then(|(pos, d)| app.layout.shape_box(&pos, app.caret_page).map(|b| (pos, d.clone(), b)))
    } else {
        None
    };
    if let Some((pos, img, b)) = image {
        if b.page as usize == i {
            if app.crop_mode.as_ref() == Some(&pos) {
                crop_frame(app, &img, &b, k, &mut kids);
            } else {
                image_frame(app, &img, &b, k, &mut kids);
            }
        }
    } else if let Some((pos, drawing, b)) = shape {
        if b.page as usize == i {
            if app.inline_shape_edit
                && let Some((ref tpos, part_idx)) = app.shape_target
                && *tpos == pos
            {
                shape_inline_editor(app, &drawing, part_idx, &b, k, &mut kids);
            } else {
                shape_frame(app, &drawing, &b, k, &mut kids);
            }
        }
    } else if !sel.is_collapsed() {
        for (p, x, y, w, h) in app.layout.selection_rects(&app.ed.doc, sel.start(), sel.end()) {
            if p as usize == i {
                kids.push(rect(x, y, w, h, theme::selection(), k));
            }
        }
        // Drop-target caret while dragging selected text to a new position.
        if let Some((_, _, Some(drop_pos))) = &app.text_drag
            && let Some((p, x, y, h)) = app.layout.caret(drop_pos, app.caret_page)
            && p as usize == i
        {
            kids.push(el().absolute(x * k - 1.0, y * k).size(2.0, (h * k).max(10.0)).fill(theme::accent()));
        }
    } else if let Some((p, x, y, h)) = app.layout.caret(&sel.focus, app.caret_page)
        && p as usize == i
    {
        // Composition text sits inline at the caret with a crisp backdrop, underline, and preedit cursor.
        let mut cx = x;
        if !app.preedit.is_empty() {
            let size = (h * 0.8).max(9.0);
            let st = TextStyle::new(size * k, 400.0);
            let char_w = |s: &str| -> f32 {
                s.chars().map(|c| if c.is_ascii() { size * 0.56 } else { size * 0.96 }).sum()
            };
            let full_w = char_w(&app.preedit).max(size * 0.6);
            kids.push(rect(x - 1.0, y, full_w + 2.0, h, Color::srgba_u8(255, 255, 255, 240), k));
            kids.push(text(app.preedit.clone()).font(st).color(Color::BLACK).absolute(x * k, y * k));
            kids.push(rect(x, y + h - 0.5, full_w, 1.0, theme::accent(), k));
            let cur_byte = app
                .preedit_cursor
                .map(|(_, e)| e.min(app.preedit.len()))
                .unwrap_or(app.preedit.len());
            let prefix = app.preedit.get(..cur_byte).unwrap_or(&app.preedit);
            cx += char_w(prefix);
        }
        let phase = ((app.now - app.blink_epoch) / 0.53) as i64;
        let visible = phase % 2 == 0 || app.now - app.blink_epoch > 10.0;
        let caret = el().key("caret").absolute(cx * k - 1.0, y * k).size(2.0, (h * k).max(8.0)).ime_cursor();
        kids.push(if visible && app.dialog.is_none() { caret.fill(theme::caret()) } else { caret });
        // Inline link preview card when the caret sits inside a hyperlink (like Google Docs).
        if app.dialog.is_none()
            && app.menu.is_none()
            && app.dropdown.is_none()
            && app.ctx_menu.is_none()
            && let Some(url) = app
                .ed
                .doc
                .para_at(&sel.focus)
                .and_then(|p| {
                    let off = sel.focus.off();
                    p.props_at(off.min(p.len()))
                        .link
                        .clone()
                        .or_else(|| (off < p.len()).then(|| p.props_at(off + 1).link.clone()).flatten())
                })
        {
            let label = if url.chars().count() > 34 {
                format!("{}…", url.chars().take(33).collect::<String>())
            } else {
                url.to_string()
            };
            let card_w = (label.len() as f32 * 6.8 + 124.0).clamp(180.0, 360.0);
            let card_h = 34.0;
            let bx = (cx * k - 12.0).clamp(6.0, (page.w * k - card_w - 6.0).max(6.0));
            let mut by = (y + h) * k + 6.0;
            if by + card_h > page.h * k - 6.0 {
                by = (y * k - card_h - 6.0).max(6.0);
            }
            let open_url = url.clone();
            let copy_url = url.clone();
            let icon_btn = |icon: &'static rune::Icon, tip: &'static str, f: fn(&mut App, &mut Tx)| {
                row()
                    .size(26.0, 26.0)
                    .center()
                    .radius(4.0)
                    .hover(theme::hover())
                    .cursor(Cursor::Pointer)
                    .help(tip)
                    .child(rune::icon(icon, 16.0).color(theme::icon()))
                    .on_press(move |s: &mut App, tx: &mut Tx| f(s, tx))
            };
            kids.push(
                row()
                    .key("link-card")
                    .absolute(bx, by)
                    .h(card_h)
                    .px(8.0)
                    .gap(4.0)
                    .center_y()
                    .radius(8.0)
                    .fill(theme::panel())
                    .shadow(2.0, 10.0, Color::srgba_u8(60, 64, 67, 65))
                    .outline(1.0, 0.0, theme::border())
                    .child(
                        row()
                            .h(26.0)
                            .px(4.0)
                            .gap(6.0)
                            .center_y()
                            .radius(4.0)
                            .hover(theme::hover())
                            .cursor(Cursor::Pointer)
                            .help(url.to_string())
                            .child(rune::icon(&crate::icons::OPEN_IN_NEW, 15.0).color(theme::accent()))
                            .child(text(label).font(theme::UI_SMALL).color(theme::accent()))
                            .on_press(move |s: &mut App, tx: &mut Tx| {
                                if let Some(anchor) = open_url.strip_prefix('#') {
                                    if let Some(target) = find_bookmark_or_heading(s, anchor) {
                                        s.ed.move_to(target, false);
                                        s.reveal_caret(tx);
                                    }
                                } else {
                                    let _ = tx.open_url(&open_url);
                                }
                            }),
                    )
                    .child(el().size(1.0, 18.0).fill(theme::border()))
                    .child(
                        row()
                            .size(26.0, 26.0)
                            .center()
                            .radius(4.0)
                            .hover(theme::hover())
                            .cursor(Cursor::Pointer)
                            .help("Copy link")
                            .child(rune::icon(&crate::icons::CONTENT_COPY, 15.0).color(theme::icon()))
                            .on_press(move |s: &mut App, tx: &mut Tx| {
                                tx.copy_rich(rune::ClipboardContent::new(copy_url.to_string()));
                                s.toast("Link copied");
                            }),
                    )
                    .child(icon_btn(&crate::icons::EDIT, "Edit link", |s, tx| crate::cmd::run(s, crate::cmd::Cmd::Link, tx)))
                    .child(icon_btn(&crate::icons::CLOSE, "Remove link", |s, tx| crate::cmd::apply_link(s, "", tx))),
            );
        }
    }
    let mut e = el()
        .key(format!("page-{i}"))
        .instant_changes()
        .instant_entrances()
        .size(page.w * k, page.h * k)
        .fill(theme::page(app.ed.doc.settings.page_color().map(|c| c.0)))
        .clip_soft(0.0)
        .cursor(if app.paint_format.is_some() { Cursor::Copy } else { Cursor::Text })
        .children(kids);
    if !app.pageless {
        // Docs draws the page with a hairline edge and no shadow.
        e = e.outline(1.0, 0.0, theme::page_edge());
    }
    e
        .on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| page_drag(s, i, d, tx))
        .on_secondary_press_local(move |s: &mut App, p: rune::PointerEvent, _tx: &mut Tx| {
            // Right-click outside the selection moves the caret there first (or selects an image).
            let in_hf = !matches!(s.ed.sel.focus.story, Story::Body);
            let k = s.k();
            if let Some((pos, _)) = s.layout.image_at(i as u32, p.x / k, p.y / k, in_hf) {
                s.caret_page = Some(i as u32);
                s.ed.select_object(&pos);
            } else if let Some((pos, _)) = s.layout.shape_at(i as u32, p.x / k, p.y / k, in_hf) {
                s.caret_page = Some(i as u32);
                s.ed.select_object(&pos);
            } else if let Some((pg, pos)) = hit(s, i, p.x, p.y, in_hf) {
                let (a, b) = (s.ed.sel.start().clone(), s.ed.sel.end().clone());
                if s.ed.sel.is_collapsed() || pos < a || pos > b {
                    s.caret_page = Some(pg);
                    s.ed.move_to(pos, false);
                }
            }
            s.menu = None;
            s.dropdown = None;
            s.ctx_menu = Some(p.window());
        })
}

/// Handle centres of a box, clockwise from the top-left corner.
fn handles(x: f32, y: f32, w: f32, h: f32) -> [(f32, f32); 8] {
    [(x, y), (x + w / 2.0, y), (x + w, y), (x + w, y + h / 2.0), (x + w, y + h), (x + w / 2.0, y + h), (x, y + h), (x, y + h / 2.0)]
}

const HANDLE_CURSORS: [Cursor; 8] =
    [Cursor::ResizeNwse, Cursor::ResizeNs, Cursor::ResizeNesw, Cursor::ResizeEw, Cursor::ResizeNwse, Cursor::ResizeNs, Cursor::ResizeNesw, Cursor::ResizeEw];

/// The selected image's frame: outline, eight handles, the drag preview, and the wrap bar.
fn image_frame(app: &App, img: &Image, b: &quire_layout::ImageBox, k: f32, kids: &mut Vec<El>) {
    let blue = Color::srgb(0x1A73E8);
    let outline = |x: f32, y: f32, w: f32, h: f32| el().absolute(x * k, y * k).size((w * k).max(1.0), (h * k).max(1.0)).outline(1.5, 0.0, blue).inert();
    kids.push(outline(b.x, b.y, b.w, b.h).cursor(if b.floating { Cursor::Move } else { Cursor::Default }).inert());
    if let Some(d) = &app.img_drag {
        let (x, y, w, h) = d.cur;
        kids.push(outline(x, y, w, h).fill(Color::srgba_u8(26, 115, 232, 30)));
    }
    for (n, (hx, hy)) in handles(b.x, b.y, b.w, b.h).into_iter().enumerate() {
        kids.push(
            el().absolute(hx * k - 4.0, hy * k - 4.0)
                .size(8.0, 8.0)
                .fill(Color::WHITE)
                .outline(1.5, 0.0, blue)
                .cursor(HANDLE_CURSORS[n]),
        );
    }
    if app.img_drag.is_some() {
        return;
    }
    // Wrap options under the image (above it near the page bottom), as Google Docs shows them.
    let page = &app.layout.pages[b.page as usize];
    let mode = match &img.anchor {
        None => 0,
        Some(a) => match a.wrap {
            Wrap::Square | Wrap::Tight | Wrap::Through => 1,
            Wrap::TopBottom => 2,
            Wrap::None if a.behind => 3,
            Wrap::None => 4,
        },
    };
    let bar_w = 424.0;
    let bar_h = 32.0;
    let mut bx = (b.x * k).clamp(4.0, (page.w * k - bar_w - 4.0).max(4.0));
    let mut by = (b.y + b.h) * k + 8.0;
    if by + bar_h > page.h * k - 4.0 {
        by = (b.y * k - bar_h - 8.0).max(4.0);
    }
    if by < 4.0 {
        by = 4.0;
        bx = bx.max(4.0);
    }
    let mut bar = row().absolute(bx, by).h(bar_h).px(4.0).gap(2.0).center_y().radius(6.0).fill(theme::panel()).shadow(2.0, 8.0, Color::srgba_u8(60, 64, 67, 60)).outline(1.0, 0.0, theme::border());
    for (m, label) in [(0u8, "In line"), (1, "Wrap text"), (2, "Break text"), (3, "Behind text"), (4, "In front")] {
        let on = m == mode;
        bar = bar.child(
            row()
                .h(24.0)
                .px(7.0)
                .center_y()
                .radius(4.0)
                .fill(if on { theme::active() } else { Color::TRANSPARENT })
                .hover(theme::hover())
                .cursor(Cursor::Pointer)
                .child(text(label).font(TextStyle::new(12.0, if on { 600.0 } else { 400.0 })).color(if on { theme::accent() } else { theme::text() }))
                .on_press(move |s: &mut App, tx: &mut Tx| crate::cmd::run(s, crate::cmd::Cmd::ImageWrap(m), tx)),
        );
    }
    bar = bar.child(el().size(1.0, 18.0).fill(theme::border()).mx(2.0)).child(
        row()
            .h(24.0)
            .w(26.0)
            .center()
            .radius(4.0)
            .hover(theme::hover())
            .cursor(Cursor::Pointer)
            .child(rune::icon(&crate::icons::TUNE, 16.0).color(theme::text()))
            .help("Image options")
            .key("image-options")
            .on_press(|s: &mut App, tx: &mut Tx| crate::cmd::run(s, crate::cmd::Cmd::ImageOptions, tx)),
    );
    bar = bar.child(
        row()
            .h(24.0)
            .w(26.0)
            .center()
            .radius(4.0)
            .hover(theme::hover())
            .cursor(Cursor::Pointer)
            .child(rune::icon(&crate::icons::CROP, 16.0).color(theme::text()))
            .help("Crop image")
            .key("image-crop")
            .on_press(|s: &mut App, tx: &mut Tx| crate::cmd::run(s, crate::cmd::Cmd::ImageCrop, tx)),
    );
    kids.push(bar.key("image-bar"));
}

/// The selected shape/chart's frame: blue outline, eight resize handles, drag preview,
/// and a floating bar with Edit, fill swatches, wrap modes, and Delete.
fn shape_frame(app: &App, d: &Drawing, b: &quire_layout::ImageBox, k: f32, kids: &mut Vec<El>) {
    let blue = Color::srgb(0x1A73E8);
    let outline = |x: f32, y: f32, w: f32, h: f32| {
        el().absolute(x * k, y * k)
            .size((w * k).max(1.0), (h * k).max(1.0))
            .outline(1.5, 0.0, blue)
            .inert()
    };
    kids.push(outline(b.x, b.y, b.w, b.h));
    if let Some(dr) = &app.img_drag {
        let (x, y, w, h) = dr.cur;
        kids.push(outline(x, y, w, h).fill(Color::srgba_u8(26, 115, 232, 30)));
    }
    for (n, (hx, hy)) in handles(b.x, b.y, b.w, b.h).into_iter().enumerate() {
        kids.push(
            el().absolute(hx * k - 4.0, hy * k - 4.0)
                .size(8.0, 8.0)
                .fill(Color::WHITE)
                .outline(1.5, 0.0, blue)
                .cursor(HANDLE_CURSORS[n]),
        );
    }
    if app.img_drag.is_some() {
        return;
    }
    let page = &app.layout.pages[b.page as usize];
    let is_chart = d.chart_data.is_some();
    let mode = match &d.anchor {
        None => 0,
        Some(a) => match a.wrap {
            Wrap::Square | Wrap::Tight | Wrap::Through => 1,
            Wrap::TopBottom => 2,
            Wrap::None if a.behind => 3,
            Wrap::None => 4,
        },
    };
    let bar_w = if is_chart { 370.0 } else { 490.0 };
    let bar_h = 32.0;
    let bx = (b.x * k).clamp(4.0, (page.w * k - bar_w - 4.0).max(4.0));
    let mut by = (b.y + b.h) * k + 8.0;
    if by + bar_h > page.h * k - 4.0 {
        by = (b.y * k - bar_h - 8.0).max(4.0);
    }
    let mut bar = row()
        .absolute(bx, by)
        .h(bar_h)
        .px(5.0)
        .gap(2.0)
        .center_y()
        .radius(6.0)
        .fill(theme::panel())
        .shadow(2.0, 8.0, Color::srgba_u8(60, 64, 67, 60))
        .outline(1.0, 0.0, theme::border())
        .child(
            row()
                .h(24.0)
                .px(7.0)
                .gap(4.0)
                .center_y()
                .radius(4.0)
                .hover(theme::hover())
                .cursor(Cursor::Pointer)
                .child(rune::icon(&crate::icons::EDIT, 14.0).color(theme::accent()))
                .child(
                    text(if is_chart { "Edit chart" } else { "Edit text" })
                        .font(TextStyle::new(12.0, 500.0))
                        .color(theme::accent()),
                )
                .on_press(|s: &mut App, tx: &mut Tx| crate::cmd::run(s, crate::cmd::Cmd::ShapeEdit, tx)),
        );
    if !is_chart {
        bar = bar.child(el().size(1.0, 18.0).fill(theme::border()).mx(2.0));
        let cur_fill = d.parts.first().and_then(|p| p.fill).map(|c| Rgb(c >> 8));
        let swatches: [Option<Rgb>; 7] = [
            None,
            Some(Rgb(0x4285F4)),
            Some(Rgb(0x34A853)),
            Some(Rgb(0xFBBC04)),
            Some(Rgb(0xEA4335)),
            Some(Rgb(0x8E24AA)),
            Some(Rgb(0xE8F0FE)),
        ];
        for sw in swatches {
            let active = cur_fill == sw;
            let fill_c = sw.map(rgb).unwrap_or(Color::WHITE);
            let ring = if active { blue } else { theme::border() };
            let mut dot = el()
                .size(16.0, 16.0)
                .radius(8.0)
                .fill(fill_c)
                .outline(if active { 2.0 } else { 1.0 }, 0.0, ring)
                .cursor(Cursor::Pointer)
                .help(if sw.is_none() { "No fill" } else { "Fill color" })
                .on_press(move |s: &mut App, tx: &mut Tx| {
                    crate::cmd::run(s, crate::cmd::Cmd::ShapeFill(sw), tx);
                });
            if sw.is_none() {
                dot = dot.child(
                    text("∅")
                        .font(TextStyle::new(11.0, 500.0))
                        .color(theme::icon())
                        .absolute(2.5, 0.5),
                );
            }
            bar = bar.child(dot);
        }
    }
    bar = bar.child(el().size(1.0, 18.0).fill(theme::border()).mx(2.0));
    for (m, label) in [(0u8, "In line"), (1, "Wrap"), (3, "Behind"), (4, "Front")] {
        let on = m == mode;
        bar = bar.child(
            row()
                .h(24.0)
                .px(6.0)
                .center_y()
                .radius(4.0)
                .fill(if on { theme::active() } else { Color::TRANSPARENT })
                .hover(theme::hover())
                .cursor(Cursor::Pointer)
                .child(
                    text(label)
                        .font(TextStyle::new(12.0, if on { 600.0 } else { 400.0 }))
                        .color(if on { theme::accent() } else { theme::text() }),
                )
                .on_press(move |s: &mut App, tx: &mut Tx| crate::cmd::run(s, crate::cmd::Cmd::ShapeWrap(m), tx)),
        );
    }
    bar = bar.child(el().size(1.0, 18.0).fill(theme::border()).mx(2.0)).child(
        row()
            .h(24.0)
            .w(26.0)
            .center()
            .radius(4.0)
            .hover(theme::hover())
            .cursor(Cursor::Pointer)
            .child(rune::icon(&crate::icons::DELETE, 16.0).color(theme::text()))
            .help("Delete shape")
            .on_press(|s: &mut App, tx: &mut Tx| crate::cmd::run(s, crate::cmd::Cmd::ShapeDelete, tx)),
    );
    kids.push(bar.key("shape-bar"));
}

/// Direct on-canvas inline text editor mounted over a shape/text box's bounds, with a compact
/// floating Done/Cancel bar below.
fn shape_inline_editor(app: &App, d: &Drawing, part_idx: usize, b: &quire_layout::ImageBox, k: f32, kids: &mut Vec<El>) {
    let blue = Color::srgb(0x1A73E8);
    let [rx, ry, rw, rh] = d.parts.get(part_idx).map_or([0.0, 0.0, 1.0, 1.0], |p| p.rect);
    let (px, py, pw, ph) = (b.x + rx * b.w, b.y + ry * b.h, (rw * b.w).max(60.0), (rh * b.h).max(24.0));
    let font_pt = d
        .parts
        .get(part_idx)
        .and_then(|p| p.text.iter().find_map(|bl| bl.as_para()))
        .and_then(|p| p.runs.first().and_then(|r| r.props.size).or(p.mark.size))
        .map(|hp| hp as f32 / 2.0)
        .unwrap_or(11.0);
    let ts = TextStyle::new((font_pt * k).clamp(10.0, 28.0), 400.0);
    let box_bg = d
        .parts
        .get(part_idx)
        .and_then(|p| p.fill)
        .map(|rgba| Color::srgba_u8((rgba >> 24) as u8, (rgba >> 16) as u8, (rgba >> 8) as u8, 255))
        .unwrap_or(Color::WHITE);
    kids.push(
        el().absolute(px * k, py * k)
            .size(pw * k, ph * k)
            .radius(4.0)
            .fill(box_bg)
            .outline(2.0, 0.0, blue)
            .px(6.0)
            .py(4.0)
            .child(
                text_input(&app.shape_text, ts)
                    .key("inline-shape-edit")
                    .w_full()
                    .h_full()
                    .color(Color::srgb(0x1F1F1F))
                    .placeholder("Type text…", Color::srgb(0x747775))
                    .on_edit(|s: &mut App| &mut s.shape_text)
                    .on_submit(|s: &mut App, tx: &mut Tx| crate::cmd::apply_shape_text(s, tx)),
            )
            .key("inline-shape-box"),
    );
    let page = &app.layout.pages[b.page as usize];
    let (bar_w, bar_h) = (176.0, 30.0);
    let bx = (px * k).clamp(4.0, (page.w * k - bar_w - 4.0).max(4.0));
    let mut by = (py + ph) * k + 6.0;
    if by + bar_h > page.h * k - 4.0 {
        by = (py * k - bar_h - 6.0).max(4.0);
    }
    let pill = |label: &'static str, primary: bool, f: fn(&mut App, &mut Tx)| {
        row()
            .h(22.0)
            .px(9.0)
            .center_y()
            .radius(4.0)
            .fill(if primary { theme::accent() } else { Color::TRANSPARENT })
            .hover(if primary { Color::srgb(0x0842A0) } else { theme::hover() })
            .cursor(Cursor::Pointer)
            .child(text(label).font(TextStyle::new(12.0, 500.0)).color(if primary { Color::WHITE } else { theme::text() }))
            .on_press(move |s: &mut App, tx: &mut Tx| f(s, tx))
    };
    kids.push(
        row()
            .absolute(bx, by)
            .h(bar_h)
            .px(6.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(theme::panel())
            .shadow(2.0, 8.0, Color::srgba_u8(60, 64, 67, 60))
            .outline(1.0, 0.0, theme::border())
            .child(pill("Cancel", false, crate::cmd::cancel_shape_edit))
            .child(pill("Done", true, crate::cmd::apply_shape_text))
            .key("inline-shape-bar"),
    );
}

/// A cropped image's crop as the share of `full` (x, y, w, h) outside `kept`.
fn crop_of(full: (f32, f32, f32, f32), kept: (f32, f32, f32, f32)) -> [f32; 4] {
    let (fx, fy, fw, fh) = full;
    let (x, y, w, h) = kept;
    let (fw, fh) = (fw.max(0.01), fh.max(0.01));
    [(x - fx) / fw, (y - fy) / fh, (fx + fw - x - w) / fw, (fy + fh - y - h) / fh]
}

/// Crop mode: the whole picture dimmed, the kept part at full strength, black crop handles on
/// its edges, and a bar to finish or reset.
fn crop_frame(app: &App, img: &Image, b: &quire_layout::ImageBox, k: f32, kids: &mut Vec<El>) {
    let full = Image::uncropped(img.crop, b.x, b.y, b.w, b.h);
    let (x, y, w, h) = app.img_drag.as_ref().filter(|d| d.crop).map_or((b.x, b.y, b.w, b.h), |d| d.cur);
    kids.push(image_el(app, &img.media, full.0, full.1, full.2, full.3, k).opacity(0.35).inert());
    kids.push(el().absolute(full.0 * k, full.1 * k).size((full.2 * k).max(1.0), (full.3 * k).max(1.0)).outline(1.0, 0.0, Color::srgba_u8(0, 0, 0, 90)).inert());
    kids.push(cropped_image_el(app, &img.media, x, y, w, h, crop_of(full, (x, y, w, h)), &img.adjust, k).inert());
    kids.push(el().absolute(x * k, y * k).size((w * k).max(1.0), (h * k).max(1.0)).outline(1.0, 0.0, Color::BLACK).inert());
    let (t, len) = (5.0, 16.0);
    let bar = |bx: f32, by: f32, bw: f32, bh: f32| el().absolute(bx, by).size(bw, bh).fill(Color::BLACK).outline(1.0, 0.0, Color::WHITE).inert();
    for (n, (hx, hy)) in handles(x, y, w, h).into_iter().enumerate() {
        let (cx, cy) = (hx * k, hy * k);
        match n {
            1 | 5 => kids.push(bar(cx - len / 2.0, cy - t / 2.0, len, t)),
            3 | 7 => kids.push(bar(cx - t / 2.0, cy - len / 2.0, t, len)),
            _ => {
                // Corners: an L pointing into the kept part.
                let sx = if matches!(n, 0 | 6) { 1.0 } else { -1.0 };
                let sy = if matches!(n, 0 | 2) { 1.0 } else { -1.0 };
                let hx0 = if sx > 0.0 { cx - t / 2.0 } else { cx - len + t / 2.0 };
                let vy0 = if sy > 0.0 { cy - t / 2.0 } else { cy - len + t / 2.0 };
                kids.push(bar(hx0, cy - t / 2.0, len, t));
                kids.push(bar(cx - t / 2.0, vy0, t, len));
            }
        }
        kids.push(el().absolute(cx - 8.0, cy - 8.0).size(16.0, 16.0).cursor(HANDLE_CURSORS[n]));
    }
    if app.img_drag.is_some() {
        return;
    }
    let page = &app.layout.pages[b.page as usize];
    let (bar_w, bar_h) = (236.0, 32.0);
    let bx = (b.x * k).clamp(4.0, (page.w * k - bar_w - 4.0).max(4.0));
    let mut by = (full.1 + full.3).max(b.y + b.h) * k + 8.0;
    if by + bar_h > page.h * k - 4.0 {
        by = (full.1.min(b.y) * k - bar_h - 8.0).max(4.0);
    }
    let button = |label: &'static str, primary: bool, cmd: crate::cmd::Cmd| {
        row()
            .h(24.0)
            .px(9.0)
            .center_y()
            .radius(4.0)
            .fill(if primary { theme::active() } else { Color::TRANSPARENT })
            .hover(theme::hover())
            .cursor(Cursor::Pointer)
            .child(text(label).font(TextStyle::new(12.0, if primary { 600.0 } else { 400.0 })).color(if primary { theme::accent() } else { theme::text() }))
            .on_press(move |s: &mut App, tx: &mut Tx| crate::cmd::run(s, cmd.clone(), tx))
    };
    kids.push(
        row()
            .absolute(bx, by)
            .h(bar_h)
            .px(8.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(theme::panel())
            .shadow(2.0, 8.0, Color::srgba_u8(60, 64, 67, 60))
            .outline(1.0, 0.0, theme::border())
            .child(rune::icon(&crate::icons::CROP, 16.0).color(theme::text()))
            .child(text("Crop").font(TextStyle::new(12.0, 500.0)).color(theme::text()).mr(6.0))
            .child(button("Reset", false, crate::cmd::Cmd::ImageResetCrop))
            .child(button("Done", true, crate::cmd::Cmd::ImageCrop))
            .key("crop-bar"),
    );
}

/// Starts an image drag if the press is on the selected image's handle or body, or selects the
/// image under the pointer. Returns whether the press was taken.
fn image_press(s: &mut App, i: usize, x: f32, y: f32, in_hf: bool) -> bool {
    let k = s.k();
    let (px, py) = (x / k, y / k);
    // Crop mode: the handles crop; a press inside the picture is taken; anywhere else ends it.
    if let Some(pos) = s.crop_mode.clone() {
        let sel = s.ed.selected_image().map(|(p, im)| (p, im.crop));
        if let Some((p, crop)) = sel.filter(|(p, _)| *p == pos)
            && let Some(b) = s.layout.image_box(&p, s.caret_page)
            && b.page as usize == i
        {
            let r = 11.0 / k;
            if let Some(h) = handles(b.x, b.y, b.w, b.h).iter().position(|&(hx, hy)| (px - hx).abs() <= r && (py - hy).abs() <= r) {
                s.img_drag = Some(crate::state::ImgDrag { pos: p, handle: h as u8, crop: true, is_shape: false, start: b, from: (px, py), cur: (b.x, b.y, b.w, b.h) });
                return true;
            }
            let (fx, fy, fw, fh) = Image::uncropped(crop, b.x, b.y, b.w, b.h);
            if px >= fx && px <= fx + fw && py >= fy && py <= fy + fh {
                return true;
            }
        }
        s.crop_mode = None;
    }
    if let Some((pos, _)) = s.ed.selected_image().map(|(p, im)| (p, im.clone()))
        && let Some(b) = s.layout.image_box(&pos, s.caret_page)
        && b.page as usize == i
    {
        let r = 6.0 / k;
        let hit = handles(b.x, b.y, b.w, b.h).iter().position(|&(hx, hy)| (px - hx).abs() <= r && (py - hy).abs() <= r);
        let inside = px >= b.x && px <= b.x + b.w && py >= b.y && py <= b.y + b.h;
        if let Some(h) = hit.map(|h| h as u8).or((inside && b.floating).then_some(8)) {
            s.img_drag = Some(crate::state::ImgDrag { pos, handle: h, crop: false, is_shape: false, start: b, from: (px, py), cur: (b.x, b.y, b.w, b.h) });
            return true;
        }
        if inside {
            return true;
        }
    }
    if let Some((pos, _)) = s.ed.selected_shape().map(|(p, d)| (p, d.clone()))
        && let Some(b) = s.layout.shape_box(&pos, s.caret_page)
        && b.page as usize == i
    {
        let r = 6.0 / k;
        let hit = handles(b.x, b.y, b.w, b.h).iter().position(|&(hx, hy)| (px - hx).abs() <= r && (py - hy).abs() <= r);
        let inside = px >= b.x && px <= b.x + b.w && py >= b.y && py <= b.y + b.h;
        if let Some(h) = hit.map(|h| h as u8).or((inside && b.floating).then_some(8)) {
            s.img_drag = Some(crate::state::ImgDrag { pos, handle: h, crop: false, is_shape: true, start: b, from: (px, py), cur: (b.x, b.y, b.w, b.h) });
            return true;
        }
        if inside {
            return true;
        }
    }
    if let Some((pos, b)) = s.layout.image_at(i as u32, px, py, in_hf) {
        s.caret_page = Some(i as u32);
        s.ed.select_object(&pos);
        if b.floating {
            s.img_drag = Some(crate::state::ImgDrag { pos, handle: 8, crop: false, is_shape: false, start: b, from: (px, py), cur: (b.x, b.y, b.w, b.h) });
        }
        return true;
    }
    if let Some((pos, _)) = s.layout.shape_at(i as u32, px, py, in_hf) {
        s.caret_page = Some(i as u32);
        s.ed.select_object(&pos);
        if let Some(b) = s.layout.shape_box(&pos, Some(i as u32))
            && b.floating
        {
            s.img_drag = Some(crate::state::ImgDrag { pos, handle: 8, crop: false, is_shape: true, start: b, from: (px, py), cur: (b.x, b.y, b.w, b.h) });
        }
        return true;
    }
    false
}

/// The preview box for an image drag with the pointer at page point `(px, py)`.
fn drag_box(d: &crate::state::ImgDrag, px: f32, py: f32, keep_ratio: bool) -> (f32, f32, f32, f32) {
    let (dx, dy) = (px - d.from.0, py - d.from.1);
    let b = d.start;
    if d.handle == 8 {
        return (b.x + dx, b.y + dy, b.w, b.h);
    }
    let h = d.handle;
    let (mut x0, mut y0, mut x1, mut y1) = (b.x, b.y, b.x + b.w, b.y + b.h);
    if matches!(h, 0 | 6 | 7) {
        x0 += dx;
    }
    if matches!(h, 2..=4) {
        x1 += dx;
    }
    if matches!(h, 0..=2) {
        y0 += dy;
    }
    if matches!(h, 4..=6) {
        y1 += dy;
    }
    let min = 8.0;
    let (mut w, mut hh) = ((x1 - x0).max(min), (y1 - y0).max(min));
    if keep_ratio && matches!(h, 0 | 2 | 4 | 6) && b.w > 0.0 && b.h > 0.0 {
        // Corners keep the aspect ratio, following the larger change.
        let sc = (w / b.w).max(hh / b.h);
        w = b.w * sc;
        hh = b.h * sc;
    }
    // The opposite edge stays put.
    let x = if matches!(h, 0 | 6 | 7) { b.x + b.w - w } else { b.x };
    let y = if matches!(h, 0..=2) { b.y + b.h - hh } else { b.y };
    (x, y, w, hh)
}

/// Moves edge `n` of a table's grid to page x `x`: the columns either side of it change.
fn resize_column(s: &mut App, tb: &quire_layout::TableBox, n: usize, x: f32, tx: &mut Tx) {
    let d_pt = x - tb.edges[n];
    if d_pt.abs() < 0.5 {
        return;
    }
    let d = (d_pt / tb.scale.max(1e-6)).round() as i32;
    s.ed.now = s.now;
    s.ed.checkpoint(EditKind::Other);
    let Some(t) = s.ed.doc.table_mut(Story::Body, &tb.path) else { return };
    let ncols = tb.edges.len() - 1;
    if t.grid.len() != ncols {
        // No usable grid in the file: start from what's drawn.
        t.grid = tb.edges.windows(2).map(|w| ((w[1] - w[0]) / tb.scale.max(1e-6)).round() as i32).collect();
    }
    t.grid[n - 1] = (t.grid[n - 1] + d).max(200);
    if n < ncols {
        t.grid[n] = (t.grid[n] - d).max(200);
    } else if t.props.width.kind == WidthType::Dxa {
        t.props.width.w += d;
    }
    // Cell widths follow the grid.
    for r in 0..t.rows.len() {
        let cols = t.cell_cols(r);
        for (ci, &c0) in cols.iter().enumerate() {
            let span = t.rows[r].cells[ci].span();
            let w: i32 = t.grid[c0.min(ncols)..(c0 + span).min(ncols)].iter().sum();
            let cw = &mut t.rows[r].cells[ci].props.width;
            if matches!(cw.kind, WidthType::Dxa | WidthType::Auto) {
                *cw = TblWidth { w, kind: WidthType::Dxa };
            }
        }
    }
    t.touch();
    s.after_edit(tx);
}

/// Applies a finished image drag to the document.
fn finish_image_drag(s: &mut App, d: crate::state::ImgDrag, tx: &mut Tx) {
    let (x, y, w, h) = d.cur;
    let b = d.start;
    if (x - b.x).abs() < 0.5 && (y - b.y).abs() < 0.5 && (w - b.w).abs() < 0.5 && (h - b.h).abs() < 0.5 {
        return;
    }
    s.ed.now = s.now;
    let page = s.layout.pages.get(b.page as usize).map(|p| (p.margin_left, p.margin_top)).unwrap_or_default();
    let para_top = s.layout.locate(&d.pos, s.caret_page).map(|(_, pp, _)| pp.top()).unwrap_or(b.y);
    let pos = d.pos.clone();
    if d.is_shape {
        s.ed.update_shape(&pos, |sh| {
            sh.cx = units::pt_to_emu(w);
            sh.cy = units::pt_to_emu(h);
            if let Some(a) = &mut sh.anchor {
                let ref_x = match a.rel_x {
                    AnchorRel::Page => 0.0,
                    _ => page.0,
                };
                let ref_y = match a.rel_y {
                    AnchorRel::Page => 0.0,
                    AnchorRel::Margin => page.1,
                    _ => para_top,
                };
                a.x = if a.align_x.is_some() { units::pt_to_emu(x - ref_x) } else { a.x + units::pt_to_emu(x - b.x) };
                a.y = if a.align_y.is_some() { units::pt_to_emu(y - ref_y) } else { a.y + units::pt_to_emu(y - b.y) };
                a.align_x = None;
                a.align_y = None;
            }
            quire_formats::docx::patch_shape_geometry(sh, None);
        });
        s.ed.select_object(&pos);
        s.after_edit(tx);
        return;
    }
    let crop = d.crop.then(|| s.ed.selected_image().map(|(_, im)| crop_of(Image::uncropped(im.crop, b.x, b.y, b.w, b.h), (x, y, w, h)))).flatten();
    s.ed.update_image(&pos, |img| {
        if let Some(c) = crop {
            img.crop = c.map(|v| if v.abs() < 1e-3 { 0.0 } else { v });
        }
        img.cx = units::pt_to_emu(w);
        img.cy = units::pt_to_emu(h);
        if let Some(a) = &mut img.anchor {
            // Offsets from the reference: aligned images become offset ones.
            let ref_x = match a.rel_x {
                AnchorRel::Page => 0.0,
                _ => page.0,
            };
            let ref_y = match a.rel_y {
                AnchorRel::Page => 0.0,
                AnchorRel::Margin => page.1,
                _ => para_top,
            };
            a.x = if a.align_x.is_some() { units::pt_to_emu(x - ref_x) } else { a.x + units::pt_to_emu(x - b.x) };
            a.y = if a.align_y.is_some() { units::pt_to_emu(y - ref_y) } else { a.y + units::pt_to_emu(y - b.y) };
            a.align_x = None;
            a.align_y = None;
            if img.source_xml.as_deref().is_some_and(|x| !x.starts_with("<w:drawing") && !x.starts_with("<mc:")) {
                img.source_xml = None;
            }
        }
    });
    s.ed.select_object(&pos);
    s.after_edit(tx);
}

/// Maps a point on page `i` (pixels, possibly outside it while dragging) to a position.
fn hit(s: &App, i: usize, x: f32, y: f32, in_hf: bool) -> Option<(u32, Pos)> {
    let k = s.k();
    let global = s.page_tops[i] + y;
    let p = s.page_at_y(global).min(s.layout.pages.len().saturating_sub(1));
    let ly = (global - s.page_tops[p]) / k;
    let lx = (x + (s.page_x(i) - s.page_x(p))) / k;
    s.layout.hit(p as u32, lx, ly, in_hf).map(|pos| (p as u32, pos))
}

fn page_drag(s: &mut App, i: usize, d: &mut Drag, tx: &mut Tx) {
    let k = s.k();
    s.menu = None;
    s.dropdown = None;
    match d.phase {
        Phase::Down => {
            // Clicking outside an active inline shape editor commits the text cleanly first.
            if s.inline_shape_edit {
                crate::cmd::apply_shape_text(s, tx);
            }
            let Some(page) = s.layout.pages.get(i) else { return };
            // Clicking the text hands the rail back to the caret's comment; empty drafts close.
            s.active_comment = None;
            s.active_change = None;
            if s.comment_draft.as_ref().is_some_and(|d| d.edit.text.trim().is_empty()) {
                s.comment_draft = None;
            }
            // Double-clicking the header or footer area edits it; clicking the body leaves it.
            let ly = d.y / k;
            let in_hf_zone = ly < page.margin_top.min(page.header_bottom.max(page.margin_top)) || ly > page.footer_top.max(page.h - page.margin_bottom);
            let editing_hf = matches!(s.ed.sel.focus.story, Story::HeaderFooter(_));
            let want_hf = if editing_hf { in_hf_zone } else { in_hf_zone && d.clicks >= 2 && (page.header.is_some() || page.footer.is_some()) };
            if d.clicks == 1 && !want_hf && !d.press_mods().shift {
                // A table's column edge starts a resize.
                let (px, py) = (d.x / k, d.y / k);
                let reach = 4.0 / k;
                let hit = s.layout.tables.iter().filter(|t| t.page as usize == i && py >= t.top && py <= t.bottom).find_map(|t| {
                    t.edges.iter().enumerate().skip(1).find(|(_, e)| (px - **e).abs() <= reach).map(|(n, e)| (t.clone(), n, *e))
                });
                if let Some((tb, n, e)) = hit {
                    s.col_drag = Some((tb, n, e));
                    return;
                }
            }
            if d.clicks == 2
                && let Some((pos, _)) = s.layout.image_at(i as u32, d.x / k, d.y / k, want_hf)
            {
                // Double-clicking a picture crops it.
                s.caret_page = Some(i as u32);
                s.ed.select_object(&pos);
                s.crop_mode = Some(pos);
                tx.blur();
                return;
            }
            if d.clicks == 2
                && let Some((pos, part_idx)) = s.layout.shape_at(i as u32, d.x / k, d.y / k, want_hf)
            {
                // Double-clicking a shape or text box edits its text.
                s.caret_page = Some(i as u32);
                crate::cmd::edit_shape_text(s, pos, part_idx, tx);
                return;
            }
            if d.clicks == 1 && !d.press_mods().shift && image_press(s, i, d.x, d.y, want_hf) {
                s.goal_x = None;
                s.blink_epoch = s.now;
                tx.blur();
                return;
            }
            let Some((p, pos)) = hit(s, i, d.x, d.y, want_hf) else { return };
            s.caret_page = Some(p);
            let extend = d.press_mods().shift && pos.story == s.ed.sel.anchor.story;
            // Pressing inside an existing selection arms drag-and-drop move.
            if d.clicks == 1
                && !extend
                && !d.press_mods().cmd
                && !s.ed.sel.is_collapsed()
                && pos.story == s.ed.sel.start().story
                && pos >= *s.ed.sel.start()
                && pos <= *s.ed.sel.end()
            {
                s.text_drag = Some((pos, (d.x, d.y), None));
                s.goal_x = None;
                s.blink_epoch = s.now;
                tx.blur();
                return;
            }
            if want_hf && !editing_hf {
                s.ed.move_to(pos, false);
            } else if d.clicks == 2 && !want_hf {
                s.ed.select_word(&pos);
            } else if d.clicks >= 3 {
                s.ed.select_paragraph(&pos);
            } else if d.press_mods().cmd
                && let Some(target) = note_jump_target(&s.ed.doc, &pos)
            {
                // Ctrl+click on a footnote/endnote reference jumps between body and note.
                s.ed.move_to(target, false);
                s.reveal_caret(tx);
            } else if d.press_mods().cmd
                && let Some(url) = s.ed.doc.para_at(&pos).and_then(|p| p.props_at((pos.off() + 1).min(p.len())).link.clone())
            {
                // Ctrl+click follows a link.
                if let Some(anchor) = url.strip_prefix('#') {
                    if let Some(target) = find_bookmark_or_heading(s, anchor) {
                        s.ed.move_to(target, false);
                        s.reveal_caret(tx);
                    }
                } else {
                    let _ = tx.open_url(&url);
                }
            } else {
                s.ed.move_to(pos.clone(), extend);
                // A click on a checklist box toggles it.
                if !extend && pos.off() == 0 {
                    toggle_check_at(s, &pos, d.x / k, tx);
                }
            }
            s.drag_anchor = Some(s.ed.sel.anchor.clone());
            s.goal_x = None;
            s.blink_epoch = s.now;
            tx.blur();
        }
        Phase::Move => {
            if let Some((tb, n, _)) = s.col_drag.take() {
                // Between the neighbouring edges, keeping columns at least a quarter inch.
                let lo = tb.edges[n - 1] + 18.0;
                let hi = tb.edges.get(n + 1).map_or(f32::MAX, |e| e - 18.0);
                let x = (d.x / s.k()).clamp(lo, hi.max(lo));
                s.col_drag = Some((tb, n, x));
                return;
            }
            if let Some(mut dr) = s.img_drag.take() {
                let k = s.k();
                // Pointer in page points of the page the drag started on.
                let (px, py) = (d.x / k, d.y / k);
                if dr.crop {
                    // Edges stay within the whole picture.
                    let crop = s.ed.selected_image().map_or([0.0; 4], |(_, im)| im.crop);
                    let b = dr.start;
                    let (fx, fy, fw, fh) = Image::uncropped(crop, b.x, b.y, b.w, b.h);
                    let (mut x0, mut y0, mut x1, mut y1) = (b.x, b.y, b.x + b.w, b.y + b.h);
                    let (dx, dy) = (px - dr.from.0, py - dr.from.1);
                    let hd = dr.handle;
                    if matches!(hd, 0 | 6 | 7) {
                        x0 = (x0 + dx).clamp(fx, x1 - 8.0);
                    }
                    if matches!(hd, 2..=4) {
                        x1 = (x1 + dx).clamp(x0 + 8.0, fx + fw);
                    }
                    if matches!(hd, 0..=2) {
                        y0 = (y0 + dy).clamp(fy, y1 - 8.0);
                    }
                    if matches!(hd, 4..=6) {
                        y1 = (y1 + dy).clamp(y0 + 8.0, fy + fh);
                    }
                    dr.cur = (x0, y0, x1 - x0, y1 - y0);
                    s.img_drag = Some(dr);
                    return;
                }
                dr.cur = drag_box(&dr, px, py, !d.press_mods().shift);
                s.img_drag = Some(dr);
                return;
            }
            if let Some((press_pos, (sx, sy), mut drop_pos)) = s.text_drag.take() {
                let moved = (d.x - sx).hypot(d.y - sy) > 4.0 || drop_pos.is_some();
                if moved {
                    let in_hf = !matches!(s.ed.sel.focus.story, Story::Body);
                    if let Some((p, pos)) = hit(s, i, d.x, d.y, in_hf)
                        && pos.story == s.ed.sel.start().story
                    {
                        s.caret_page = Some(p);
                        drop_pos = Some(pos);
                    }
                }
                s.text_drag = Some((press_pos, (sx, sy), drop_pos));
                return;
            }
            if d.clicks >= 2 {
                return;
            }
            let in_hf = !matches!(s.ed.sel.focus.story, Story::Body);
            if let Some((p, pos)) = hit(s, i, d.x, d.y, in_hf)
                && pos.story == s.ed.sel.anchor.story
            {
                s.caret_page = Some(p);
                s.ed.sel.focus = pos;
                // Autoscroll near the viewport edges.
                let gy = s.page_tops[i] + d.y;
                let [sy, vh, _] = s.scroll.get();
                if gy < sy + 20.0 || gy > sy + vh - 20.0 {
                    s.reveal_caret(tx);
                }
            }
        }
        Phase::Up => {
            s.drag_anchor = None;
            if let Some((press_pos, _, drop_pos)) = s.text_drag.take() {
                if !d.cancelled() {
                    if let Some(target) = drop_pos {
                        if s.ed.move_selection(target) {
                            s.after_edit(tx);
                        }
                    } else {
                        s.ed.move_to(press_pos, false);
                        s.after_move(tx);
                    }
                }
                return;
            }
            if let Some((tb, n, x)) = s.col_drag.take() {
                if !d.cancelled() {
                    resize_column(s, &tb, n, x, tx);
                }
                return;
            }
            if let Some(dr) = s.img_drag.take() {
                if !d.cancelled() {
                    finish_image_drag(s, dr, tx);
                }
            } else if s.paint_format.is_some() {
                crate::cmd::apply_paint(s, tx);
            }
        }
    }
}

/// A bookmark by name, or a heading whose text matches (the table of contents' links).
/// If `pos` sits on (or right after) a footnote or endnote reference, returns the jump target:
/// from Body → into the note body (after its leading ref), or from a Note → back to the Body ref.
fn note_jump_target(doc: &Document, pos: &Pos) -> Option<Pos> {
    let para = doc.para_at(pos)?;
    let at = pos.off().min(para.len());
    let prev = para.text[..at].char_indices().next_back().map(|(i, _)| i);
    let idx = para.object_index(at).or_else(|| prev.and_then(|p| para.object_index(p)))?;
    let obj = para.objects.get(idx)?;
    let (id, is_endnote) = match obj {
        Inline::FootnoteRef(id) => (*id, false),
        Inline::EndnoteRef(id) => (*id, true),
        _ => return None,
    };
    if matches!(pos.story, Story::Footnote(_) | Story::Endnote(_)) {
        return crate::cmd::find_note_ref(doc, id, is_endnote);
    }
    let story = if is_endnote { Story::Endnote(id) } else { Story::Footnote(id) };
    let note = if is_endnote {
        doc.endnotes.iter().find(|n| n.id == id)
    } else {
        doc.footnotes.iter().find(|n| n.id == id)
    }?;
    // Place caret right after the note's leading ref object (and optional space).
    let off = note
        .blocks
        .first()
        .and_then(|b| match b {
            Block::Para(p) => Some(p.len().min(if p.text.starts_with(OBJ) {
                let after_obj = OBJ.len_utf8();
                if p.text[after_obj..].starts_with(' ') { after_obj + 1 } else { after_obj }
            } else {
                0
            })),
            _ => None,
        })
        .unwrap_or(0);
    Some(Pos { story, path: [0u32].into_iter().collect(), offset: off as u32 })
}

fn find_bookmark_or_heading(s: &App, name: &str) -> Option<Pos> {
    for path in s.ed.doc.para_paths(Story::Body) {
        let p = s.ed.doc.para(Story::Body, &path)?;
        for m in &p.markers {
            if let MarkerKind::BookmarkStart { name: n, .. } = &m.kind
                && &**n == name
            {
                return Some(Pos { story: Story::Body, path: path.clone(), offset: m.at });
            }
        }
        if p.plain_text().trim() == name.trim() {
            return Some(Pos { story: Story::Body, path, offset: 0 });
        }
    }
    None
}

fn toggle_check_at(s: &mut App, pos: &Pos, x: f32, tx: &mut Tx) {
    let Some(para) = s.ed.doc.para_at(pos) else { return };
    let Some(Some(nr)) = s.ed.doc.styles.resolve_para(&para.props, &s.ed.doc.numbering).numbering else { return };
    if s.ed.doc.numbering.kind_of(nr.num_id) != Some(ListKind::Check) {
        return;
    }
    let Some((_, pp, _)) = s.layout.locate(pos, s.caret_page) else { return };
    let Some((label, lx)) = &pp.layout.label else { return };
    let lx = pp.x + lx;
    if x >= lx - 2.0 && x <= lx + label.width + 4.0 {
        let path = pos.path.clone();
        s.ed.toggle_check(&path);
        s.after_edit(tx);
    }
}

impl App {
    /// Left edge of the widest page in the document column (pixels): centered, or shifted left
    /// to make room for the comment rail.
    pub fn page_origin(&self) -> f32 {
        let k = self.k();
        let widest = self.layout.pages.iter().map(|p| p.w).fold(0.0, f32::max) * k;
        let col_w = self.scroll.get()[2];
        if crate::comments::rail_visible(self) {
            let need = widest + crate::comments::RAIL_GAP + crate::comments::CARD_W + 12.0;
            ((col_w - need) / 2.0).max(16.0)
        } else {
            ((col_w - widest) / 2.0).max(0.0)
        }
    }

    /// x offset of page `i` inside the centered column (pages of different widths center).
    pub fn page_x(&self, i: usize) -> f32 {
        let k = self.k();
        let widest = self.layout.pages.iter().map(|p| p.w).fold(0.0, f32::max) * k;
        let w = self.layout.pages.get(i).map_or(0.0, |p| p.w * k);
        (widest - w) / 2.0
    }
}

/// The scrolling column of pages.
pub fn document(s: &App, _cx: &mut Cx<App>) -> El {
    let n = s.layout.pages.len();
    let k = s.k();
    let widest = s.layout.pages.iter().map(|p| p.w).fold(0.0, f32::max) * k;
    let gap = if s.pageless { 0.0 } else { PAGE_GAP };
    let rows = col()
        .key("pages")
        .w_full()
        .pt(gap)
        .growth(GrowthSpec::default())
        .virtual_rows(
            n,
            1056.0 * s.zoom + gap,
            |_: &App, i| format!("row-{i}").into(),
            move |s: &App, i| {
                let h = s.layout.pages.get(i).map_or(0.0, |p| p.h) * s.k();
                let x0 = s.page_origin();
                let page = el().w(widest).h(h).child(row().w_full().justify_center().child(page_el(s, i)));
                let mut r = row().w_full().h(h + gap).pl(x0).child(page);
                if crate::comments::rail_visible(s) {
                    // The rail sits right of the page, overlapping its margin when space is short.
                    let col_w = s.scroll.get()[2];
                    let rail_x = (x0 + widest + crate::comments::RAIL_GAP).min(col_w - crate::comments::CARD_W - 16.0).max(x0 + widest * 0.5);
                    r = r.child(el().absolute(rail_x, 0.0).w(crate::comments::CARD_W + 12.0).h(h).children(crate::comments::rail(s, i, h)));
                }
                r
            },
        )
        .virtual_row_heights(move |s: &App, i| s.layout.pages.get(i).map(|p| p.h * s.k() + gap));
    let canvas_bg = if s.pageless {
        theme::page(s.ed.doc.settings.page_color().map(|c| c.0))
    } else {
        theme::bg()
    };
    col()
        .key(DOC_SCROLL)
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .fill(canvas_bg)
        .scroll(ScrollSpec::default())
        .on_scroll_offset({
            let cell = s.scroll.clone();
            move |pos| cell.set([pos.offset[1], pos.viewport[1], pos.viewport[0]])
        })
        .child(rows)
        .on_press(|s: &mut App, tx: &mut Tx| {
            s.menu = None;
            s.dropdown = None;
            tx.blur();
        })
}

