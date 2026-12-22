//! Type inference: turns a [`RawTable`] of text cells into a typed [`Table`]
//! and its [`Schema`].

mod parse;

use std::collections::HashSet;
use std::hash::Hash;

use crate::read::RawTable;
use crate::schema::{ColumnProfile, DataType, MeasureType, Schema};
use crate::table::{Column, Table};
use crate::text::TextColumn;

use parse::{is_missing, parse_bool, parse_date, parse_datetime, parse_float, parse_integer};

/// Share of non-missing cells that must fit a type for the column to get it.
/// Cells that do not fit become missing values. Below this share the column
/// stays text.
pub const TYPE_THRESHOLD: f64 = 0.95;

/// Infers the type of every column and builds the typed table.
///
/// Cells are trimmed first. Missing-value markers (empty, `NA`, `N/A`,
/// `null`, `None`, `NaN`, `-`) are missing in every type. Then the first type
/// in this order that fits at least [`TYPE_THRESHOLD`] of the remaining cells
/// wins:
///
/// 1. Boolean: `true` / `false` (any case)
/// 2. Integer: whole numbers within ±2^53, optionally with thousands
///    separators; no leading zeros (`007` stays text, it is usually a code)
/// 3. Float: decimal numbers, including integers and exponents
/// 4. Date: `YYYY-MM-DD` or `YYYY/MM/DD`
/// 5. DateTime: a date and a time (`2024-01-03T10:00`, `2024/1/3 10:00:00+09:00`);
///    a column of dates mixed with date-times is a DateTime column
/// 6. String: everything else
///
/// The level of measurement follows the type: numbers are quantitative,
/// dates temporal, booleans and text nominal. Ordinal columns are not
/// inferred yet.
///
/// Runs in time linear in the number of cells. Takes the raw table so that
/// each text column is freed as soon as it is typed, or kept as it is when
/// it stays text unchanged.
pub fn infer(raw: RawTable) -> Table {
    let (names, raw_columns, rows) = raw.into_parts();
    let mut profiles = Vec::with_capacity(names.len());
    let mut columns = Vec::with_capacity(names.len());
    for (name, cells) in names.into_iter().zip(raw_columns) {
        let (profile, column) = infer_column(name, cells, rows);
        profiles.push(profile);
        columns.push(column);
    }
    Table {
        schema: Schema {
            row_count: rows as u64,
            columns: profiles,
        },
        columns,
    }
}

fn infer_column(name: String, cells: TextColumn, rows: usize) -> (ColumnProfile, Column) {
    let present = || {
        cells
            .iter()
            .flatten()
            .map(str::trim)
            .filter(|cell| !is_missing(cell))
    };
    let total = present().count();
    let fits = |parse: &dyn Fn(&str) -> bool| {
        let count = present().filter(|cell| parse(cell)).count();
        total > 0 && count as f64 >= TYPE_THRESHOLD * total as f64
    };
    let data_type = if total == 0 {
        DataType::String
    } else if fits(&|c| parse_bool(c).is_some()) {
        DataType::Boolean
    } else if fits(&|c| parse_integer(c).is_some()) {
        DataType::Integer
    } else if fits(&|c| parse_float(c).is_some()) {
        DataType::Float
    } else if fits(&|c| parse_datetime(c).is_some() || parse_date(c).is_some()) {
        // Any date-time among the dates makes the whole column date-times, so
        // that no time is dropped.
        if present().any(|c| parse_datetime(c).is_some()) {
            DataType::DateTime
        } else {
            DataType::Date
        }
    } else {
        DataType::String
    };

    let cell = |index: usize| {
        cells
            .get(index)
            .map(str::trim)
            .filter(|cell| !is_missing(cell))
    };
    let (column, cardinality, present_count) = match data_type {
        DataType::Boolean => typed(rows, cell, parse_bool, Column::Boolean),
        DataType::Integer => typed(rows, cell, parse_integer, Column::Integer),
        DataType::Float => typed(
            rows,
            cell,
            // -0.0 and 0.0 count as one value.
            |c| parse_float(c).map(|v| if v == 0.0 { 0.0 } else { v }),
            Column::Float,
        ),
        DataType::Date => typed(rows, cell, parse_date, Column::Date),
        DataType::DateTime => typed(
            rows,
            cell,
            |c| parse_datetime(c).or_else(|| parse_date(c).map(|d| i64::from(d) * 86_400_000)),
            Column::DateTime,
        ),
        _ => {
            // Keep the cells as they are when no cell is trimmed or becomes
            // missing: the copy would be the same column.
            let unchanged = cells.len() == rows && (0..rows).all(|i| cells.get(i) == cell(i));
            let column = if unchanged {
                cells
            } else {
                (0..rows).map(cell).collect()
            };
            let distinct = column.iter().flatten().collect::<HashSet<&str>>().len();
            let present = column.iter().flatten().count();
            (Column::Text(column), distinct, present)
        }
    };

    let measure = match data_type {
        DataType::Integer | DataType::Float => MeasureType::Quantitative,
        DataType::Date | DataType::DateTime => MeasureType::Temporal,
        _ => MeasureType::Nominal,
    };
    let missing_ratio = if rows == 0 {
        0.0
    } else {
        (rows - present_count) as f64 / rows as f64
    };
    let profile = ColumnProfile {
        name,
        data_type,
        measure,
        cardinality: cardinality as u64,
        missing_ratio,
    };
    (profile, column)
}

/// Parses every cell with `parse`; cells that do not fit become missing.
/// Returns the column, the number of distinct values and of present values.
fn typed<'a, T: Copy + HashKey>(
    rows: usize,
    cell: impl Fn(usize) -> Option<&'a str>,
    parse: impl Fn(&str) -> Option<T>,
    wrap: impl FnOnce(Vec<Option<T>>) -> Column,
) -> (Column, usize, usize) {
    let values: Vec<Option<T>> = (0..rows).map(|i| cell(i).and_then(&parse)).collect();
    let distinct: HashSet<T::Key> = values.iter().flatten().map(|v| v.key()).collect();
    let present = values.iter().flatten().count();
    (wrap(values), distinct.len(), present)
}

/// A hashable key for counting distinct values (floats hash by their bits).
trait HashKey {
    type Key: Eq + Hash;
    fn key(&self) -> Self::Key;
}

impl HashKey for bool {
    type Key = bool;
    fn key(&self) -> bool {
        *self
    }
}

impl HashKey for i32 {
    type Key = i32;
    fn key(&self) -> i32 {
        *self
    }
}

impl HashKey for i64 {
    type Key = i64;
    fn key(&self) -> i64 {
        *self
    }
}

impl HashKey for f64 {
    type Key = u64;
    fn key(&self) -> u64 {
        self.to_bits()
    }
}
