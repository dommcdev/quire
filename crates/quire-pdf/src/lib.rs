//! PDF export: draws the laid-out pages (the same display list the screen draws) with embedded,
//! subset fonts, so the PDF matches what you see.

use std::collections::HashMap;
use std::sync::Arc;

use krilla::Document;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use quire_layout::{DocLayout, DrawStyle, Engine, Item, ObjBox, ParaPlace};
use quire_model::{Document as Doc, Rgb, Underline};

struct Ctx<'a> {
    doc: &'a Doc,
    engine: &'a mut Engine,
    fonts: HashMap<(u64, u32), Font>,
    images: HashMap<Arc<str>, Option<Image>>,
}

fn color(c: Rgb) -> rgb::Color {
    rgb::Color::new(c.r(), c.g(), c.b())
}

fn fill_rect(s: &mut Surface, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
    let Some(r) = Rect::from_xywh(x, y, w.max(0.1), h.max(0.1)) else { return };
    let mut pb = PathBuilder::new();
    pb.push_rect(r);
    if let Some(p) = pb.finish() {
        s.set_fill(Some(Fill { paint: color(c).into(), ..Default::default() }));
        s.draw_path(&p);
    }
}

impl Ctx<'_> {
    fn font(&mut self, f: &parley::FontData) -> Option<Font> {
        let key = (f.data.id(), f.index);
        if let Some(font) = self.fonts.get(&key) {
            return Some(font.clone());
        }
        let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(f.data.clone());
        let font = Font::new(data.into(), f.index)?;
        self.fonts.insert(key, font.clone());
        Some(font)
    }

    fn image(&mut self, media: &Arc<str>) -> Option<Image> {
        if let Some(i) = self.images.get(media) {
            return i.clone();
        }
        let m = self.doc.media(media)?;
        let bytes = &m.data;
        let data: krilla::Data = bytes.to_vec().into();
        // By content: names and MIME types in documents aren't reliable.
        let raster = |r: Option<(u32, u32, Vec<u8>)>| r.map(|(w, h, px)| Image::from_rgba8(px, w, h));
        let img = if bytes.starts_with(b"\x89PNG") {
            Image::from_png(data, true).ok()
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            Image::from_jpeg(data, true).ok()
        } else if bytes.starts_with(b"GIF8") {
            Image::from_gif(data, true).ok()
        } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Image::from_webp(data, true).ok()
        } else if quire_formats::metafile::is_metafile(bytes) {
            raster(quire_formats::metafile::raster_fallback(bytes, 4.0, 3000))
        } else if &*m.mime == "image/svg+xml" || bytes.windows(4).take(512).any(|w| w == b"<svg") {
            raster(quire_formats::metafile::rasterize(bytes, 4.0, 3000))
        } else {
            raster(quire_formats::metafile::decode_raster(bytes))
        };
        self.images.insert(media.clone(), img.clone());
        img
    }

    fn text(&mut self, s: &mut Surface, text: &str, st: &DrawStyle, x: f32, baseline: f32) {
        if text.is_empty() || st.hidden {
            return;
        }
        let base = baseline - st.shift;
        let runs = self.engine.shaper.glyph_runs(text, st);
        s.set_fill(Some(Fill { paint: color(st.color).into(), ..Default::default() }));
        for run in runs {
            let Some(font) = self.font(&run.font) else { continue };
            let Some(&(_, x0, _, _, _)) = run.glyphs.first() else { continue };
            let size = run.size.max(0.1);
            let glyphs: Vec<KrillaGlyph> = run
                .glyphs
                .iter()
                .map(|(id, _, y, adv, r)| KrillaGlyph {
                    glyph_id: GlyphId::new(*id),
                    text_range: r.clone(),
                    x_advance: adv / size,
                    x_offset: 0.0,
                    y_offset: -y / size,
                    y_advance: 0.0,
                    location: None,
                })
                .collect();
            let skew = run.skew;
            if skew != 0.0 {
                // Synthetic italic: shear around the baseline.
                let t = Transform::from_row(1.0, 0.0, -skew.to_radians().tan(), 1.0, 0.0, 0.0);
                s.push_transform(&Transform::from_translate(x + x0, base));
                s.push_transform(&t);
                s.draw_glyphs(Point::from_xy(0.0, 0.0), &glyphs, font, text, size, false);
                s.pop();
                s.pop();
            } else {
                s.draw_glyphs(Point::from_xy(x + x0, base), &glyphs, font, text, size, false);
            }
        }
    }

    fn para(&mut self, s: &mut Surface, pp: &ParaPlace) {
        let pl = pp.layout.clone();
        let sh = &pl.shaped;
        for li in pp.lines.clone() {
            let li = li as usize;
            let line = &pl.lines[li];
            let baseline = pp.line_top(li) + line.baseline;
            if li == 0
                && let Some((label, lx)) = &pl.label
            {
                self.text(s, &label.text, &label.style, pp.x + lx, baseline);
            }
            for f in pl.frags.iter().filter(|f| f.line as usize == li) {
                let st = &sh.styles[f.style as usize];
                let x = pp.x + f.x;
                if let Some(h) = st.highlight {
                    fill_rect(s, x, baseline - st.css_ascent - st.shift, f.w, st.css_ascent + st.css_descent, h);
                }
                let t = sh.text[f.bytes.start as usize..f.bytes.end as usize].to_owned();
                self.text(s, &t, st, x, baseline);
                let thick = st.underline_thickness.max(0.5);
                if st.underline != Underline::None {
                    let y = baseline - st.shift - st.underline_pos;
                    fill_rect(s, x, y, f.w, thick, st.color);
                    if st.underline == Underline::Double {
                        fill_rect(s, x, y + thick * 2.0, f.w, thick, st.color);
                    }
                }
                if st.strike || st.dstrike {
                    fill_rect(s, x, baseline - st.shift - st.size * 0.28, f.w, thick, st.color);
                }
            }
            for o in pl.objs.iter().filter(|o| o.line as usize == li) {
                match sh.objects.get(o.index as usize) {
                    Some(ObjBox::Image { w, h, media, floating: false }) => {
                        let media = media.clone();
                        self.draw_image(s, &media, pp.x + o.x, baseline - h, *w, *h);
                    }
                    Some(ObjBox::Text { text, style, .. }) => {
                        let st = sh.styles[*style as usize].clone();
                        let t = text.to_string();
                        self.text(s, &t, &st, pp.x + o.x, baseline);
                    }
                    _ => {}
                }
            }
        }
    }

    fn draw_image(&mut self, s: &mut Surface, media: &Arc<str>, x: f32, y: f32, w: f32, h: f32) {
        let (Some(img), Some(size)) = (self.image(media), Size::from_wh(w.max(0.1), h.max(0.1))) else { return };
        s.push_transform(&Transform::from_translate(x, y));
        s.draw_image(img, size);
        s.pop();
    }

    fn items(&mut self, s: &mut Surface, items: &[Item]) {
        for it in items {
            match it {
                Item::Rect { x, y, w, h, color } | Item::Line { x, y, w, h, color, .. } => fill_rect(s, *x, *y, *w, *h, *color),
                Item::Image { x, y, w, h, media, front: false, .. } => {
                    let media = media.clone();
                    self.draw_image(s, &media, *x, *y, *w, *h);
                }
                _ => {}
            }
        }
        for it in items {
            if let Item::Para(pp) = it {
                self.para(s, pp);
            }
        }
        // Images in front of text.
        for it in items {
            if let Item::Image { x, y, w, h, media, front: true, .. } = it {
                let media = media.clone();
                self.draw_image(s, &media, *x, *y, *w, *h);
            }
        }
    }
}

/// Renders `layout` (made from `doc` by `engine`) as a PDF.
pub fn export(doc: &Doc, layout: &DocLayout, engine: &mut Engine) -> Result<Vec<u8>, String> {
    let mut pdf = Document::new();
    let mut ctx = Ctx { doc, engine, fonts: HashMap::new(), images: HashMap::new() };
    for page in &layout.pages {
        let settings = PageSettings::from_wh(page.w, page.h).ok_or("bad page size")?;
        let mut p = pdf.start_page_with(settings);
        let mut s = p.surface();
        if let Some(bg) = doc.settings.background {
            fill_rect(&mut s, 0.0, 0.0, page.w, page.h, bg);
        }
        ctx.items(&mut s, &page.hf_items);
        ctx.items(&mut s, &page.items);
        s.finish();
        p.finish();
    }
    pdf.finish().map_err(|e| format!("PDF: {e:?}"))
}
