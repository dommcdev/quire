//! Version history: a copy of a document each time it's saved, kept in
//! `$XDG_DATA_HOME/quire/history/<hash of its path>/<unix ms>.<ext>`, the newest 50 per file.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP: usize = 50;

/// Separate layout and image workers: versions can use the same media names
/// for different pictures. Only the page painter sees this document.
pub struct Preview {
    pub index: usize,
    pub page: usize,
    pub view: Box<crate::state::App>,
    pub confirming: bool,
}

pub fn preview(s: &mut crate::state::App, index: usize) {
    let Some(v) = s.versions.get(index) else { return };
    let doc = std::fs::read(&v.file).map_err(|e| e.to_string())
        .and_then(|b| quire_formats::open(&b, &v.file.to_string_lossy()).map_err(|e| e.to_string()));
    match doc {
        Ok(doc) => {
            let mut view = Box::new(crate::state::App::with_document(doc, None));
            view.prefs.spellcheck = false;
            if let Some(waker) = s.waker.clone() {
                crate::setup(&mut view, waker);
            }
            s.version_preview = Some(Preview { index, page: 0, view, confirming: false });
        }
        Err(e) => {
            s.version_preview = None;
            s.toast(format!("Couldn't preview this version: {e}"));
        }
    }
}

pub fn step(s: &mut crate::state::App, delta: isize) {
    if let Some(p) = &mut s.version_preview {
        p.page = p.page.saturating_add_signed(delta).min(p.view.layout.pages.len().saturating_sub(1));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub file: PathBuf,
    /// When it was saved (Unix milliseconds).
    pub ms: u64,
    pub size: u64,
}

fn base() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("quire").join("history"))
}

/// The folder a document's versions live in, named by a hash of its absolute path.
fn dir_for(doc: &Path) -> Option<PathBuf> {
    let abs = std::fs::canonicalize(doc).unwrap_or_else(|_| doc.to_path_buf());
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in abs.to_string_lossy().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    Some(base()?.join(format!("{h:016x}")))
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// A document's saved versions, newest first.
pub fn list(doc: &Path) -> Vec<Version> {
    let Some(dir) = dir_for(doc) else {
        return Vec::new();
    };
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<Version> = rd
        .flatten()
        .filter_map(|e| {
            let file = e.path();
            let ms = file.file_stem()?.to_str()?.parse::<u64>().ok()?;
            let size = e.metadata().ok()?.len();
            Some(Version { file, ms, size })
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.ms));
    out
}

/// Keeps `bytes` as a version of `doc` saved at `ms` (unless it's the same as the newest), and
/// drops the oldest beyond the limit.
pub fn record_at(doc: &Path, bytes: &[u8], ms: u64) {
    let Some(dir) = dir_for(doc) else { return };
    let existing = list(doc);
    if existing
        .first()
        .and_then(|v| std::fs::read(&v.file).ok())
        .is_some_and(|b| b == bytes)
    {
        return;
    }
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let ext = doc
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .unwrap_or_else(|| "docx".into());
    let _ = std::fs::write(dir.join(format!("{ms}.{ext}")), bytes);
    let _ = std::fs::write(dir.join("source"), doc.to_string_lossy().as_bytes());
    for old in list(doc).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(old.file);
    }
}

/// Before `doc` is first overwritten, keeps what's on disk (dated by its modification time) so
/// the original can be restored.
pub fn keep_original(doc: &Path) {
    if !list(doc).is_empty() {
        return;
    }
    let Ok(bytes) = std::fs::read(doc) else {
        return;
    };
    let ms = std::fs::metadata(doc)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or_else(|| now_ms().saturating_sub(1));
    record_at(doc, &bytes, ms);
}

/// "Just now", "5 minutes ago", "Yesterday", "3 weeks ago"…
pub fn age(ms: u64, now: u64) -> String {
    let s = now.saturating_sub(ms) / 1000;
    let n = |v: u64, unit: &str| format!("{v} {unit}{} ago", if v == 1 { "" } else { "s" });
    match s {
        0..60 => "Just now".into(),
        60..3600 => n(s / 60, "minute"),
        3600..86_400 => n(s / 3600, "hour"),
        86_400..172_800 => "Yesterday".into(),
        172_800..1_209_600 => n(s / 86_400, "day"),
        1_209_600..5_184_000 => n(s / 604_800, "week"),
        _ => n(s / 2_592_000, "month"),
    }
}

// ---- autosave / crash recovery ----------------------------------------------------------------

/// An autosaved recovery snapshot found on disk.
#[derive(Clone, Debug, PartialEq)]
pub struct Recovery {
    pub file: PathBuf,
    pub meta: PathBuf,
    pub original: Option<PathBuf>,
    pub ms: u64,
}

fn recovery_dir() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("quire").join("recovery"))
}

fn recovery_key(doc: Option<&Path>) -> String {
    match doc {
        Some(p) => {
            let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in abs.to_string_lossy().bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            format!("{h:016x}")
        }
        None => "untitled".into(),
    }
}

/// Atomically writes a crash-recovery DOCX snapshot for `doc` (`None` = untitled).
pub fn save_recovery(doc: Option<&Path>, bytes: &[u8]) {
    let Some(dir) = recovery_dir() else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let key = recovery_key(doc);
    let tmp = dir.join(format!("{key}.docx.tmp"));
    let dst = dir.join(format!("{key}.docx"));
    let meta = dir.join(format!("{key}.meta"));
    if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, &dst).is_ok() {
        let orig = doc.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let _ = std::fs::write(&meta, format!("ms={}\npath={orig}\n", now_ms()));
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Deletes any recovery snapshot for `doc`.
pub fn clear_recovery(doc: Option<&Path>) {
    let Some(dir) = recovery_dir() else { return };
    let key = recovery_key(doc);
    let _ = std::fs::remove_file(dir.join(format!("{key}.docx")));
    let _ = std::fs::remove_file(dir.join(format!("{key}.meta")));
}

/// Deletes a specific recovery snapshot.
pub fn discard_recovery(r: &Recovery) {
    let _ = std::fs::remove_file(&r.file);
    let _ = std::fs::remove_file(&r.meta);
}

/// Looks for a recovery snapshot for `doc` that is newer than `doc` on disk (if any).
pub fn find_recovery(doc: Option<&Path>) -> Option<Recovery> {
    let dir = recovery_dir()?;
    let key = recovery_key(doc);
    let file = dir.join(format!("{key}.docx"));
    let meta = dir.join(format!("{key}.meta"));
    if !file.is_file() {
        return None;
    }
    let mut ms = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut original = doc.map(Path::to_path_buf);
    if let Ok(text) = std::fs::read_to_string(&meta) {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("ms=")
                && let Ok(parsed) = v.trim().parse::<u64>()
            {
                ms = parsed;
            } else if let Some(v) = line.strip_prefix("path=")
                && !v.trim().is_empty()
            {
                original = Some(PathBuf::from(v.trim()));
            }
        }
    }
    // If the file on disk was saved more recently than the recovery snapshot, drop the stale snapshot.
    if let Some(p) = doc
        && let Ok(mtime) = std::fs::metadata(p)
            .and_then(|m| m.modified())
            .and_then(|t| t.duration_since(UNIX_EPOCH).map_err(std::io::Error::other))
        && mtime.as_millis() as u64 >= ms
    {
        clear_recovery(Some(p));
        return None;
    }
    Some(Recovery { file, meta, original, ms })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_keeps_the_working_document_and_undo_history() {
        let mut s = crate::state::App::default();
        s.ed.type_text("unsaved");
        let original = s.ed.sel.clone();
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/compat/15-fields-styleref-pageref.docx");
        s.versions.push(Version { file, ms: 1, size: 0 });
        preview(&mut s, 0);
        step(&mut s, 1000);
        let p = s.version_preview.as_ref().unwrap();
        assert_eq!(p.page, 1);
        assert_eq!(p.page + 1, p.view.layout.pages.len());
        step(&mut s, -1000);
        assert_eq!(s.version_preview.take().unwrap().page, 0);
        assert_eq!(s.ed.sel, original);
        assert!(s.ed.is_dirty());
        assert!(s.ed.undo());
        assert!(s.ed.redo());
        s.ed.select_all();
        assert_eq!(s.ed.selected_text(), "unsaved");
    }

    #[test]
    fn ages() {
        let now = 10_000_000_000;
        assert_eq!(age(now - 5_000, now), "Just now");
        assert_eq!(age(now - 120_000, now), "2 minutes ago");
        assert_eq!(age(now - 3_600_000, now), "1 hour ago");
        assert_eq!(age(now - 100_000_000, now), "Yesterday");
        assert_eq!(age(now - 3 * 86_400_000, now), "3 days ago");
    }
}
