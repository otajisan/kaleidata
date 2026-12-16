//! `ChartSpec`: the library-independent definition of a chart (ADR-0004).
//!
//! The core stops here. Front ends translate a `ChartSpec` into the options of
//! a rendering library (ECharts, ADR-0003) through an adapter.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::schema::MeasureType;
use crate::table::Value;

/// Version of the `ChartSpec` format. Bump it on any incompatible change and
/// record the change in an ADR.
pub const SPEC_VERSION: u32 = 1;

/// Kind of chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ChartKind {
    /// Plain table.
    Table,
    /// Bar chart.
    Bar,
    /// Line chart.
    Line,
    /// Scatter plot.
    Scatter,
    /// Pie chart.
    Pie,
    /// Heatmap.
    Heatmap,
    /// Histogram: row counts per equal-width bin of one quantitative column
    /// (ADR-0010).
    Histogram,
    /// Box plot: quartiles, whiskers and outliers of a quantitative column per
    /// category (ADR-0011).
    Boxplot,
    /// Treemap: rectangles whose areas are the amounts per category, nested
    /// by a second category on `detail` (ADR-0015).
    Treemap,
}

/// Visual channel that a column is mapped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Channel {
    /// Horizontal position.
    X,
    /// End of a horizontal range that starts at `X` (histogram bins, ADR-0010).
    X2,
    /// Vertical position.
    Y,
    /// Color (series or intensity).
    Color,
    /// Mark size.
    Size,
    /// Angle (pie slices).
    Theta,
    /// Finer grouping within each `color` category (treemap levels, ADR-0015).
    Detail,
}

/// Aggregation or statistic applied to a field before plotting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Aggregate {
    /// Number of rows.
    Count,
    /// Sum of values.
    Sum,
    /// Arithmetic mean.
    Mean,
    /// Minimum.
    Min,
    /// Maximum.
    Max,
    /// First quartile (box plots, ADR-0011).
    Q1,
    /// Median (box plots, ADR-0011).
    Median,
    /// Third quartile (box plots, ADR-0011).
    Q3,
    /// Lower end of the whisker: the smallest value within 1.5 IQR below the
    /// first quartile (box plots, ADR-0011).
    LowerWhisker,
    /// Upper end of the whisker: the largest value within 1.5 IQR above the
    /// third quartile (box plots, ADR-0011).
    UpperWhisker,
    /// A value beyond the whiskers, one per row (box plots, ADR-0011).
    Outlier,
}

/// Time step that temporal values were grouped by (ADR-0009). Each value of
/// the field is then the start of its step: weeks start on Monday, months on
/// the 1st and years on January 1st.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TimeUnit {
    /// One minute.
    Minute,
    /// One hour.
    Hour,
    /// One day.
    Day,
    /// One week, Monday to Sunday.
    Week,
    /// One calendar month.
    Month,
    /// One calendar year.
    Year,
}

/// Mapping of one field of `data` to a channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Encoding {
    /// Channel the field drives.
    pub channel: Channel,
    /// Index into `ChartData::fields`.
    pub field: usize,
    /// How the field should be scaled.
    pub measure: MeasureType,
    /// Aggregation already applied by the core, if any (for axis labels).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aggregate: Option<Aggregate>,
    /// Time step the core grouped temporal values by, if any (for axis labels).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_unit: Option<TimeUnit>,
    /// True if the values of the series (split by the `color` channel) are
    /// stacked on each other rather than drawn side by side (ADR-0013). Only
    /// on the value encoding of a bar chart with series.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stack: bool,
}

/// Data to plot, already aggregated or sampled by the core. Stored by column.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartData {
    /// Field names, used for labels only. Untrusted text: render it as text,
    /// never as HTML.
    pub fields: Vec<String>,
    /// One vector per field; all have the same length (see `ChartSpec::validate`).
    pub columns: Vec<Vec<Value>>,
}

// Hand-written so that field names and values never appear in debug output.
impl std::fmt::Debug for ChartData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rows = self.columns.first().map_or(0, Vec::len);
        write!(
            f,
            "ChartData(<{} fields x {rows} rows redacted>)",
            self.fields.len()
        )
    }
}

/// A chart that can be drawn by any rendering library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartSpec {
    /// Format version; always `SPEC_VERSION` when produced by this crate.
    pub spec_version: u32,
    /// Kind of chart.
    pub kind: ChartKind,
    /// How fields map to channels.
    pub encodings: Vec<Encoding>,
    /// Data to plot.
    pub data: ChartData,
}

impl ChartSpec {
    /// Checks the invariants that the type system does not enforce. Call it on
    /// every spec that comes from outside this crate (WASM boundary, files).
    ///
    /// - `spec_version` equals `SPEC_VERSION`
    /// - `data.fields` and `data.columns` have the same number of entries
    /// - every column has the same length
    /// - every `encodings[].field` points into `data.fields`
    /// - every number is finite (build them with `Value::number`)
    ///
    /// It does not check duplicate channels or whether `measure` matches the
    /// data; adapters must not rely on those.
    pub fn validate(&self) -> Result<()> {
        if self.spec_version != SPEC_VERSION {
            return Err(Error::UnsupportedSpecVersion {
                version: self.spec_version,
            });
        }
        if self.data.fields.len() != self.data.columns.len() {
            return Err(Error::InvalidSpec {
                reason: "fields and columns differ in count",
            });
        }
        if let Some(first) = self.data.columns.first()
            && self.data.columns.iter().any(|c| c.len() != first.len())
        {
            return Err(Error::InvalidSpec {
                reason: "columns differ in length",
            });
        }
        if self
            .encodings
            .iter()
            .any(|e| e.field >= self.data.fields.len())
        {
            return Err(Error::InvalidSpec {
                reason: "encoding refers to a missing field",
            });
        }
        if self
            .data
            .columns
            .iter()
            .flatten()
            .any(|v| matches!(v, Value::Number(n) if !n.is_finite()))
        {
            return Err(Error::InvalidSpec {
                reason: "data contains a non-finite number",
            });
        }
        Ok(())
    }
}
