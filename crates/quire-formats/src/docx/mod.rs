//! DOCX (Office Open XML WordprocessingML).
//!
//! Round trip: the source package is kept (as [`Preserved::parts`]); the writer regenerates the
//! parts we model (document, styles, numbering, headers/footers, notes, comments, media,
//! relationships, content types) and copies every other part verbatim. Styles, numbering
//! definitions and images we didn't touch are re-emitted from their original XML.

mod background;
mod pattern;
mod chart;
mod chart_fonts;
mod databind;
mod read;
mod stretch;
pub mod validate;
mod wordart;
mod write;

use std::collections::HashMap;

use quire_model::{Blob, Document, PreservedPart};

pub(crate) use read::{FIELD_END, field_head, formats_by_instr, outline_pad, text_path_drawing};
pub(crate) use wordart::type_xml;
pub(crate) use write::grouped_picture;
pub use read::{is_watermark, read, watermark};
pub use validate::{audit_package, validate, PackageAudit, Severity, ValidationIssue};
pub use write::{
    chart_drawing, patch_shape_geometry, preset_shape, set_shape_text, text_box, rich_text_box, sp_pr_xml, anchor_drawing,
    update_chart_drawing, write,
};

pub(crate) const REL_DOCUMENT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
/// Main-part relationships the writer rebuilds from the document model.
const REGENERATED: &[&str] = &[REL_STYLES, REL_NUMBERING, REL_HEADER, REL_FOOTER, REL_FOOTNOTES, REL_ENDNOTES, REL_COMMENTS];
pub(crate) const REL_STYLES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
pub(crate) const REL_NUMBERING: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";
pub(crate) const REL_SETTINGS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings";
pub(crate) const REL_THEME: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";
pub(crate) const REL_HEADER: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header";
pub(crate) const REL_FOOTER: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer";
pub(crate) const REL_FOOTNOTES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";
pub(crate) const REL_ENDNOTES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes";
pub(crate) const REL_COMMENTS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";
pub(crate) const REL_COMMENTS_EXT: &str = "http://schemas.microsoft.com/office/2011/relationships/commentsExtended";
pub(crate) const REL_COMMENTS_IDS: &str = "http://schemas.microsoft.com/office/2016/09/relationships/commentsIds";
pub(crate) const REL_COMMENTS_EXTENSIBLE: &str = "http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible";
pub(crate) const REL_HYPERLINK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
pub(crate) const REL_IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
// Derived media names end in the original VML image's basename.
const OLE_PRINT_PREFIX: &str = "ole-print/";
pub(crate) const REL_CORE: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
pub(crate) const REL_APP: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties";
pub(crate) const REL_FONT_TABLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable";
pub(crate) const REL_FONT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/font";
pub(crate) const REL_WEB_SETTINGS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/webSettings";

#[derive(Clone, Debug, PartialEq)]
pub struct Rel {
    pub id: String,
    pub ty: String,
    pub target: String,
    pub external: bool,
}

/// The parts of a zip package.
#[derive(Clone, Debug, Default)]
pub struct Package {
    pub parts: Vec<(String, Blob)>,
    index: HashMap<String, usize>,
    pub main: String,
    /// Original part path of each header/footer, by index into `Document::header_footers`.
    pub hf_parts: Vec<String>,
}

impl Package {
    pub fn new(parts: Vec<(String, Blob)>) -> Package {
        let index = parts.iter().enumerate().map(|(i, (n, _))| (n.trim_start_matches('/').to_owned(), i)).collect();
        Package { parts, index, main: String::new(), hf_parts: Vec::new() }
    }

    /// Rebuilds the source package a document was read from.
    pub fn from_document(doc: &Document) -> Option<Package> {
        if doc.preserved.format != quire_model::SourceFormat::Docx || doc.preserved.parts.is_empty() {
            return None;
        }
        let parts = doc.preserved.parts.iter().map(|p| (p.path.to_string(), p.data.clone())).collect();
        let mut pkg = Package::new(parts);
        pkg.main = pkg.main_document().unwrap_or_else(|| "word/document.xml".into());
        Some(pkg)
    }

    pub fn into_preserved(self) -> Vec<PreservedPart> {
        self.parts.into_iter().map(|(path, data)| PreservedPart { path: path.into(), content_type: None, data }).collect()
    }

    pub fn raw(&self, path: &str) -> Option<&Blob> {
        self.index.get(path.trim_start_matches('/')).map(|&i| &self.parts[i].1)
    }

    pub fn main_document(&self) -> Option<String> {
        let rels = self.rels_of("");
        rels.iter()
            .find(|r| r.ty == REL_DOCUMENT)
            .map(|r| self.resolve("", &r.target))
            .or_else(|| self.raw("word/document.xml").map(|_| "word/document.xml".into()))
    }

    /// The `.rels` path for `part` ("" = the package root).
    pub fn rels_path(part: &str) -> String {
        if part.is_empty() {
            return "_rels/.rels".into();
        }
        match part.rsplit_once('/') {
            Some((dir, name)) => format!("{dir}/_rels/{name}.rels"),
            None => format!("_rels/{part}.rels"),
        }
    }

    pub fn rels_of(&self, part: &str) -> Vec<Rel> {
        let Some(bytes) = self.raw(&Self::rels_path(part)) else { return Vec::new() };
        let Ok(root) = crate::xml::parse(bytes) else { return Vec::new() };
        root.elements()
            .filter(|e| e.local() == "Relationship")
            .filter_map(|e| {
                Some(Rel {
                    id: e.attr("Id")?.to_owned(),
                    ty: normalize_rel_type(e.attr("Type")?),
                    target: e.attr("Target")?.to_owned(),
                    external: e.attr("TargetMode") == Some("External"),
                })
            })
            .collect()
    }

    /// Resolves a relationship target relative to the part that owns it.
    pub fn resolve(&self, base_part: &str, target: &str) -> String {
        if let Some(abs) = target.strip_prefix('/') {
            return abs.to_owned();
        }
        let dir = base_part.rsplit_once('/').map_or("", |(d, _)| d);
        let mut segs: Vec<&str> = if dir.is_empty() { Vec::new() } else { dir.split('/').collect() };
        for s in target.split('/') {
            match s {
                ".." => {
                    segs.pop();
                }
                "." | "" => {}
                s => segs.push(s),
            }
        }
        segs.join("/")
    }
}

/// Strict OOXML relationship types → transitional.
fn normalize_rel_type(t: &str) -> String {
    if let Some(rest) = t.strip_prefix("http://purl.oclc.org/ooxml/officeDocument/relationships/") {
        return format!("http://schemas.openxmlformats.org/officeDocument/2006/relationships/{rest}");
    }
    t.to_owned()
}
