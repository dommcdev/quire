//! The editing sessions Word notes on runs, paragraphs and table rows (`w:rsid…`). Nobody sees them,
//! but Word joins neighbouring runs of the same formatting only if theirs agree, and where runs meet,
//! text prints a little differently (`docs/research/word-text.md`, "Operations").

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

/// `w:rsidR`, `w:rsidRPr` and `w:rsidDel`; then a paragraph's `w:rsidRDefault` or a row's `w:rsidTr`;
/// then a paragraph's `w:rsidP`. 0 is none.
type Ids = [u32; 5];

const DEFAULT: usize = 3;

/// The sessions of one run, paragraph or row, as a number in a table all documents share: a file has
/// few different ones. A run's `w:rsidR` is 0 if it's the paragraph's `w:rsidRDefault`, as those are
/// the same to Word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sessions(u32);

#[derive(Default)]
struct Table {
    ids: Vec<Ids>,
    numbers: HashMap<Ids, u32>,
}

fn table() -> MutexGuard<'static, Table> {
    static TABLE: LazyLock<Mutex<Table>> = LazyLock::new(Mutex::default);
    TABLE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sessions {
    pub fn new(ids: [u32; 5]) -> Self {
        if ids == [0; 5] {
            return Self(0);
        }
        let mut t = table();
        let next = t.ids.len() as u32 + 1;
        let n = *t.numbers.entry(ids).or_insert(next);
        if n == next {
            t.ids.push(ids);
        }
        Self(n)
    }

    /// Those of a run in a paragraph with these.
    pub fn of_run([added, formatted, deleted]: [u32; 3], paragraph: Sessions) -> Self {
        let added = if added == paragraph.ids()[DEFAULT] { 0 } else { added };
        Self::new([added, formatted, deleted, 0, 0])
    }

    pub fn ids(self) -> [u32; 5] {
        if self.0 == 0 { [0; 5] } else { table().ids[self.0 as usize - 1] }
    }

    /// Those of a run that moves from one paragraph to another.
    pub(crate) fn moved(self, from: Sessions, to: Sessions) -> Self {
        let (old, new) = if from == to { (0, 0) } else { (from.ids()[DEFAULT], to.ids()[DEFAULT]) };
        if old == new {
            return self;
        }
        let [added, formatted, deleted, ..] = self.ids();
        Self::of_run([if added == 0 { old } else { added }, formatted, deleted], to)
    }
}

