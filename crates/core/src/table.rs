//! In-memory table, stored by column.
//!
//! Columns are stored by type without Apache Arrow (ADR-0005).

use serde::{Deserialize, Serialize};

use crate::schema::Schema;
use crate::text::TextColumn;

/// A single cell value.
///
/// JSON has no NaN or infinity, so build numbers with [`Value::number`], which
/// turns them into `Null`. Integers beyond ±2^53 cannot be represented exactly
/// as `Number` and must be passed as `Text` (ADR-0004).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    /// Missing value.
    Null,
    /// Boolean.
    Bool(bool),
    /// Finite number.
    Number(f64),
    /// Text, including dates in ISO 8601.
    Text(String),
}

impl Value {
    /// Returns `Number(n)` for finite `n`, and `Null` for NaN or infinity.
    pub fn number(n: f64) -> Self {
        if n.is_finite() {
            Value::Number(n)
        } else {
            Value::Null
        }
    }
}

// The Debug impls below are hand-written so that user data never appears in
// debug output, panic messages or logs (ADR-0001).

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Null => f.write_str("Null"),
            Value::Bool(_) => f.write_str("Bool(<redacted>)"),
            Value::Number(_) => f.write_str("Number(<redacted>)"),
            Value::Text(_) => f.write_str("Text(<redacted>)"),
        }
    }
}

/// Values of one column. Missing values are `None`.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub enum Column {
    /// Integers.
    Integer(Vec<Option<i64>>),
    /// Floating-point numbers.
    Float(Vec<Option<f64>>),
    /// Booleans.
    Boolean(Vec<Option<bool>>),
    /// Calendar dates, as days since 1970-01-01.
    Date(Vec<Option<i32>>),
    /// Dates with time, as milliseconds since 1970-01-01T00:00:00 (UTC when
    /// the input had an offset, otherwise the local time as written).
    DateTime(Vec<Option<i64>>),
    /// Text, stored contiguously (ADR-0005).
    Text(TextColumn),
}

impl Column {
    /// Number of values, including missing ones.
    pub fn len(&self) -> usize {
        match self {
            Column::Integer(v) => v.len(),
            Column::Float(v) => v.len(),
            Column::Boolean(v) => v.len(),
            Column::Date(v) => v.len(),
            Column::DateTime(v) => v.len(),
            Column::Text(v) => v.len(),
        }
    }

    /// Returns true if the column has no values.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl std::fmt::Debug for Column {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self {
            Column::Integer(_) => "Integer",
            Column::Float(_) => "Float",
            Column::Boolean(_) => "Boolean",
            Column::Date(_) => "Date",
            Column::DateTime(_) => "DateTime",
            Column::Text(_) => "Text",
        };
        write!(f, "{kind}(<{} values redacted>)", self.len())
    }
}

/// A parsed table together with its schema.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Summary of the columns.
    pub schema: Schema,
    /// Column values, in the same order as `schema.columns`.
    pub columns: Vec<Column>,
}
