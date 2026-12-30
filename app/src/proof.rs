//! Proofing: spelling (Hunspell dictionaries through Rune, with US English bundled) and grammar
//! (Harper, on a worker thread).
//!
//! Neither ever blocks a frame: dictionaries load on a background thread at startup (marks
//! appear once they're in), and paragraphs go to the grammar worker, their results cached by
//! text and drawn when they come back.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;

use quire_model::Paragraph;

use crate::agent::Wake;

/// SCOWL's US English (Kevin Atkinson et al.; see assets/spell/README_en_US.txt), gzipped.
const EN_US_AFF: &[u8] = include_bytes!("../../assets/spell/en_US.aff.gz");
const EN_US_DIC: &[u8] = include_bytes!("../../assets/spell/en_US.dic.gz");
/// Bump when the bundled dictionary changes, so installs replace their unpacked copy.
const DICT_VERSION: &str = "scowl-2020.12.07";

static SPELL_READY: AtomicBool = AtomicBool::new(false);

fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("quire"))
}

fn config_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("quire"))
}

fn gunzip(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(b).read_to_end(&mut out).ok()?;
    Some(out)
}

/// Before Rune starts (it reads `DICPATH` when it first checks a word): unpack the bundled
/// dictionary into Quire's data folder once, and search there before the system's folders.
/// Costs one `stat` on later launches.
pub fn install_bundled_dictionary() {
    if !cfg!(target_os = "linux") {
        return; // Windows and macOS use the system's own checker.
    }
    let Some(dir) = data_dir().map(|d| d.join("hunspell")) else { return };
    let stamp = dir.join(".version");
    if std::fs::read_to_string(&stamp).ok().as_deref() != Some(DICT_VERSION) {
        let ok = (|| {
            std::fs::create_dir_all(&dir).ok()?;
            std::fs::write(dir.join("en_US.aff"), gunzip(EN_US_AFF)?).ok()?;
            std::fs::write(dir.join("en_US.dic"), gunzip(EN_US_DIC)?).ok()?;
            std::fs::write(&stamp, DICT_VERSION).ok()
        })();
        if ok.is_none() {
            return;
        }
    }
    let mut path = dir.into_os_string();
    if let Some(old) = std::env::var_os("DICPATH").filter(|v| !v.is_empty()) {
        path.push(":");
        path.push(old);
    }
    // SAFETY: called first thing in `main`, before any other thread exists.
    unsafe { std::env::set_var("DICPATH", path) };
}

fn personal_dictionary() -> Option<PathBuf> {
    config_dir().map(|d| d.join("dictionary.txt"))
}

/// Loads the dictionaries (and the words added to them) on a worker thread, and starts the
/// grammar worker; `wake` redraws when they're ready.
pub fn start(wake: Wake) {
    let w = wake.clone();
    std::thread::Builder::new()
        .name("quire-spell".into())
        .spawn(move || {
            if let Some(words) = personal_dictionary().and_then(|p| std::fs::read_to_string(p).ok()) {
                for word in words.lines().map(str::trim).filter(|w| !w.is_empty()) {
                    rune::spell::learn(word);
                }
            }
            // The first check loads (parses) the active dictionaries.
            let _ = rune::spell::misspelled("warm up", None);
            SPELL_READY.store(true, Ordering::Release);
            w();
        })
        .ok();
    let (tx, rx) = mpsc::channel::<Job>();
    let (done_tx, done_rx) = mpsc::channel::<(u64, Vec<Issue>)>();
    if std::thread::Builder::new().name("quire-grammar".into()).spawn(move || grammar_worker(rx, done_tx, wake)).is_ok() {
        let _ = WORKER.set(Mutex::new(tx));
        let _ = DONE.set(Mutex::new(done_rx));
    }
}

/// Misspelled byte ranges in `text`, that of `p` as shown, once the dictionaries are in. A word ends
/// where a field does.
pub fn misspelled(text: &str, p: Option<&Paragraph>) -> Rc<[(usize, usize)]> {
    if !SPELL_READY.load(Ordering::Acquire) {
        return Rc::from([]);
    }
    let mut cuts: Vec<usize> = p.iter().flat_map(|p| &p.markers).filter(|m| m.is_field_edge()).map(|m| m.at as usize).collect();
    cuts.retain(|c| (1..text.len()).contains(c) && text.is_char_boundary(*c));
    if cuts.is_empty() {
        return rune::spell::misspelled(text, None);
    }
    cuts.push(text.len());
    cuts.sort_unstable();
    let mut from = 0;
    let mut out = Vec::new();
    for to in cuts {
        out.extend(rune::spell::misspelled(&text[from..to], None).iter().map(|(a, b)| (from + a, from + b)));
        from = to;
    }
    out.into()
}

pub fn spell_ready() -> bool {
    SPELL_READY.load(Ordering::Acquire)
}

/// Adds a word to the personal dictionary, now and for later sessions.
pub fn learn(word: &str) {
    let word = word.trim();
    if word.is_empty() || word.contains('\n') {
        return;
    }
    rune::spell::learn(word);
    if let Some(p) = personal_dictionary() {
        let mut words = std::fs::read_to_string(&p).unwrap_or_default();
        if !words.lines().any(|w| w.trim() == word) {
            if !words.is_empty() && !words.ends_with('\n') {
                words.push('\n');
            }
            words.push_str(word);
            words.push('\n');
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&p, words);
        }
    }
    GRAMMAR.with_borrow_mut(|g| g.cache.clear());
}

// ---- grammar ---------------------------------------------------------------------------------

/// A grammar problem in a paragraph: its byte range, what's wrong, and the replacements for the
/// range that would fix it (`""` removes it).
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub start: usize,
    pub end: usize,
    pub message: String,
    pub fixes: Vec<String>,
    pub kind: String,
}

enum Job {
    Check(u64, String),
    /// Check and answer on this channel (the spelling dialog, agents).
    Now(String, mpsc::Sender<Vec<Issue>>),
}

static WORKER: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
static DONE: OnceLock<Mutex<mpsc::Receiver<(u64, Vec<Issue>)>>> = OnceLock::new();

#[derive(Default)]
struct GrammarCache {
    cache: HashMap<u64, Rc<[Issue]>>,
    pending: HashSet<u64>,
}

thread_local! {
    static GRAMMAR: RefCell<GrammarCache> = RefCell::default();
}

const MAX_CACHED: usize = 8192;

fn key(text: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// Whether a paragraph's text is worth checking: some letters, and short enough.
fn checkable(text: &str) -> bool {
    text.len() < 20_000 && text.chars().filter(|c| c.is_alphabetic()).nth(1).is_some()
}

/// The paragraph's grammar issues if they're known; otherwise sends it to the worker (the
/// window redraws when they arrive) and says there are none yet.
pub fn grammar(text: &str) -> Rc<[Issue]> {
    if !checkable(text) {
        return Rc::from([]);
    }
    let k = key(text);
    GRAMMAR.with_borrow_mut(|g| {
        if let Some(found) = g.cache.get(&k) {
            return found.clone();
        }
        if g.pending.insert(k)
            && let Some(w) = WORKER.get()
        {
            let _ = w.lock().unwrap().send(Job::Check(k, text.to_owned()));
        }
        Rc::from([])
    })
}

/// The paragraph's grammar issues, waiting for the worker if needed (up to a few seconds).
pub fn grammar_now(text: &str) -> Rc<[Issue]> {
    if !checkable(text) {
        return Rc::from([]);
    }
    let k = key(text);
    if let Some(found) = GRAMMAR.with_borrow(|g| g.cache.get(&k).cloned()) {
        return found;
    }
    let Some(w) = WORKER.get() else { return Rc::from([]) };
    let (tx, rx) = mpsc::channel();
    let _ = w.lock().unwrap().send(Job::Now(text.to_owned(), tx));
    let found: Rc<[Issue]> = rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default().into();
    GRAMMAR.with_borrow_mut(|g| {
        g.cache.insert(k, found.clone());
    });
    found
}

/// Takes in finished checks (from `poll`); returns whether any arrived.
pub fn collect() -> bool {
    let Some(rx) = DONE.get() else { return false };
    let rx = rx.lock().unwrap();
    let mut any = false;
    GRAMMAR.with_borrow_mut(|g| {
        while let Ok((k, issues)) = rx.try_recv() {
            if g.cache.len() >= MAX_CACHED {
                g.cache.clear();
            }
            g.pending.remove(&k);
            g.cache.insert(k, issues.into());
            any = true;
        }
    });
    any
}

/// The dialect the system's locale names (US English otherwise).
fn dialect() -> harper_core::Dialect {
    use harper_core::Dialect;
    let lang = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty())).unwrap_or_default();
    match lang.get(..5) {
        Some("en_GB") | Some("en_IE") | Some("en_NZ") | Some("en_ZA") => Dialect::British,
        Some("en_AU") => Dialect::Australian,
        Some("en_CA") => Dialect::Canadian,
        Some("en_IN") => Dialect::Indian,
        _ => Dialect::American,
    }
}

fn grammar_worker(rx: mpsc::Receiver<Job>, done: mpsc::Sender<(u64, Vec<Issue>)>, wake: Wake) {
    use harper_core::linting::LintGroup;
    use harper_core::spell::FstDictionary;
    // Built on the first paragraph (about a quarter of a second), off the UI thread.
    let mut harper: Option<(std::sync::Arc<FstDictionary>, LintGroup)> = None;
    let mut check = |text: &str| -> Vec<Issue> {
        let (dict, lints) = harper.get_or_insert_with(|| {
            let dict = FstDictionary::curated();
            let lints = LintGroup::new_curated(dict.clone(), dialect());
            (dict, lints)
        });
        lint(text, dict.as_ref(), lints)
    };
    while let Ok(job) = rx.recv() {
        match job {
            Job::Check(k, text) => {
                let found = check(&text);
                if done.send((k, found)).is_err() {
                    break;
                }
                // Coalesce a burst (a document opening) into one redraw.
                if !matches!(rx.try_recv(), Ok(_)) {
                    wake();
                }
            }
            Job::Now(text, reply) => {
                let _ = reply.send(check(&text));
            }
        }
    }
}

/// Runs Harper on one paragraph. Spelling is Hunspell's job, so Harper's spelling rule is left
/// out; spans (in characters) become byte ranges of `text`.
fn lint(text: &str, dict: &harper_core::spell::FstDictionary, lints: &mut harper_core::linting::LintGroup) -> Vec<Issue> {
    use harper_core::linting::{LintKind, Linter, Suggestion};
    // Inline objects (U+FFFC) read as spaces: one character each, so spans still line up.
    let plain: String = text.chars().map(|c| if c == quire_model::OBJ { ' ' } else { c }).collect();
    let doc = harper_core::Document::new_plain_english(&plain, dict);
    let bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).chain([text.len()]).collect();
    let at = |c: usize| bytes.get(c).copied().unwrap_or(text.len());
    let mut out: Vec<Issue> = lints
        .lint(&doc)
        .into_iter()
        .filter(|l| l.lint_kind != LintKind::Spelling)
        .map(|l| {
            let (start, end) = (at(l.span.start), at(l.span.end));
            let flagged = &text[start..end];
            let mut fixes: Vec<String> = l
                .suggestions
                .iter()
                .map(|s| match s {
                    Suggestion::ReplaceWith(c) => c.iter().collect(),
                    Suggestion::InsertAfter(c) => format!("{flagged}{}", c.iter().collect::<String>()),
                    Suggestion::Remove => String::new(),
                })
                .collect();
            let mut seen = HashSet::new();
            fixes.retain(|f| seen.insert(f.clone()));
            Issue { start, end, message: l.message, fixes, kind: format!("{:?}", l.lint_kind) }
        })
        .filter(|i| i.end > i.start)
        .collect();
    out.sort_by_key(|i| (i.start, i.end));
    // Overlapping reports of one problem: keep the first.
    out.dedup_by(|b, a| b.start < a.end);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harper_finds_grammar_not_spelling() {
        let dict = harper_core::spell::FstDictionary::curated();
        let mut lints = harper_core::linting::LintGroup::new_curated(dict.clone(), harper_core::Dialect::American);
        let text = "I went to the the store and bought a apple, but recieve nothing.";
        let found = lint(text, &dict, &mut lints);
        assert!(found.iter().any(|i| &text[i.start..i.end] == "the the"), "{found:?}");
        assert!(found.iter().any(|i| &text[i.start..i.end] == "a" && i.fixes.iter().any(|f| f == "an")), "{found:?}");
        assert!(!found.iter().any(|i| &text[i.start..i.end] == "recieve"), "spelling is Hunspell's: {found:?}");
    }

    #[test]
    fn spans_are_bytes_with_objects_and_accents() {
        let dict = harper_core::spell::FstDictionary::curated();
        let mut lints = harper_core::linting::LintGroup::new_curated(dict.clone(), harper_core::Dialect::American);
        let text = format!("Café {} is is good.", quire_model::OBJ);
        let found = lint(&text, &dict, &mut lints);
        let rep = found.iter().find(|i| i.kind == "Repetition").expect("repetition");
        assert_eq!(&text[rep.start..rep.end], "is is");
    }

    #[test]
    fn bundled_dictionary_unpacks() {
        assert!(gunzip(EN_US_AFF).is_some_and(|a| a.starts_with(b"SET UTF-8") || !a.is_empty()));
        let dic = gunzip(EN_US_DIC).expect("dic");
        assert!(String::from_utf8_lossy(&dic).lines().count() > 40_000);
    }
}
