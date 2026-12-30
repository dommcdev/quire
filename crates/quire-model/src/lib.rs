//! Quire's document model: a DOCX-shaped tree of paragraphs and tables with styles, lists and
//! sections, editing primitives over it, and an editing session with undo.

pub mod compare;
mod doc;
mod edit;
pub mod editor;
mod eq;
mod field;
pub mod fonts;
pub mod numbering;
mod pos;
pub mod props;
mod revisions;
mod sessions;
pub mod style;
mod symbol_ink;
pub mod symbols;
pub mod units;

pub use compare::compare_documents;
pub use doc::*;
pub use editor::{EditKind, Editor};
pub use field::{FieldEdge, FieldSpan};
pub use eq::{EqField, EqNode, EqOption};
pub use numbering::{Counter, ListKind, NumFormat, Numbering};
pub use pos::*;
pub use props::*;
pub use revisions::Change;
pub use sessions::Sessions;
pub use style::{CondKind, Style, StyleKind, StyleSheet, TableCond};

#[cfg(test)]
mod tests;
