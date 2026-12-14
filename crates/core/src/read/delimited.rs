//! CSV / TSV and similar delimiter-separated text.

use serde::{Deserialize, Serialize};

use super::{MAX_COLUMNS, RawTable, column_names};
use crate::error::{Error, Result};
use crate::text::TextColumn;

/// Number of leading records used to guess the delimiter and the header.
const SNIFF_RECORDS: usize = 100;

/// Field delimiter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delimiter {
    /// `,`
    Comma,
    /// Tab character.
    Tab,
    /// `;`
    Semicolon,
    /// `|`
    Pipe,
}

impl Delimiter {
    /// Candidates in the order used to break ties when guessing.
    const CANDIDATES: [Delimiter; 4] = [
        Delimiter::Tab,
        Delimiter::Comma,
        Delimiter::Semicolon,
        Delimiter::Pipe,
    ];

    fn byte(self) -> u8 {
        match self {
            Delimiter::Comma => b',',
            Delimiter::Tab => b'\t',
            Delimiter::Semicolon => b';',
            Delimiter::Pipe => b'|',
        }
    }
}

/// Options for [`read_delimited`]. `None` means "guess from the data".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DelimitedOptions {
    /// Field delimiter.
    pub delimiter: Option<Delimiter>,
    /// Whether the first record holds the column names.
    pub has_header: Option<bool>,
}

/// Result of [`read_delimited`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delimited {
    /// Parsed cells.
    pub table: RawTable,
    /// Delimiter that was used (given or guessed).
    pub delimiter: Delimiter,
    /// Whether the first record was used as the header (given or guessed).
    pub has_header: bool,
}

/// Reads delimiter-separated text (CSV, TSV, ...) into a [`RawTable`].
///
/// - A leading byte order mark is ignored. Blank lines are skipped.
/// - Fields may be quoted with `"`; quoted fields may contain delimiters and
///   line breaks, and `""` stands for one quote.
/// - Records may have different numbers of fields. The table gets as many
///   columns as the longest record (or the header); absent fields are missing.
/// - Column names come from the header when there is one; see
///   [`RawTable::names`] for how blank and duplicate names are handled.
///
/// # Errors
///
/// - [`Error::EmptyInput`] if there are no records.
/// - [`Error::TooManyColumns`] or [`Error::TooManyCells`] if the input would
///   produce an unreasonably large table.
/// - [`Error::MalformedRecord`] if the CSV reader rejects a record.
pub fn read_delimited(input: &str, options: &DelimitedOptions) -> Result<Delimited> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let delimiter = options.delimiter.unwrap_or_else(|| guess_delimiter(input));
    let has_header = match options.has_header {
        Some(has_header) => has_header,
        None => guess_header(&sample(input, delimiter)),
    };

    // A dense table needs at least one input byte per cell (a delimiter or a
    // line break). Ragged records can create missing cells without input
    // bytes, so cap the total to keep memory proportional to the input. Each
    // cell costs about 9 bytes of bookkeeping, so the factor stays small; the
    // caller limits the input size itself.
    let cell_limit = input.len().saturating_mul(2).saturating_add(1024);

    let mut reader = reader(input, delimiter);
    let mut record = csv::StringRecord::new();
    let mut header: Option<csv::StringRecord> = None;
    let mut columns: Vec<TextColumn> = Vec::new();
    let mut rows = 0usize;
    let mut seen_record = false;
    loop {
        match reader.read_record(&mut record) {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) => {
                return Err(Error::MalformedRecord {
                    line: error.position().map_or(0, csv::Position::line),
                });
            }
        }
        seen_record = true;
        if has_header && header.is_none() {
            check_column_count(record.len())?;
            header = Some(record.clone());
            continue;
        }
        let width = columns.len().max(record.len());
        // Check before growing: widening backfills every earlier row.
        if rows.saturating_add(1).saturating_mul(width) > cell_limit {
            return Err(Error::TooManyCells { limit: cell_limit });
        }
        if record.len() > columns.len() {
            check_column_count(record.len())?;
            columns.resize_with(record.len(), || TextColumn::missing(rows));
        }
        for (index, column) in columns.iter_mut().enumerate() {
            column.push(record.get(index));
        }
        rows += 1;
    }
    if !seen_record {
        return Err(Error::EmptyInput);
    }

    let header_len = header.as_ref().map_or(0, csv::StringRecord::len);
    if header_len > columns.len() {
        if rows.saturating_mul(header_len) > cell_limit {
            return Err(Error::TooManyCells { limit: cell_limit });
        }
        columns.resize_with(header_len, || TextColumn::missing(rows));
    }
    let names = column_names(header.iter().flatten(), columns.len());

    Ok(Delimited {
        table: RawTable {
            names,
            columns,
            row_count: rows,
        },
        delimiter,
        has_header,
    })
}

fn check_column_count(count: usize) -> Result<()> {
    if count > MAX_COLUMNS {
        return Err(Error::TooManyColumns { limit: MAX_COLUMNS });
    }
    Ok(())
}

fn reader(input: &str, delimiter: Delimiter) -> csv::Reader<&[u8]> {
    csv::ReaderBuilder::new()
        .delimiter(delimiter.byte())
        .has_headers(false)
        .flexible(true)
        .from_reader(input.as_bytes())
}

/// Reads up to `SNIFF_RECORDS` records, stopping at the first error.
fn sample(input: &str, delimiter: Delimiter) -> Vec<csv::StringRecord> {
    reader(input, delimiter)
        .into_records()
        .take(SNIFF_RECORDS)
        .map_while(std::result::Result::ok)
        .collect()
}

/// Picks the delimiter that splits the leading records into the most
/// consistent number of fields (at least two). Falls back to comma, which
/// yields a single column for text without any candidate delimiter.
fn guess_delimiter(input: &str) -> Delimiter {
    let mut best: Option<(Delimiter, f64)> = None;
    for delimiter in Delimiter::CANDIDATES {
        let records = sample(input, delimiter);
        let Some((fields, frequency)) = mode(records.iter().map(csv::StringRecord::len)) else {
            continue;
        };
        if fields < 2 {
            continue;
        }
        #[allow(clippy::cast_precision_loss)] // at most SNIFF_RECORDS
        let consistency = frequency as f64 / records.len() as f64;
        if best.is_none_or(|(_, score)| consistency > score) {
            best = Some((delimiter, consistency));
        }
    }
    best.map_or(Delimiter::Comma, |(delimiter, _)| delimiter)
}

/// Most frequent value and its count; ties go to the larger value.
fn mode(values: impl Iterator<Item = usize>) -> Option<(usize, usize)> {
    let mut counts = std::collections::BTreeMap::new();
    for value in values {
        *counts.entry(value).or_insert(0usize) += 1;
    }
    counts
        .into_iter()
        .max_by_key(|&(value, count)| (count, value))
}

/// Guesses whether the first record is a header.
///
/// A column whose other values are all numeric votes "header" if its first
/// cell is text, and "no header" if its first cell is numeric. Without such
/// columns (all text), the first record is a header if its cells are all
/// non-empty, non-numeric and distinct.
fn guess_header(sample: &[csv::StringRecord]) -> bool {
    let Some((first, rest)) = sample.split_first() else {
        return false;
    };
    let mut votes = 0i32;
    let mut decided = false;
    for (index, head) in first.iter().map(str::trim).enumerate() {
        let mut values = rest
            .iter()
            .filter_map(|record| record.get(index))
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .peekable();
        if values.peek().is_none() || !values.all(looks_numeric) {
            continue;
        }
        decided = true;
        if looks_numeric(head) {
            votes -= 1;
        } else if !head.is_empty() {
            votes += 1;
        }
    }
    if decided {
        return votes > 0;
    }
    let mut seen = std::collections::HashSet::new();
    first
        .iter()
        .map(str::trim)
        .all(|head| !head.is_empty() && !looks_numeric(head) && seen.insert(head))
}

/// True for plain decimal numbers such as `12`, `-3.5`, `1e3` or `1,234`.
/// Words that `f64` parses (`inf`, `NaN`) do not count.
fn looks_numeric(text: &str) -> bool {
    let text = text.trim();
    if !text.bytes().any(|b| b.is_ascii_digit()) {
        return false;
    }
    if !text
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E' | b','))
    {
        return false;
    }
    text.replace(',', "").parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_detection() {
        for yes in ["0", "-1.5", "+2", "1e3", "1,234", " 7 "] {
            assert!(looks_numeric(yes), "{yes}");
        }
        for no in ["", "abc", "inf", "NaN", "1-2-3", "2024-01-01", "１２"] {
            assert!(!looks_numeric(no), "{no}");
        }
    }

    #[test]
    fn mode_prefers_higher_count_then_larger_value() {
        assert_eq!(mode([2, 3, 3, 2].into_iter()), Some((3, 2)));
        assert_eq!(mode([1, 1, 4].into_iter()), Some((1, 2)));
        assert_eq!(mode(std::iter::empty()), None);
    }
}
