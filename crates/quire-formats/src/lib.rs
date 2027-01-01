//! Reading and writing documents: DOCX (read/write, lossless for what we don't model), ODT
//! (read/write), legacy Word .doc (read), plain text and Markdown/HTML (for clipboard and export).

pub mod docx;
pub mod epub;
pub mod html;
pub mod odt;
pub mod doc;
mod eot;
mod languages;
mod sfnt;
mod officeart;
pub mod gdi_fonts;
pub mod metafile;
pub mod omml;
pub mod rtf;
pub mod text;
pub mod xml;

use std::io::{Cursor, Read};
use std::sync::{Arc, Mutex};

use quire_model::{Blob, Document, Rgb, SourceFormat};

/// Word styles inherit the list ID and level independently. Combine them once
/// the full basedOn chain is available, including forward references.
fn resolve_list_levels(sheet: &mut quire_model::style::StyleSheet, levels: &std::collections::HashMap<Arc<str>, u8>) {
    for i in 0..sheet.styles.len() {
        let style = &sheet.styles[i];
        if style.para.numbering.is_none() && !levels.contains_key(&style.id) {
            continue;
        }
        let chain = sheet.chain(&style.id);
        let Some(Some(mut nr)) = chain.iter().rev().find_map(|s| s.para.numbering) else { continue };
        if let Some(&level) = chain.iter().rev().find_map(|s| levels.get(&s.id)) {
            nr.level = level;
            sheet.styles[i].para.numbering = Some(Some(nr));
        }
    }
}

/// Indexes a ZIP archive without decompressing entries; each returned [`Blob`] inflates its own
/// entry at most once on first read.
pub(crate) fn lazy_zip_parts(bytes: &[u8]) -> Result<Vec<(String, Blob)>, Error> {
    let raw: Arc<[u8]> = Arc::from(bytes);
    let archive = zip::ZipArchive::new(Cursor::new(raw)).map_err(|e| Error::Format(format!("not a zip: {e}")))?;
    let mut entries = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let Some(name) = archive.name_for_index(i) else { continue };
        if name.ends_with('/') {
            continue;
        }
        entries.push((name.to_owned(), i));
    }
    let shared = Arc::new(Mutex::new(archive));
    let mut parts = Vec::with_capacity(entries.len());
    for (name, idx) in entries {
        let zip = shared.clone();
        let blob = Blob::lazy(move || {
            let mut guard = zip.lock().unwrap_or_else(|e| e.into_inner());
            let Ok(mut f) = guard.by_index(idx) else {
                return Arc::from(&[][..]);
            };
            let mut buf = Vec::with_capacity(f.size().min(64 * 1024 * 1024) as usize);
            if f.read_to_end(&mut buf).is_err() {
                return Arc::from(&[][..]);
            }
            Arc::from(buf)
        });
        parts.push((name, blob));
    }
    Ok(parts)
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Format(String),
    Unsupported(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Format(s) => write!(f, "{s}"),
            Error::Unsupported(s) => write!(f, "unsupported: {s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Guesses a format from content (falling back to the file extension).
pub fn detect(bytes: &[u8], name: &str) -> SourceFormat {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if bytes.starts_with(b"PK") {
        // A zip: ODF packages start with an uncompressed `mimetype` entry.
        if bytes.len() > 80 && bytes[30..38] == *b"mimetype" && bytes[38..].starts_with(b"application/vnd.oasis.opendocument") {
            return SourceFormat::Odt;
        }
        return match ext.as_str() {
            "odt" | "ott" => SourceFormat::Odt,
            _ => SourceFormat::Docx,
        };
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return SourceFormat::Doc;
    }
    if bytes.starts_with(b"{\\rtf") {
        return SourceFormat::Rtf;
    }
    match ext.as_str() {
        "docx" | "docm" | "dotx" => SourceFormat::Docx,
        "odt" | "ott" | "fodt" => SourceFormat::Odt,
        "doc" | "dot" => SourceFormat::Doc,
        "md" | "markdown" => SourceFormat::Md,
        "html" | "htm" => SourceFormat::Html,
        "rtf" => SourceFormat::Rtf,
        _ => SourceFormat::Txt,
    }
}

/// Opens a document from bytes.
pub fn open(bytes: &[u8], name: &str) -> Result<Document, Error> {
    match detect(bytes, name) {
        SourceFormat::Docx => {
            let mut doc = docx::read(bytes)?;
            let original = Some(Arc::new(doc.clone()));
            Arc::make_mut(&mut doc.preserved).original = original;
            Ok(doc)
        }
        SourceFormat::Odt => odt::read(bytes),
        SourceFormat::Doc => doc::read(bytes),
        SourceFormat::Html => Ok(html::read(&String::from_utf8_lossy(bytes))),
        SourceFormat::Md => Ok(text::read_markdown(&String::from_utf8_lossy(bytes))),
        SourceFormat::Rtf => rtf::read(bytes),
        SourceFormat::Txt | SourceFormat::New => Ok(text::read_plain(&decode_text(bytes))),
    }
}

/// Formats a document can be saved as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFormat {
    Docx,
    Odt,
    Rtf,
    Epub,
    Txt,
    Html,
    Md,
}

impl SaveFormat {
    pub fn from_name(name: &str) -> Option<SaveFormat> {
        match name.rsplit('.').next()?.to_ascii_lowercase().as_str() {
            "docx" => Some(SaveFormat::Docx),
            "odt" => Some(SaveFormat::Odt),
            "rtf" => Some(SaveFormat::Rtf),
            "epub" => Some(SaveFormat::Epub),
            "txt" => Some(SaveFormat::Txt),
            "html" | "htm" => Some(SaveFormat::Html),
            "md" | "markdown" => Some(SaveFormat::Md),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            SaveFormat::Docx => "docx",
            SaveFormat::Odt => "odt",
            SaveFormat::Rtf => "rtf",
            SaveFormat::Epub => "epub",
            SaveFormat::Txt => "txt",
            SaveFormat::Html => "html",
            SaveFormat::Md => "md",
        }
    }
}

pub fn save(doc: &Document, format: SaveFormat) -> Result<Vec<u8>, Error> {
    // Formats without tracked changes get the document as if every suggestion were accepted.
    let accepted;
    let doc = if !matches!(format, SaveFormat::Docx | SaveFormat::Odt) && !doc.changes().is_empty() {
        let mut d = doc.clone();
        d.resolve_changes(None, true);
        accepted = d;
        &accepted
    } else {
        doc
    };
    match format {
        SaveFormat::Docx => docx::write(doc),
        SaveFormat::Odt => odt::write(doc),
        SaveFormat::Rtf => Ok(rtf::write(doc)),
        SaveFormat::Epub => epub::write(doc),
        SaveFormat::Txt => Ok(doc.plain_text().into_bytes()),
        SaveFormat::Html => Ok(html::write(doc, &doc.body).into_bytes()),
        SaveFormat::Md => Ok(text::write_markdown(doc).into_bytes()),
    }
}

/// `share` thousandths of `fore` over `back`, which is how Word's halftone patterns look. Halves go
/// towards `fore` (measured in Word).
fn halftone(fore: Rgb, back: Rgb, share: u32) -> Rgb {
    let mix = |at: u32| {
        let [fore, back] = [fore, back].map(|c| c.0 >> at & 0xFF);
        let step = (fore.abs_diff(back) * share + 500) / 1000;
        (if fore > back { back + step } else { back - step }) << at
    };
    Rgb(mix(16) | mix(8) | mix(0))
}

/// UTF-8 (with or without BOM), UTF-16 with BOM, else Windows-1252.
pub fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return encoding_rs::UTF_16LE.decode(bytes).0.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return encoding_rs::UTF_16BE.decode(bytes).0.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    }
}
