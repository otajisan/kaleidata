//! Schema: what is known about each column without looking at every value.
//!
//! Chart rules decide which charts are possible from the schema alone
//! (`ChartRule::candidates`), so it must carry everything those decisions need:
//! types, cardinality and missing ratio.

use serde::{Deserialize, Serialize};

/// Physical type inferred for a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DataType {
    /// Whole numbers.
    Integer,
    /// Floating-point numbers.
    Float,
    /// `true` / `false`.
    Boolean,
    /// Calendar dates without time.
    Date,
    /// Dates with time.
    DateTime,
    /// Anything else, kept as text.
    String,
}

/// How a column can be measured on a chart (Stevens' levels of measurement).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasureType {
    /// Numeric values where differences and ratios are meaningful.
    Quantitative,
    /// Points in time.
    Temporal,
    /// Categories with an inherent order.
    Ordinal,
    /// Categories without order.
    Nominal,
}

/// Summary of one column.
///
/// A column is identified by its position in `Schema::columns`. Rules and
/// reasons refer to columns by that index, never by name, so that names do not
/// leak into logs.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnProfile {
    /// Column name as found in the input. Only the UI displays it.
    pub name: String,
    /// Inferred physical type.
    pub data_type: DataType,
    /// Inferred level of measurement.
    pub measure: MeasureType,
    /// Number of distinct non-missing values (may be an estimate for large data).
    pub cardinality: u64,
    /// Share of missing values, from 0.0 to 1.0.
    pub missing_ratio: f64,
}

// Hand-written so that the column name (user data) never appears in debug output.
impl std::fmt::Debug for ColumnProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColumnProfile")
            .field("name", &"<redacted>")
            .field("data_type", &self.data_type)
            .field("measure", &self.measure)
            .field("cardinality", &self.cardinality)
            .field("missing_ratio", &self.missing_ratio)
            .finish()
    }
}

/// Summary of a whole table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Schema {
    /// Number of rows.
    pub row_count: u64,
    /// One profile per column; the position is the column index.
    pub columns: Vec<ColumnProfile>,
}

impl Schema {
    /// Returns the profile of the column at `index`.
    pub fn column(&self, index: usize) -> Option<&ColumnProfile> {
        self.columns.get(index)
    }
}
