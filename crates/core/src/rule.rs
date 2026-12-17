//! Chart rules: when a kind of chart is representable, and how to build it.
//!
//! Each kind of chart has one rule. Conditions (required column types and
//! counts, cardinality and missing-ratio limits) live in the rule, not scattered
//! elsewhere. Ranking candidates is a separate scoring step (ADR-0004).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rules::Conditions;
use crate::schema::Schema;
use crate::spec::{Aggregate, Channel, ChartKind, ChartSpec};
use crate::table::Table;

/// Assignment of columns (by index) to channels for one candidate chart.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Binding {
    /// Column index for each channel.
    pub channels: BTreeMap<Channel, usize>,
    /// How to aggregate the values. `None` lets the rule decide (ADR-0009);
    /// candidates never set it, only a person editing a chart (ADR-0020).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aggregate: Option<Aggregate>,
}

/// The candidate bindings of a rule (ADR-0016).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Candidates {
    /// Bindings to build, passing ones first; at most
    /// `MAX_CANDIDATES_PER_KIND` passing and as many failing ones.
    pub bindings: Vec<Binding>,
    /// Bindings left out by that cap and never built, counted up to
    /// `MAX_OMITTED_COUNT`.
    pub omitted: u64,
    /// True if listing stopped early (the count reached `MAX_OMITTED_COUNT`
    /// or the work reached `MAX_LISTING_STEPS`), so that more bindings may
    /// have been left out than `omitted` says. Also true when exactly
    /// `MAX_OMITTED_COUNT` were left out: the count cannot tell.
    pub at_least: bool,
}

/// Why a candidate could not be turned into a chart.
///
/// Reasons are shown in the debug list in the UI. They refer to columns by
/// index and never contain user data (ADR-0001).
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Unrepresentable {
    /// The binding refers to a column that does not exist.
    #[error("column {column} does not exist")]
    MissingColumn {
        /// Column index.
        column: usize,
    },
    /// A column has more distinct values than the chart can show.
    #[error("column {column} has {actual} distinct values (limit {limit})")]
    TooManyCategories {
        /// Column index.
        column: usize,
        /// Maximum allowed.
        limit: u64,
        /// Actual number.
        actual: u64,
    },
    /// A column has too many missing values.
    #[error("column {column} is {actual:.2} missing (limit {limit:.2})")]
    TooManyMissing {
        /// Column index.
        column: usize,
        /// Maximum allowed ratio.
        limit: f64,
        /// Actual ratio.
        actual: f64,
    },
    /// A column that must be numeric is not.
    #[error("column {column} is not numeric")]
    NotNumeric {
        /// Column index.
        column: usize,
    },
    /// The aggregate needs a value column but none was given.
    #[error("aggregate needs a value column")]
    NoValueColumn,
    /// A channel the chart needs has no column.
    #[error("channel {channel:?} has no column")]
    UnboundChannel {
        /// The channel.
        channel: Channel,
    },
    /// A column has the wrong level of measurement for its channel.
    #[error("column {column} has the wrong measure for its channel")]
    WrongMeasure {
        /// Column index.
        column: usize,
    },
    /// A column has fewer distinct values than the chart needs.
    #[error("column {column} has {actual} distinct values (need at least {min})")]
    TooFewCategories {
        /// Column index.
        column: usize,
        /// Minimum required.
        min: u64,
        /// Actual number.
        actual: u64,
    },
    /// The column has a negative value where only sizes make sense (a pie
    /// slice, a bubble), or every pie slice would be zero.
    #[error("column {column} has negative values or only zero totals")]
    NotPositive {
        /// Column index of the values (or of the categories for counts).
        column: usize,
    },
    /// Summing the column means nothing (a price, a rate, an average...), so
    /// it cannot be split into parts of a whole (ADR-0009).
    #[error("column {column} cannot be summed")]
    NotAdditive {
        /// Column index.
        column: usize,
    },
    /// Two channels use the same column (ADR-0020).
    #[error("column {column} is used twice")]
    SameColumn {
        /// Column index.
        column: usize,
    },
    /// The kind of chart has no such channel, at least not together with the
    /// other bound ones (ADR-0020).
    #[error("the chart has no {channel:?} channel")]
    UnsupportedChannel {
        /// The channel.
        channel: Channel,
    },
    /// The kind of chart cannot aggregate its values this way (ADR-0020).
    #[error("the chart cannot use the {aggregate:?} aggregate")]
    UnsupportedAggregate {
        /// The aggregate.
        aggregate: Aggregate,
    },
    /// The built chart broke a `ChartSpec` invariant (for example, a sum
    /// overflowed to infinity).
    #[error("the chart data is invalid")]
    InvalidSpec,
    /// There are not enough rows to draw the chart.
    #[error("{actual} rows (need at least {min})")]
    NotEnoughRows {
        /// Minimum required.
        min: u64,
        /// Actual number.
        actual: u64,
    },
}

/// Rule for one kind of chart.
pub trait ChartRule {
    /// Kind of chart this rule produces.
    fn kind(&self) -> ChartKind;

    /// What the rule needs from the schema, and what a binding may hold.
    fn conditions(&self) -> &'static Conditions;

    /// Lists every column assignment that could be representable, judging from
    /// the schema only (types, cardinality, missing ratio), and counts the ones
    /// left out by the cap (ADR-0016).
    fn candidates(&self, schema: &Schema) -> Candidates {
        self.conditions().candidates(schema)
    }

    /// Builds the chart from the actual data, or explains why it cannot.
    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable>;
}
