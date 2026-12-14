//! CSV / TSV and similar delimiter-separated text.

use serde::{Deserialize, Serialize};

use super::header::guess_header;
use super::{Builder, RawTable, check_column_count};
use crate::error::{Error, Result};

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
        None => {
            let sample = sample(input, delimiter);
            let rows: Vec<Vec<Option<&str>>> = sample
                .iter()
                .map(|record| record.iter().map(Some).collect())
                .collect();
            guess_header(&rows)
        }
    };

    let mut reader = reader(input, delimiter);
    let mut record = csv::StringRecord::new();
    let mut header: Option<csv::StringRecord> = None;
    let mut builder = Builder::new(input.len());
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
        builder.push_row(record.len(), |index| record.get(index))?;
    }
    if !seen_record {
        return Err(Error::EmptyInput);
    }

    let header_len = header.as_ref().map_or(0, csv::StringRecord::len);
    let table = builder.finish(header.iter().flatten(), header_len)?;

    Ok(Delimited {
        table,
        delimiter,
        has_header,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_prefers_higher_count_then_larger_value() {
        assert_eq!(mode([2, 3, 3, 2].into_iter()), Some((3, 2)));
        assert_eq!(mode([1, 1, 4].into_iter()), Some((1, 2)));
        assert_eq!(mode(std::iter::empty()), None);
    }
}
