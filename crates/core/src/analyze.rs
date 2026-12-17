//! The whole pipeline from decoded text to charts: format detection, reading,
//! type inference and chart rules.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::infer::infer;
use crate::read::{
    DelimitedOptions, Delimiter, looks_like_ndjson, read_delimited, read_json, read_ndjson,
};
use crate::rules::{Omitted, Rejected, evaluate};
use crate::schema::Schema;
use crate::spec::ChartSpec;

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

/// Reads decoded text and lists the charts it supports.
///
/// Text whose first non-whitespace character is `[` or `{` is read as JSON
/// (or NDJSON, when it is one value per line); anything else as delimited text with the delimiter and header guessed.
/// `seed` drives sampling, so the same input and seed give the same charts.
pub fn analyze(text: &str, seed: u64) -> Result<Analysis> {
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
    let table = infer(&raw);
    drop(raw);
    let evaluation = evaluate(&table, seed);
    Ok(Analysis {
        format,
        schema: table.schema,
        specs: evaluation.specs,
        rejected: evaluation.rejected,
        omitted: evaluation.omitted,
    })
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
