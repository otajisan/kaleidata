//! Reading input text into a [`RawTable`]: text cells, before type inference.
//!
//! Decoding bytes into text (character encodings) happens before this step.
//! Every reader returns the same [`RawTable`], so type inference does not
//! depend on the input format.

mod delimited;
mod header;
mod json;

pub use delimited::{Delimited, DelimitedOptions, Delimiter, read_delimited};
pub(crate) use json::looks_like_ndjson;
pub use json::{MAX_JSON_PATH, read_json, read_ndjson};

use std::collections::{HashMap, HashSet};

use crate::error::{Error, Result};
use crate::text::TextColumn;

/// Maximum number of columns accepted from any input.
pub const MAX_COLUMNS: usize = 16_384;

/// Cell limit for small inputs (about 36 MB of bookkeeping); see `Builder`.
pub const MIN_CELL_LIMIT: usize = 4_000_000;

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

    /// Names, columns and row count, so that inference can free each column
    /// as soon as it is typed.
    pub(crate) fn into_parts(self) -> (Vec<String>, Vec<TextColumn>, usize) {
        (self.names, self.columns, self.row_count)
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

/// Fails if `count` columns exceed [`MAX_COLUMNS`].
fn check_column_count(count: usize) -> Result<()> {
    if count > MAX_COLUMNS {
        return Err(Error::TooManyColumns { limit: MAX_COLUMNS });
    }
    Ok(())
}

/// Builds a [`RawTable`] row by row, widening it when a row has more cells.
///
/// A dense table needs at least one input byte per cell (a delimiter, a line
/// break or JSON punctuation). Ragged rows and sparse JSON objects can create
/// missing cells without input bytes, so the total is capped to keep memory
/// proportional to the input: twice the input length, but at least
/// [`MIN_CELL_LIMIT`] so that sparse but small data still reads. Each cell
/// costs about 9 bytes of bookkeeping; the caller limits the input size itself.
struct Builder {
    columns: Vec<TextColumn>,
    rows: usize,
    cell_limit: usize,
}

impl Builder {
    fn new(input_len: usize) -> Self {
        Self {
            columns: Vec::new(),
            rows: 0,
            cell_limit: input_len.saturating_mul(2).max(MIN_CELL_LIMIT),
        }
    }

    /// Widens the table to `width` columns, backfilling earlier rows as missing.
    fn widen(&mut self, width: usize) -> Result<()> {
        if width <= self.columns.len() {
            return Ok(());
        }
        check_column_count(width)?;
        // Check before growing: widening backfills every earlier row.
        if self.rows.saturating_mul(width) > self.cell_limit {
            return Err(Error::TooManyCells {
                limit: self.cell_limit,
            });
        }
        let rows = self.rows;
        self.columns
            .resize_with(width, || TextColumn::missing(rows));
        Ok(())
    }

    /// Appends a row of `len` cells; `cell(i)` returns cell `i` (`None` = missing).
    fn push_row<'a>(&mut self, len: usize, cell: impl Fn(usize) -> Option<&'a str>) -> Result<()> {
        let width = self.columns.len().max(len);
        if self.rows.saturating_add(1).saturating_mul(width) > self.cell_limit {
            return Err(Error::TooManyCells {
                limit: self.cell_limit,
            });
        }
        self.widen(width)?;
        for (index, column) in self.columns.iter_mut().enumerate() {
            column.push(if index < len { cell(index) } else { None });
        }
        self.rows += 1;
        Ok(())
    }

    /// Drops the columns whose entry in `kept` is false.
    fn retain_columns(&mut self, kept: &[bool]) {
        let mut kept = kept.iter();
        self.columns
            .retain(|_| kept.next().copied().unwrap_or(true));
    }

    /// Finishes the table with at least `min_width` columns, named from `header`.
    fn finish<'a>(
        mut self,
        header: impl IntoIterator<Item = &'a str>,
        min_width: usize,
    ) -> Result<RawTable> {
        self.widen(min_width)?;
        let names = column_names(header, self.columns.len());
        Ok(RawTable {
            names,
            columns: self.columns,
            row_count: self.rows,
        })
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
