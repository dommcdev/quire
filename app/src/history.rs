//! Version history: a copy of a document each time it's saved, kept in
//! `$XDG_DATA_HOME/quire/history/<hash of its path>/<unix ms>.<ext>`, the newest 50 per file.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP: usize = 50;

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
    out.sort_by(|a, b| b.ms.cmp(&a.ms));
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

#[cfg(test)]
mod tests {
    use super::*;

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
