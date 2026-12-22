//! Core of kaleidata.
//!
//! This crate turns input bytes into chart definitions (`ChartSpec`). It never
//! performs I/O: it does not touch files, the network, clocks or global random
//! number generators. Callers (wasm, cli, server) own all of those.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod aggregate;
mod analyze;
pub mod boxplot;
mod date;
mod encoding;
mod error;
pub mod histogram;
pub mod infer;
pub mod limits;
pub mod rank;
pub mod read;
pub mod rule;
pub mod rules;
pub mod schema;
pub mod spec;
pub mod table;
pub mod text;

pub use aggregate::{
    Distributions, Grouped, Grouped2, cell_value, group_by, group_by_time, group_by2,
    group_by2_time, group_over_time, group_values, is_additive, line_time_unit, sample_rows,
    time_steps,
};
pub use analyze::{Analysis, InputFormat, analyze, analyze_table, read_raw, read_table};
pub use boxplot::{BoxStats, box_stats, quantile};
pub use encoding::{DetectedEncoding, TextEncoding, detect_encoding};
pub use error::{Error, Result};
pub use histogram::{Bins, histogram};
pub use infer::{TYPE_THRESHOLD, infer};
pub use rank::{rank, score};
pub use read::{
    Delimited, DelimitedOptions, Delimiter, RawTable, read_delimited, read_json, read_ndjson,
};
pub use rule::{Binding, Candidates, ChartRule, Unrepresentable};
pub use rules::{Evaluation, Omitted, Rejected, basic_rules, evaluate, rebuild};
pub use schema::{ColumnProfile, DataType, MeasureType, Schema};
pub use spec::{
    Aggregate, Channel, ChartData, ChartKind, ChartSpec, Encoding, SPEC_VERSION, TimeUnit,
};
pub use table::{Column, Table, Value};
pub use text::TextColumn;

/// Returns the version of `kaleidata-core`.
///
/// Front ends use this to confirm which core they are talking to.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matches_package_version() {
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
    }
}
