//! Preferences and recent files, kept in `$XDG_CONFIG_HOME/quire/prefs` as `key=value` lines.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub show_ruler: bool,
    pub show_outline: bool,
    pub spellcheck: bool,
    /// Grammar suggestions (Harper), shown with blue underlines.
    pub grammar: bool,
    pub smart_quotes: bool,
    pub auto_lists: bool,
    pub auto_capitalize: bool,
    pub auto_substitute: bool,
    pub word_count_chip: bool,
    pub nonprinting: bool,
    pub show_comments: bool,
    pub dark_mode: bool,
    /// Dark mode draws the pages dark too (on screen only).
    pub dark_pages: bool,
    /// The name comments are made under.
    pub author: String,
    /// Automatic text substitutions `(replace, with)`.
    pub substitutions: Vec<(String, String)>,
    pub recent: Vec<PathBuf>,
    /// Custom colours picked, newest first.
    pub custom_colors: Vec<u32>,
    /// Fonts picked lately, newest first (the font menu's Recent).
    pub recent_fonts: Vec<String>,
}

pub fn default_substitutions() -> Vec<(String, String)> {
    [
        ("(c)", "©"),
        ("(r)", "®"),
        ("(tm)", "™"),
        ("-->", "→"),
        ("<--", "←"),
        ("<-->", "↔"),
        ("==>", "⇒"),
        ("<==", "⇐"),
        ("...", "…"),
        ("--", "—"),
        ("1/2", "½"),
        ("1/4", "¼"),
        ("3/4", "¾"),
        ("!=", "≠"),
        ("<=", "≤"),
        (">=", "≥"),
        ("+-", "±"),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_owned(), b.to_owned()))
    .collect()
}

/// The user's name: `QUIRE_AUTHOR`, else the account's full name, else the login.
fn default_author() -> String {
    if let Ok(a) = std::env::var("QUIRE_AUTHOR") {
        return a;
    }
    let user = std::env::var("USER").unwrap_or_default();
    if let Ok(pw) = std::fs::read_to_string("/etc/passwd") {
        for line in pw.lines() {
            let f: Vec<&str> = line.split(':').collect();
            if f.len() > 4 && f[0] == user {
                let full = f[4].split(',').next().unwrap_or("").trim();
                if !full.is_empty() {
                    return full.to_owned();
                }
            }
        }
    }
    if user.is_empty() { "Me".into() } else { user }
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            show_ruler: true,
            show_outline: true,
            spellcheck: true,
            grammar: true,
            smart_quotes: true,
            auto_lists: true,
            auto_capitalize: true,
            auto_substitute: true,
            word_count_chip: false,
            nonprinting: false,
            show_comments: true,
            dark_mode: false,
            dark_pages: false,
            author: default_author(),
            substitutions: default_substitutions(),
            recent: Vec::new(),
            custom_colors: Vec::new(),
            recent_fonts: Vec::new(),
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
        let mut custom_subs = false;
        let mut loaded_subs = Vec::new();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let on = v.trim() == "1";
            match k.trim() {
                "ruler" => p.show_ruler = on,
                "outline" => p.show_outline = on,
                "spellcheck" => p.spellcheck = on,
                "grammar" => p.grammar = on,
                "smart_quotes" => p.smart_quotes = on,
                "auto_lists" => p.auto_lists = on,
                "auto_capitalize" => p.auto_capitalize = on,
                "auto_substitute" => p.auto_substitute = on,
                "word_count" => p.word_count_chip = on,
                "nonprinting" => p.nonprinting = on,
                "comments" => p.show_comments = on,
                "dark_mode" => p.dark_mode = on,
                "dark_pages" => p.dark_pages = on,
                "author" if !v.trim().is_empty() => p.author = v.trim().to_owned(),
                "sub_custom" => custom_subs = on,
                "sub" => {
                    if let Some((a, b)) = v.split_once('\t')
                        && !a.is_empty()
                    {
                        custom_subs = true;
                        loaded_subs.push((a.to_owned(), b.to_owned()));
                    }
                }
                "recent" => p.recent.push(PathBuf::from(v)),
                "recent_font" if !v.trim().is_empty() => p.recent_fonts.push(v.trim().to_owned()),
                "custom_colors" => p.custom_colors = v.split(',').filter_map(|c| u32::from_str_radix(c.trim(), 16).ok()).collect(),
                _ => {}
            }
        }
        if custom_subs {
            p.substitutions = loaded_subs;
        }
        p
    }

    pub fn save(&self) {
        let Some(f) = file() else { return };
        let b = |v: bool| if v { "1" } else { "0" };
        let mut s = format!(
            "ruler={}\noutline={}\nspellcheck={}\nsmart_quotes={}\nauto_lists={}\nauto_capitalize={}\nauto_substitute={}\nword_count={}\nnonprinting={}\ncomments={}\ndark_mode={}\ndark_pages={}\ngrammar={}\nauthor={}\nsub_custom=1\n",
            b(self.show_ruler),
            b(self.show_outline),
            b(self.spellcheck),
            b(self.smart_quotes),
            b(self.auto_lists),
            b(self.auto_capitalize),
            b(self.auto_substitute),
            b(self.word_count_chip),
            b(self.nonprinting),
            b(self.show_comments),
            b(self.dark_mode),
            b(self.dark_pages),
            b(self.grammar),
            self.author.replace('\n', " ")
        );
        for (a, rep) in &self.substitutions {
            if !a.is_empty() && !a.contains(['\n', '\t']) && !rep.contains('\n') {
                s.push_str(&format!("sub={a}\t{rep}\n"));
            }
        }
        if !self.custom_colors.is_empty() {
            s.push_str(&format!("custom_colors={}\n", self.custom_colors.iter().map(|c| format!("{c:06X}")).collect::<Vec<_>>().join(",")));
        }
        for f in &self.recent_fonts {
            s.push_str(&format!("recent_font={f}\n"));
        }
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
