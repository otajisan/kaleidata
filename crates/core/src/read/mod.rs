//! Reading input text into a [`RawTable`]: text cells, before type inference.
//!
//! Decoding bytes into text (character encodings) happens before this step.

mod delimited;

pub use delimited::{Delimited, DelimitedOptions, Delimiter, read_delimited};

use std::collections::{HashMap, HashSet};

use crate::text::TextColumn;

/// Maximum number of columns accepted from any input.
pub const MAX_COLUMNS: usize = 16_384;

/// A table of text cells with column names, before type inference.
#[derive(Clone, PartialEq, Eq)]
pub struct RawTable {
    names: Vec<String>,
    columns: Vec<TextColumn>,
    row_count: usize,
}

impl RawTable {
    /// Column names. Always unique and non-empty; untrusted text for display only.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Columns, in the same order as [`RawTable::names`].
    pub fn columns(&self) -> &[TextColumn] {
        &self.columns
    }

    /// Number of data rows (the header row is not counted).
    pub fn row_count(&self) -> usize {
        self.row_count
    }
}

// Hand-written so that column names never appear in debug output (ADR-0001).
impl std::fmt::Debug for RawTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RawTable(<{} columns x {} rows redacted>)",
            self.columns.len(),
            self.row_count
        )
    }
}

/// Builds unique, non-empty column names for `count` columns.
///
/// Header cells are trimmed. Missing or blank names become `column_<n>`
/// (1-based position). Duplicates get a `_2`, `_3`, ... suffix.
fn column_names<'a>(header: impl IntoIterator<Item = &'a str>, count: usize) -> Vec<String> {
    let mut header = header.into_iter();
    let mut seen = HashSet::with_capacity(count);
    // Next suffix to try per base name, so that many duplicates stay linear.
    let mut next_suffix: HashMap<String, usize> = HashMap::new();
    let mut names = Vec::with_capacity(count);
    for position in 1..=count {
        let base = match header.next().map(str::trim) {
            Some(name) if !name.is_empty() => name.to_owned(),
            _ => format!("column_{position}"),
        };
        let mut name = base.clone();
        if seen.contains(&name) {
            let suffix = next_suffix.entry(base.clone()).or_insert(2);
            loop {
                name = format!("{base}_{suffix}");
                *suffix += 1;
                if !seen.contains(&name) {
                    break;
                }
            }
        }
        seen.insert(name.clone());
        names.push(name);
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_unique_and_filled() {
        let names = column_names([" a ", "", "a", "a_2", "b"], 6);
        assert_eq!(
            names,
            vec!["a", "column_2", "a_2", "a_2_2", "b", "column_6"]
        );
    }

    #[test]
    fn many_duplicates_are_numbered_in_order() {
        let names = column_names(std::iter::repeat_n("a", 5), 5);
        assert_eq!(names, vec!["a", "a_2", "a_3", "a_4", "a_5"]);
    }

    #[test]
    fn generated_names_do_not_collide_with_header() {
        let names = column_names(["column_2", ""], 2);
        assert_eq!(names, vec!["column_2", "column_2_2"]);
    }
}
