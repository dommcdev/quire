//! What's copied goes on the clipboard as a small DOCX of its own too, beside the HTML, so that
//! nothing is lost on the way to another document. Pasting does what Word does by default (measured
//! in Word): a style the document has, by name, stays as it is there; one it lacks comes along with
//! its whole look; lists and notes come along as new ones; and what refers to the theme takes on that
//! of the document.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use quire_model::numbering::{AbstractNum, Level, Num};
use quire_model::*;

use super::read::read_parts;
use super::write::{content_types_xml, rels_xml, style_props_xml, write};
use super::{Package, REGENERATED, REL_CORE, REL_FONT_TABLE, REL_HYPERLINK, REL_IMAGE, REL_SETTINGS, REL_THEME, REL_WEB_SETTINGS, Rel};
use crate::xml::{self, El, Node};

/// The clipboard type of what [`copy`] makes.
pub const CLIP_TYPE: &str = "application/x-quire-docx";

/// `blocks` of `doc` as a DOCX for the clipboard.
pub fn copy(doc: &Document, blocks: &[Block]) -> Option<Vec<u8>> {
    let mut objects = Vec::new();
    objects_in(blocks, &mut objects);
    let used = |id: u32, foot: bool| objects.iter().any(|o| matches!(o, Inline::FootnoteRef(i) if foot && *i == id) || matches!(o, Inline::EndnoteRef(i) if !foot && *i == id));
    let notes = |all: &[Note], foot| Arc::new(all.iter().filter(|n| used(n.id, foot)).cloned().collect::<Vec<_>>());
    let (footnotes, endnotes) = (notes(&doc.footnotes, true), notes(&doc.endnotes, false));
    footnotes.iter().chain(endnotes.iter()).for_each(|n| objects_in(&n.blocks, &mut objects));

    let raw: Vec<&str> = objects.iter().filter_map(|o| raw_xml(o)).collect();
    let levels = doc.numbering.abstracts.iter().flat_map(|a| &a.levels).chain(doc.numbering.nums.iter().flat_map(|n| &n.overrides).filter_map(|o| o.level.as_ref()));
    let mut pictures: HashSet<&str> = levels.filter_map(|l| l.picture.as_ref()?.media.as_deref()).collect();
    for o in &objects {
        match o {
            Inline::Image(i) => _ = pictures.insert(&i.media),
            Inline::Shape(d) => pictures.extend(d.parts.iter().filter_map(|p| p.image.as_deref())),
            _ => {}
        }
    }
    let media = doc.media.iter().filter(|m| pictures.contains(&*m.name) || raw.iter().any(|x| x.contains(&*m.name))).cloned().collect();

    // The parts of the file that charts and the like refer to.
    let mut preserved = Preserved { format: SourceFormat::Docx, field_sources: doc.preserved.field_sources.clone(), ..Default::default() };
    if let Some(pkg) = Package::from_document(doc) {
        let ids: HashSet<&str> = raw.iter().flat_map(|x| rel_ids(x)).collect();
        let rels: Vec<Rel> = pkg.rels_of(&pkg.main).into_iter().filter(|r| ids.contains(&*r.id)).collect();
        if !rels.is_empty() {
            let mut parts = with_all_they_need(&pkg, &rels);
            for path in ["_rels/.rels", "[Content_Types].xml"] {
                parts.extend(pkg.raw(path).map(|raw| (path.to_owned(), raw.clone())));
            }
            parts.push((pkg.main.clone(), Vec::new().into()));
            parts.push((Package::rels_path(&pkg.main), rels_xml(&rels).into_bytes().into()));
            preserved.parts = Package::new(parts).into_preserved();
        }
    }
    // Picture bullets are written anew, with their pictures.
    let mut numbering = doc.numbering.clone();
    let pictured = |l: &Level| l.picture.is_some();
    if numbering.abstracts.iter().any(|a| a.levels.iter().any(pictured)) || numbering.nums.iter().flat_map(|n| &n.overrides).any(|o| o.level.as_ref().is_some_and(pictured)) {
        let n = Arc::make_mut(&mut numbering);
        n.extra_xml = None;
        n.abstracts.iter_mut().filter(|a| a.levels.iter().any(pictured)).for_each(|a| a.source_xml = None);
        let levels = n.abstracts.iter_mut().flat_map(|a| &mut a.levels).chain(n.nums.iter_mut().flat_map(|n| &mut n.overrides).filter_map(|o| o.level.as_mut()));
        levels.filter(|l| pictured(l)).for_each(|l| {
            l.source_xml = None;
            // (Word refuses one without a picture.)
            l.picture = l.picture.take().filter(|p| p.media.is_some());
        });
    }
    let settings = Settings { background: None, background_theme: None, background_vml: None, background_tile: None, ..(*doc.settings).clone() };
    let fragment = Document {
        body: blocks.to_vec(),
        styles: doc.styles.clone(),
        numbering,
        theme: doc.theme.clone(),
        settings: Arc::new(settings),
        footnotes,
        endnotes,
        media: Arc::new(media),
        preserved: Arc::new(preserved),
        ..Default::default()
    };
    write(&fragment).ok()
}

/// The blocks that [`copy`] put in `bytes`, ready for `doc`, which gets what they need.
pub fn paste(bytes: &[u8], doc: &mut Document) -> Option<Vec<Block>> {
    let parts = crate::lazy_zip_parts(bytes).ok()?;
    let source = read_parts(parts.clone(), None).ok()?;
    let pkg = Package::new(parts);
    let main = pkg.main_document()?;
    let dir = main.rsplit_once('/').map_or("", |d| d.0);
    let part = |name: &str| if dir.is_empty() { name.to_owned() } else { format!("{dir}/{name}") };
    let there = Package::from_document(doc);

    // New ids for what's numbered.
    let next = |ids: &mut dyn Iterator<Item = i64>| ids.max().unwrap_or(0).max(0) + 1;
    let notes = next(&mut doc.footnotes.iter().chain(doc.endnotes.iter()).map(|n| n.id as i64));
    let lists = next(&mut doc.numbering.nums.iter().map(|n| n.id as i64));
    let abstracts = next(&mut doc.numbering.abstracts.iter().map(|a| a.id as i64));

    let mut trees = Vec::new();
    for path in [main.clone(), part("footnotes.xml"), part("endnotes.xml"), part("numbering.xml")] {
        if let Some(tree) = pkg.raw(&path).and_then(|raw| xml::parse(raw).ok()) {
            trees.push((path, tree));
        }
    }
    // Bookmarks come along if all of them was copied and there's none of that name.
    let mut names_there = HashSet::from(["_goback".to_owned()]);
    let mut bookmarks = 0;
    for story in doc.stories() {
        for m in doc.para_paths(story).iter().filter_map(|path| doc.para(story, path)).flat_map(|p| &p.markers) {
            if let MarkerKind::BookmarkStart { id, name } = &m.kind {
                names_there.insert(name.to_lowercase());
                bookmarks = bookmarks.max(*id as i64 + 1);
            }
        }
    }
    let (mut starts, mut ends) = (HashSet::new(), HashSet::new());
    for (_, tree) in &trees {
        each(tree, &mut |e| {
            if let Some(id) = e.attr("w:id") {
                match e.name.as_str() {
                    "w:bookmarkStart" if e.attr("w:name").is_some_and(|n| names_there.insert(n.to_lowercase())) => _ = starts.insert(id.to_owned()),
                    "w:bookmarkEnd" => _ = ends.insert(id.to_owned()),
                    _ => {}
                }
            }
        });
    }
    let mut styles = Styles { from: &source.styles, to: &doc.styles, ids: HashMap::new(), new: Vec::new() };
    for (path, tree) in &trees {
        if *path != part("numbering.xml") {
            each(tree, &mut |e| {
                if matches!(e.name.as_str(), "w:pStyle" | "w:rStyle" | "w:tblStyle") {
                    e.val().map(|id| styles.bring(id));
                }
            });
        }
    }
    let Styles { ids: style_ids, new: new_styles, .. } = styles;

    // New names for parts and relationships that would clash.
    let taken = |path: &str| {
        let name = path.rsplit('/').next().unwrap();
        doc.media.iter().any(|m| *m.name == *name) || there.as_ref().is_some_and(|p| p.raw(path).is_some())
    };
    let is_own = |path: &str| path == main || path.ends_with(".rels") || path.starts_with('[') || ["styles", "numbering", "settings", "footnotes", "endnotes"].iter().any(|n| path == part(&format!("{n}.xml")));
    let names: HashMap<String, String> = pkg.parts.iter().map(|(path, _)| path).filter(|p| !is_own(p) && taken(p)).map(|path| {
        let (stem, ext) = path.rsplit_once('.').unwrap_or((path, "bin"));
        let free = (2..).map(|n| format!("{stem}-{n}.{ext}")).find(|p| !taken(p) && pkg.raw(p).is_none()).unwrap();
        (path.clone(), free)
    }).collect();
    let there_rels = there.as_ref().map(|p| p.rels_of(&p.main)).unwrap_or_default();
    let mut n = 0;
    let rel_names: HashMap<String, String> = pkg.rels_of(&main).into_iter().map(|r| {
        let free = std::iter::repeat_with(|| { n += 1; format!("rIdP{n}") }).find(|id| !there_rels.iter().any(|r| r.id == *id)).unwrap();
        (r.id, free)
    }).collect();

    // The same package with all of these, read as part of the document.
    let mut lists_used = HashSet::new();
    let mut files: BTreeMap<String, Blob> = BTreeMap::new();
    let mut style_tree = El::new("w:styles");
    style_tree.children = new_styles.into_iter().map(Node::El).collect();
    trees.push((part("styles.xml"), style_tree));
    for (path, mut tree) in trees {
        let is_numbering = path == part("numbering.xml");
        change(&mut tree, &mut |e| {
            let add = |v: &mut String, n: i64| if let Ok(id) = v.parse::<i64>() && id > 0 { *v = (id + n).to_string() };
            let from_zero = |v: &mut String| if let Ok(id) = v.parse::<i64>() { *v = (id + abstracts).to_string() };
            for (name, v) in &mut e.attrs {
                match (e.name.as_str(), name.as_str()) {
                    ("w:pStyle" | "w:rStyle" | "w:tblStyle", "w:val") => if let Some(id) = style_ids.get(v.as_str()) { *v = id.to_string() },
                    ("w:numId", "w:val") => {
                        add(v, lists);
                        lists_used.insert(v.parse::<i32>().unwrap_or(0));
                    }
                    ("w:num", "w:numId") => add(v, lists),
                    ("w:abstractNum", "w:abstractNumId") | ("w:abstractNumId", "w:val") => from_zero(v),
                    ("w:footnoteReference" | "w:endnoteReference" | "w:footnote" | "w:endnote", "w:id") => add(v, notes),
                    ("w:bookmarkStart" | "w:bookmarkEnd", "w:id") => if let Ok(id) = v.parse::<i64>() { *v = (id + bookmarks).to_string() },
                    (_, name) if name.starts_with("r:") && path == main => if let Some(id) = rel_names.get(v.as_str()) { *v = id.clone() },
                    _ => {}
                }
            }
            e.children.retain(|c| match c {
                Node::El(c) if c.name.starts_with("w:comment") => false,
                Node::El(c) if c.name.starts_with("w:bookmark") => c.attr("w:id").is_some_and(|id| starts.contains(id) && ends.contains(id)),
                // (A style that was there keeps its own list, or none.)
                Node::El(c) if is_numbering && c.name == "w:pStyle" => c.val().is_some_and(|id| style_ids.get(id).is_some_and(|id| doc.styles.get(id).is_none())),
                _ => true,
            });
        });
        let decls: Vec<_> = tree.attrs.iter().filter(|a| a.0.starts_with("xmlns")).map(|a| a.0.clone()).collect();
        tree.attrs.retain(|a| !decls.contains(&a.0));
        let out = tree.to_xml();
        let end = out.find(['>', '/']).unwrap_or(out.len());
        files.insert(path, format!("{}{}{}", &out[..end], xml::all_ooxml_decls(), &out[end..]).into_bytes().into());
    }
    let renamed = |path: &str| names.get(path).cloned().unwrap_or_else(|| path.to_owned());
    for (path, data) in &pkg.parts {
        let owner = path.strip_suffix(".rels").and_then(|p| p.rsplit_once("_rels/")).map(|(dir, name)| format!("{dir}{name}"));
        match owner {
            Some(owner) if !owner.is_empty() => {
                let mut rels = pkg.rels_of(&owner);
                for r in &mut rels {
                    let target = pkg.resolve(&owner, &r.target);
                    if !r.external && names.contains_key(&target) {
                        r.target = format!("/{}", renamed(&target));
                    }
                    if owner == main {
                        r.id = rel_names[&r.id].clone();
                    }
                }
                files.insert(Package::rels_path(&renamed(&owner)), rels_xml(&rels).into_bytes().into());
            }
            _ => _ = files.entry(renamed(path)).or_insert_with(|| data.clone()),
        }
    }
    let theme = doc.theme.clone();
    let read = read_parts(files.clone().into_iter().collect(), Some(&theme)).ok()?;

    let new_ids: HashSet<&Arc<str>> = style_ids.values().filter(|id| doc.styles.get(id).is_none()).collect();
    if !new_ids.is_empty() {
        let sheet = Arc::make_mut(&mut doc.styles);
        read.styles.styles.iter().filter(|s| new_ids.contains(&s.id)).for_each(|s| sheet.upsert(Style { is_default: false, ..s.clone() }));
    }
    bring_lists(&read.numbering, &lists_used, Arc::make_mut(&mut doc.numbering));
    for (new, all) in [(&read.footnotes, &mut doc.footnotes), (&read.endnotes, &mut doc.endnotes)] {
        if !new.is_empty() {
            Arc::make_mut(all).extend(new.iter().cloned());
        }
    }
    if !read.media.is_empty() {
        Arc::make_mut(&mut doc.media).extend(read.media.iter().cloned());
    }
    let mut objects = Vec::new();
    objects_in(&read.body, &mut objects);
    let ids: HashSet<&str> = objects.iter().filter_map(|o| raw_xml(o)).flat_map(rel_ids).collect();
    let new = Package::new(files.into_iter().collect());
    // (A picture's own is made anew when saving.)
    let structure = |r: &Rel| REGENERATED.contains(&r.ty.as_str()) || [REL_CORE, REL_FONT_TABLE, REL_SETTINGS, REL_THEME, REL_WEB_SETTINGS].contains(&r.ty.as_str());
    let rels: Vec<Rel> = new.rels_of(&main).into_iter().filter(|r| ids.contains(&*r.id) && !structure(r)).collect();
    let only_pictures = objects.iter().all(|o| raw_xml(o).is_none() || matches!(o, Inline::Image(_))) && rels.iter().all(|r| r.ty == REL_IMAGE);
    if !rels.is_empty() && !only_pictures {
        add_parts(doc, &new, &rels);
    }
    if !read.preserved.field_sources.is_empty() {
        let all = &mut Arc::make_mut(&mut doc.preserved).field_sources;
        all.extend(read.preserved.field_sources.iter().cloned());
        all.sort_unstable_by_key(|f| f.instr.as_ptr());
    }
    doc.styles_changed();
    Some(read.body)
}

/// Brings styles to a document that may have others.
struct Styles<'a> {
    from: &'a StyleSheet,
    to: &'a StyleSheet,
    /// What those of `from` are called in `to`.
    ids: HashMap<Arc<str>, Arc<str>>,
    new: Vec<El>,
}

impl Styles<'_> {
    fn bring(&mut self, id: &str) -> Option<Arc<str>> {
        if let Some(id) = self.ids.get(id) {
            return Some(id.clone());
        }
        let s = self.from.get(id)?;
        if let Some(same) = self.to.styles.iter().find(|t| t.kind == s.kind && t.name.eq_ignore_ascii_case(&s.name)) {
            self.ids.insert(s.id.clone(), same.id.clone());
            return Some(same.id.clone());
        }
        let free = |id: &str| self.to.get(id).is_none() && !self.ids.values().any(|i| **i == *id);
        let new: Arc<str> = std::iter::once(id.to_owned()).chain((2..).map(|n| format!("{id}{n}"))).find(|id| free(id)).unwrap().into();
        self.ids.insert(s.id.clone(), new.clone());
        let parent = s.based_on.as_deref().and_then(|b| self.bring(b));
        // Its base may look different there; the style has to look the same.
        let mut base = match (&parent, &s.based_on) {
            (Some(p), Some(b)) if self.to.get(p).is_none() => look(self.from, Some(b), s.kind),
            (p, _) => {
                let mut l = look(self.to, p.as_deref(), s.kind);
                // (Numbers of lists mean nothing to another document.)
                l.0.numbering = l.0.numbering.map(|n| n.map(|n| NumRef { num_id: -1, ..n }));
                l
            }
        };
        base.0.style = None;
        let own = look(self.from, Some(id), s.kind);
        let props = style_props_xml(&own.0.beyond(&base.0), &own.1.beyond(&base.1));
        let source = s.source_xml.as_deref().unwrap_or_default();
        let parse = |x: &str| xml::parse(format!("<x{}>{x}</x>", xml::all_ooxml_decls()).as_bytes()).map(|mut e| std::mem::take(&mut e.children)).unwrap_or_default();
        let Some(Node::El(mut e)) = parse(source).into_iter().next() else { return Some(new) };
        e.attrs.retain(|a| !matches!(a.0.as_str(), "w:styleId" | "w:default"));
        e.attrs.push(("w:styleId".into(), new.to_string()));
        e.children.retain(|c| !matches!(c, Node::El(c) if matches!(c.name.as_str(), "w:basedOn" | "w:next" | "w:link" | "w:pPr" | "w:rPr")));
        let place = |e: &El, before: &[&str]| e.children.iter().position(|c| matches!(c, Node::El(c) if before.contains(&c.name.as_str()))).unwrap_or(e.children.len());
        let at = place(&e, &["w:tblPr", "w:trPr", "w:tcPr", "w:tblStylePr"]);
        e.children.splice(at..at, parse(&props));
        if let Some(p) = parent {
            let mut based = El::new("w:basedOn");
            based.attrs.push(("w:val".into(), p.to_string()));
            let at = e.children.iter().rposition(|c| matches!(c, Node::El(c) if matches!(c.name.as_str(), "w:name" | "w:aliases"))).map_or(0, |i| i + 1);
            e.children.insert(at, Node::El(based));
        }
        self.new.push(e);
        Some(new)
    }
}

/// How a style looks, with all it's based on. Character styles only say what they change.
fn look(sheet: &StyleSheet, id: Option<&str>, kind: StyleKind) -> (ParaProps, CharProps) {
    let mut l = if kind == StyleKind::Character { Default::default() } else { (sheet.default_para.clone(), sheet.default_chars.clone()) };
    for s in id.map(|id| sheet.chain(id)).unwrap_or_default() {
        l.0.merge_from(&s.para);
        l.1.merge_from(&s.chars);
    }
    l
}

fn bring_lists(from: &Numbering, used: &HashSet<i32>, to: &mut Numbering) {
    let bullets = to.abstracts.iter().flat_map(|a| &a.levels).filter_map(|l| l.picture.as_ref()).map(|p| p.id + 1).max().unwrap_or(0);
    let picture = |l: &mut Level| {
        if let Some(p) = &mut l.picture {
            p.id += bullets;
            l.source_xml = None;
        }
    };
    for num in from.nums.iter().filter(|n| used.contains(&n.id)) {
        let Some(list) = from.resolved_abstract(num.abstract_id) else { continue };
        if !to.abstracts.iter().any(|a| a.id == list.id) {
            let mut list = AbstractNum { style_link: None, num_style_link: None, source_xml: None, ..list.clone() };
            list.levels.iter_mut().for_each(picture);
            to.abstracts.push(list);
        }
        let mut num = Num { abstract_id: list.id, ..num.clone() };
        num.overrides.iter_mut().filter_map(|o| o.level.as_mut()).for_each(picture);
        to.nums.push(num);
    }
}

/// Adds the parts these relationships of `from`'s document lead to, and the relationships.
fn add_parts(doc: &mut Document, from: &Package, rels: &[Rel]) {
    let there = Package::from_document(doc).unwrap_or_else(|| Package { main: "word/document.xml".into(), ..Default::default() });
    let types = |p: &Package| {
        let (mut by_ext, mut by_name) = (BTreeMap::new(), BTreeMap::new());
        for e in p.raw("[Content_Types].xml").and_then(|raw| xml::parse(raw).ok()).iter().flat_map(|t| t.elements()) {
            let Some(ty) = e.attr("ContentType").map(str::to_owned) else { continue };
            if let Some(ext) = e.attr("Extension") {
                by_ext.insert(ext.to_ascii_lowercase(), ty);
            } else if let Some(name) = e.attr("PartName") {
                by_name.insert(name.to_owned(), ty);
            }
        }
        (by_ext, by_name)
    };
    let (new_exts, new_names) = types(from);
    let (exts, mut names) = types(&there);
    let parts = with_all_they_need(from, rels);
    for (path, _) in parts.iter().filter(|p| !p.0.ends_with(".rels")) {
        // (A part with a new name has the type of the old one's.)
        let ext = path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
        let old = |name: &str| name.rsplit_once('.').zip(path.rsplit_once('.')).is_some_and(|(a, b)| b.0.rsplit_once('-').is_some_and(|b| a.0[1..] == *b.0) && a.1 == b.1);
        let ty = new_names.get(&format!("/{path}")).or_else(|| new_names.iter().find(|n| old(n.0)).map(|n| n.1)).or_else(|| new_exts.get(&ext));
        if let Some(ty) = ty {
            names.insert(format!("/{path}"), ty.clone());
        }
    }
    let mut all = there.rels_of(&there.main);
    all.extend(rels.iter().cloned().map(|r| if r.external || r.target.starts_with('#') { r } else { Rel { target: format!("/{}", from.resolve(&from.main_document().unwrap_or_default(), &r.target)), ..r } }));
    let rels_path = Package::rels_path(&there.main);
    let mut out = there.parts;
    if out.is_empty() {
        out.push((there.main, Vec::new().into()));
    }
    out.retain(|(path, _)| *path != rels_path && path != "[Content_Types].xml");
    out.extend(parts);
    out.push((rels_path, rels_xml(&all).into_bytes().into()));
    out.push(("[Content_Types].xml".into(), content_types_xml(exts, names).into_bytes().into()));
    Arc::make_mut(&mut doc.preserved).parts = Package::new(out).into_preserved();
}

/// The parts these relationships of the document lead to, and those they need in turn.
fn with_all_they_need(pkg: &Package, rels: &[Rel]) -> Vec<(String, Blob)> {
    let mut out: Vec<(String, Blob)> = Vec::new();
    let main = pkg.main_document().unwrap_or_default();
    let mut todo: Vec<String> = rels.iter().filter(|r| !r.external).map(|r| pkg.resolve(&main, &r.target)).collect();
    while let Some(path) = todo.pop() {
        let Some(data) = pkg.raw(&path).filter(|_| path != main && !out.iter().any(|p| p.0 == path)) else { continue };
        out.push((path.clone(), data.clone()));
        let own = Package::rels_path(&path);
        if let Some(data) = pkg.raw(&own) {
            out.push((own, data.clone()));
            todo.extend(pkg.rels_of(&path).iter().filter(|r| !r.external && r.ty != REL_HYPERLINK).map(|r| pkg.resolve(&path, &r.target)));
        }
    }
    out
}

fn objects_in<'a>(blocks: &'a [Block], out: &mut Vec<&'a Inline>) {
    for b in blocks {
        match b {
            Block::Para(p) => {
                for o in &p.objects {
                    out.push(o);
                    if let Inline::Shape(d) = o {
                        d.parts.iter().for_each(|p| objects_in(&p.text, out));
                    }
                }
            }
            Block::Table(t) => t.rows.iter().flat_map(|r| &r.cells).for_each(|c| objects_in(&c.blocks, out)),
        }
    }
}

/// The XML an object is saved with, if it's kept.
fn raw_xml(o: &Inline) -> Option<&str> {
    match o {
        Inline::Shape(d) => Some(&d.source_xml),
        Inline::Image(i) => i.source_xml.as_deref(),
        Inline::Ruby(r) => Some(&r.source_xml),
        Inline::Opaque(x) => Some(x),
        _ => None,
    }
}

/// The relationships it names.
fn rel_ids(xml: &str) -> impl Iterator<Item = &str> {
    xml.split(" r:").skip(1).filter_map(|x| x.split_once("=\"")?.1.split('"').next())
}

fn each(e: &El, f: &mut impl FnMut(&El)) {
    f(e);
    e.elements().for_each(|c| each(c, f));
}

fn change(e: &mut El, f: &mut impl FnMut(&mut El)) {
    f(e);
    for c in &mut e.children {
        if let Node::El(c) = c {
            change(c, f);
        }
    }
}
