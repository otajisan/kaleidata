//! The whole pipeline from decoded text to charts: format detection, reading,
//! type inference and chart rules.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::infer::infer;
use crate::read::{
    DelimitedOptions, Delimiter, RawTable, looks_like_ndjson, read_delimited, read_json,
    read_ndjson,
};
use crate::rule::Binding;
use crate::rules::{Omitted, Rejected, evaluate};
use crate::schema::Schema;
use crate::spec::ChartSpec;
use crate::table::Table;

/// Format the input was read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InputFormat {
    /// JSON (an array of objects, arrays or scalars, or an object).
    Json,
    /// JSON Lines: one JSON value per line (ADR-0017).
    Ndjson,
    /// CSV, TSV and similar.
    Delimited {
        /// Delimiter that was used.
        delimiter: Delimiter,
        /// Whether the first record was the header.
        has_header: bool,
    },
}

/// Everything the gallery needs about one input.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    /// Format the input was read as.
    pub format: InputFormat,
    /// Inferred schema. Holds column names: show them, never log them.
    pub schema: Schema,
    /// Charts that can be drawn, in gallery order; each passed `validate`.
    pub specs: Vec<ChartSpec>,
    /// The binding each spec was built from, in the order of `specs`. Pass an
    /// edited one to `rebuild` (ADR-0020).
    pub bindings: Vec<Binding>,
    /// Candidates that could not be drawn, with index-only reasons.
    pub rejected: Vec<Rejected>,
    /// Kinds with candidates left out by the cap and never tried (ADR-0016).
    pub omitted: Vec<Omitted>,
}

// Hand-written: the schema and specs hold user data.
impl std::fmt::Debug for Analysis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Analysis")
            .field("format", &self.format)
            .field("columns", &self.schema.columns.len())
            .field("rows", &self.schema.row_count)
            .field("specs", &self.specs.len())
            .field("rejected", &self.rejected)
            .field("omitted", &self.omitted)
            .finish()
    }
}

/// Reads decoded text into a typed table: [`read_raw`], then [`infer`].
pub fn read_table(text: &str) -> Result<(Table, InputFormat)> {
    let (raw, format) = read_raw(text)?;
    Ok((infer(raw), format))
}

/// Reads decoded text into a table of text cells, before type inference.
/// The table owns its cells, so the caller can free `text` before calling
/// [`infer`].
///
/// Text whose first non-whitespace character is `[` or `{` is read as JSON
/// (or NDJSON, when it is one value per line); anything else as delimited
/// text with the delimiter and header guessed.
pub fn read_raw(text: &str) -> Result<(RawTable, InputFormat)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // In delimited text a leading tab or space can be an empty first cell, so
    // only whole blank lines are dropped before reading.
    let start = text.trim_start();
    if start.is_empty() {
        return Err(Error::EmptyInput);
    }
    let (raw, format) = if start.starts_with(['[', '{']) {
        match read_json(start) {
            Ok(raw) => (raw, InputFormat::Json),
            // Several values in a row are not one JSON text.
            Err(Error::InvalidJson { .. }) if looks_like_ndjson(start) => {
                (read_ndjson(start)?, InputFormat::Ndjson)
            }
            Err(error) => return Err(error),
        }
    } else {
        // Drop whole lines of whitespace before the first record, but keep
        // the whitespace on the first record's own line.
        let leading = &text[..text.len() - start.len()];
        let body = leading.rfind('\n').map_or(text, |nl| &text[nl + 1..]);
        let read = read_delimited(
            body,
            &DelimitedOptions {
                delimiter: None,
                has_header: None,
            },
        )?;
        let format = InputFormat::Delimited {
            delimiter: read.delimiter,
            has_header: read.has_header,
        };
        (read.table, format)
    };
    Ok((raw, format))
}

/// Lists the charts a table supports. `seed` drives sampling, so the same
/// table and seed give the same charts.
pub fn analyze_table(table: &Table, format: InputFormat, seed: u64) -> Analysis {
    let evaluation = evaluate(table, seed);
    Analysis {
        format,
        schema: table.schema.clone(),
        specs: evaluation.specs,
        bindings: evaluation.bindings,
        rejected: evaluation.rejected,
        omitted: evaluation.omitted,
    }
}

/// Reads decoded text and lists the charts it supports: `read_table`, then
/// `analyze_table`.
pub fn analyze(text: &str, seed: u64) -> Result<Analysis> {
    let (table, format) = read_table(text)?;
    Ok(analyze_table(&table, format, seed))
}

impl Error {
    /// Stable, data-free name of the error kind, for the UI.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::EmptyInput => "empty_input",
            Error::TooManyColumns { .. } => "too_many_columns",
            Error::TooManyCells { .. } => "too_many_cells",
            Error::MalformedRecord { .. } => "malformed_record",
            Error::InvalidJson { .. } => "invalid_json",
            Error::UnsupportedJson { .. } => "unsupported_json",
            Error::UnsupportedSpecVersion { .. } => "unsupported_spec_version",
            Error::InvalidSpec { .. } => "invalid_spec",
        }
    }
}
