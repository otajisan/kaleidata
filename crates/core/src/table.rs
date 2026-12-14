//! In-memory table, stored by column.
//!
//! This is a minimal representation for M0. Whether to switch to Apache Arrow
//! (`arrow-rs`) is decided in M1, after measuring the WASM size (ADR-0004).

use serde::{Deserialize, Serialize};

use crate::schema::Schema;

/// A single cell value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    /// Missing value.
    Null,
    /// Boolean.
    Bool(bool),
    /// Number.
    Number(f64),
    /// Text, including dates in ISO 8601.
    Text(String),
}

/// Values of one column. Missing values are `None`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Column {
    /// Integers.
    Integer(Vec<Option<i64>>),
    /// Floating-point numbers.
    Float(Vec<Option<f64>>),
    /// Booleans.
    Boolean(Vec<Option<bool>>),
    /// Text.
    Text(Vec<Option<String>>),
}

/// A parsed table together with its schema.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Summary of the columns.
    pub schema: Schema,
    /// Column values, in the same order as `schema.columns`.
    pub columns: Vec<Column>,
}
