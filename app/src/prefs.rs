//! Preferences and recent files, kept in `$XDG_CONFIG_HOME/quire/prefs` as `key=value` lines.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub show_ruler: bool,
    pub show_outline: bool,
    pub spellcheck: bool,
    pub smart_quotes: bool,
    pub auto_lists: bool,
    pub word_count_chip: bool,
    pub nonprinting: bool,
    pub recent: Vec<PathBuf>,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            show_ruler: true,
            show_outline: true,
            spellcheck: true,
            smart_quotes: true,
            auto_lists: true,
            word_count_chip: false,
            nonprinting: false,
            recent: Vec::new(),
        }
    }
}

fn file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("quire").join("prefs"))
}

impl Prefs {
    pub fn load() -> Prefs {
        let mut p = Prefs::default();
        let Some(text) = file().and_then(|f| std::fs::read_to_string(f).ok()) else {
            return p;
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let on = v.trim() == "1";
            match k.trim() {
                "ruler" => p.show_ruler = on,
                "outline" => p.show_outline = on,
                "spellcheck" => p.spellcheck = on,
                "smart_quotes" => p.smart_quotes = on,
                "auto_lists" => p.auto_lists = on,
                "word_count" => p.word_count_chip = on,
                "nonprinting" => p.nonprinting = on,
                "recent" => p.recent.push(PathBuf::from(v)),
                _ => {}
            }
        }
        p
    }

    pub fn save(&self) {
        let Some(f) = file() else { return };
        let b = |v: bool| if v { "1" } else { "0" };
        let mut s = format!(
            "ruler={}\noutline={}\nspellcheck={}\nsmart_quotes={}\nauto_lists={}\nword_count={}\nnonprinting={}\n",
            b(self.show_ruler),
            b(self.show_outline),
            b(self.spellcheck),
            b(self.smart_quotes),
            b(self.auto_lists),
            b(self.word_count_chip),
            b(self.nonprinting)
        );
        for r in &self.recent {
            s.push_str(&format!("recent={}\n", r.display()));
        }
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, s);
    }

    /// Moves `path` to the front of the recent list (at most ten).
    pub fn add_recent(&mut self, path: &std::path::Path) {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.recent.retain(|p| *p != path);
        self.recent.insert(0, path);
        self.recent.truncate(10);
    }
}
