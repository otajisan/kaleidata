//! Aggregation and sampling of a typed [`Table`] before charting.
//!
//! Charts never get every row of a large table: rules group rows by category
//! or time, or sample points, with the functions here. Results are already in
//! the [`Value`] form that [`ChartData`](crate::ChartData) uses. Nothing here
//! uses a global random number generator; sampling takes a seed.

use std::collections::HashMap;

use crate::date::{format_date, format_datetime};
use crate::rule::Unrepresentable;
use crate::spec::Aggregate;
use crate::table::{Column, Table, Value};

/// Rows grouped by one column, sorted by key.
#[derive(Debug, Clone, PartialEq)]
pub struct Grouped {
    /// One key per group, in ascending order (numbers numerically, dates
    /// chronologically, text by code point, `false` before `true`).
    pub keys: Vec<Value>,
    /// Aggregated value per group; `Null` if the group had no values.
    pub values: Vec<Value>,
    /// Rows left out because the key was missing.
    pub skipped: usize,
}

/// Rows grouped by two columns (for heatmaps), sorted by `x` then `y`.
#[derive(Debug, Clone, PartialEq)]
pub struct Grouped2 {
    /// Key of the first column per cell.
    pub x: Vec<Value>,
    /// Key of the second column per cell.
    pub y: Vec<Value>,
    /// Aggregated value per cell; only cells with at least one row appear.
    pub values: Vec<Value>,
    /// Rows left out because a key was missing.
    pub skipped: usize,
}

/// Groups rows by the `key` column and aggregates the `value` column.
///
/// `Count` counts rows and ignores `value` (pass `None`). The other
/// aggregates need a numeric `value` column and skip missing values.
///
/// # Errors
///
/// [`Unrepresentable::MissingColumn`] if a column does not exist,
/// [`Unrepresentable::NoValueColumn`] if `value` is needed but `None`, and
/// [`Unrepresentable::NotNumeric`] if it is not numeric.
pub fn group_by(
    table: &Table,
    key: usize,
    value: Option<usize>,
    aggregate: Aggregate,
) -> Result<Grouped, Unrepresentable> {
    let keys = column(table, key)?;
    let values = numeric_values(table, value, aggregate)?;
    let mut groups: HashMap<Key<'_>, Accumulator> = HashMap::new();
    let mut skipped = 0;
    for row in 0..keys.len() {
        let Some(group) = key_at(keys, row) else {
            skipped += 1;
            continue;
        };
        groups
            .entry(group)
            .or_default()
            .add(values.as_ref().map_or(Some(1.0), |v| v.get(row)));
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    let (keys, values) = groups
        .into_iter()
        .map(|(group, acc)| (group.to_value(), acc.finish(aggregate)))
        .unzip();
    Ok(Grouped {
        keys,
        values,
        skipped,
    })
}

/// Groups rows by the `x` and `y` columns and aggregates `value` per cell.
/// See [`group_by`] for `value`, `aggregate` and errors.
pub fn group_by2(
    table: &Table,
    x: usize,
    y: usize,
    value: Option<usize>,
    aggregate: Aggregate,
) -> Result<Grouped2, Unrepresentable> {
    let x_keys = column(table, x)?;
    let y_keys = column(table, y)?;
    let values = numeric_values(table, value, aggregate)?;
    let mut cells: HashMap<(Key<'_>, Key<'_>), Accumulator> = HashMap::new();
    let mut skipped = 0;
    for row in 0..x_keys.len() {
        let (Some(a), Some(b)) = (key_at(x_keys, row), key_at(y_keys, row)) else {
            skipped += 1;
            continue;
        };
        cells
            .entry((a, b))
            .or_default()
            .add(values.as_ref().map_or(Some(1.0), |v| v.get(row)));
    }
    let mut cells: Vec<_> = cells.into_iter().collect();
    cells.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Grouped2 {
        x: Vec::with_capacity(cells.len()),
        y: Vec::with_capacity(cells.len()),
        values: Vec::with_capacity(cells.len()),
        skipped,
    };
    for ((a, b), acc) in cells {
        out.x.push(a.to_value());
        out.y.push(b.to_value());
        out.values.push(acc.finish(aggregate));
    }
    Ok(out)
}

/// Picks up to `limit` row indices, uniformly at random among the rows where
/// every column in `required` is present, and returns them in ascending order.
/// The same `seed` always gives the same rows. If there are at most `limit`
/// such rows, all of them are returned.
///
/// # Errors
///
/// [`Unrepresentable::MissingColumn`] if a column does not exist.
pub fn sample_rows(
    table: &Table,
    required: &[usize],
    limit: usize,
    seed: u64,
) -> Result<Vec<usize>, Unrepresentable> {
    let columns = required
        .iter()
        .map(|&index| column(table, index))
        .collect::<Result<Vec<_>, _>>()?;
    let rows = table.columns.first().map_or(0, Column::len);
    let complete = (0..rows).filter(|&row| columns.iter().all(|c| is_present(c, row)));

    // Reservoir sampling (algorithm R): one pass, `limit` slots of memory.
    let mut rng = SplitMix64(seed);
    let mut reservoir = Vec::with_capacity(limit.min(rows));
    for (seen, row) in complete.enumerate() {
        if seen < limit {
            reservoir.push(row);
        } else {
            let slot = rng.below(seen as u64 + 1);
            if let Some(kept) = usize::try_from(slot)
                .ok()
                .and_then(|slot| reservoir.get_mut(slot))
            {
                *kept = row;
            }
        }
    }
    reservoir.sort_unstable();
    Ok(reservoir)
}

/// Value of a cell as chart data: numbers as numbers, dates as ISO 8601
/// text, missing as `Null`. Returns `Null` for rows out of range.
pub fn cell_value(column: &Column, row: usize) -> Value {
    match column {
        Column::Integer(v) => v
            .get(row)
            .copied()
            .flatten()
            .map_or(Value::Null, |n| Value::number(n as f64)),
        Column::Float(v) => v
            .get(row)
            .copied()
            .flatten()
            .map_or(Value::Null, Value::number),
        Column::Boolean(v) => v
            .get(row)
            .copied()
            .flatten()
            .map_or(Value::Null, Value::Bool),
        Column::Date(v) => v
            .get(row)
            .copied()
            .flatten()
            .and_then(format_date)
            .map_or(Value::Null, Value::Text),
        Column::DateTime(v) => v
            .get(row)
            .copied()
            .flatten()
            .and_then(format_datetime)
            .map_or(Value::Null, Value::Text),
        Column::Text(v) => v
            .get(row)
            .map_or(Value::Null, |t| Value::Text(t.to_owned())),
    }
}

fn column(table: &Table, index: usize) -> Result<&Column, Unrepresentable> {
    table
        .columns
        .get(index)
        .ok_or(Unrepresentable::MissingColumn { column: index })
}

fn is_present(column: &Column, row: usize) -> bool {
    match column {
        Column::Integer(v) => matches!(v.get(row), Some(Some(_))),
        Column::Float(v) => matches!(v.get(row), Some(Some(_))),
        Column::Boolean(v) => matches!(v.get(row), Some(Some(_))),
        Column::Date(v) => matches!(v.get(row), Some(Some(_))),
        Column::DateTime(v) => matches!(v.get(row), Some(Some(_))),
        Column::Text(v) => v.get(row).is_some(),
    }
}

/// Numeric view of the value column, or `None` for `Count`.
fn numeric_values<'a>(
    table: &'a Table,
    value: Option<usize>,
    aggregate: Aggregate,
) -> Result<Option<Numbers<'a>>, Unrepresentable> {
    if aggregate == Aggregate::Count {
        return Ok(None);
    }
    let index = value.ok_or(Unrepresentable::NoValueColumn)?;
    match column(table, index)? {
        Column::Integer(v) => Ok(Some(Numbers::Integer(v))),
        Column::Float(v) => Ok(Some(Numbers::Float(v))),
        _ => Err(Unrepresentable::NotNumeric { column: index }),
    }
}

enum Numbers<'a> {
    Integer(&'a [Option<i64>]),
    Float(&'a [Option<f64>]),
}

impl Numbers<'_> {
    fn get(&self, row: usize) -> Option<f64> {
        match self {
            Numbers::Integer(v) => v.get(row).copied().flatten().map(|n| n as f64),
            Numbers::Float(v) => v.get(row).copied().flatten(),
        }
    }
}

/// Running count / sum / min / max of a group.
#[derive(Default)]
struct Accumulator {
    rows: u64,
    count: u64,
    sum: f64,
    min: Option<f64>,
    max: Option<f64>,
}

impl Accumulator {
    fn add(&mut self, value: Option<f64>) {
        self.rows += 1;
        if let Some(value) = value {
            self.count += 1;
            self.sum += value;
            self.min = Some(self.min.map_or(value, |m| m.min(value)));
            self.max = Some(self.max.map_or(value, |m| m.max(value)));
        }
    }

    fn finish(&self, aggregate: Aggregate) -> Value {
        let result = match aggregate {
            Aggregate::Count => Some(self.rows as f64),
            Aggregate::Sum => (self.count > 0).then_some(self.sum),
            Aggregate::Mean => (self.count > 0).then(|| self.sum / self.count as f64),
            Aggregate::Min => self.min,
            Aggregate::Max => self.max,
        };
        result.map_or(Value::Null, Value::number)
    }
}

/// A group key borrowed from a column. Variants never mix within a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Key<'a> {
    Bool(bool),
    Integer(i64),
    /// Float bits mapped so that the integer order equals the numeric order.
    Float(u64),
    Date(i32),
    DateTime(i64),
    Text(&'a str),
}

impl Key<'_> {
    fn to_value(self) -> Value {
        match self {
            Key::Bool(b) => Value::Bool(b),
            Key::Integer(n) => Value::number(n as f64),
            Key::Float(bits) => Value::number(f64_from_ordered(bits)),
            Key::Date(d) => format_date(d).map_or(Value::Null, Value::Text),
            Key::DateTime(t) => format_datetime(t).map_or(Value::Null, Value::Text),
            Key::Text(t) => Value::Text(t.to_owned()),
        }
    }
}

fn key_at(column: &Column, row: usize) -> Option<Key<'_>> {
    match column {
        Column::Integer(v) => v.get(row).copied().flatten().map(Key::Integer),
        Column::Float(v) => v
            .get(row)
            .copied()
            .flatten()
            .map(|f| Key::Float(ordered_from_f64(f))),
        Column::Boolean(v) => v.get(row).copied().flatten().map(Key::Bool),
        Column::Date(v) => v.get(row).copied().flatten().map(Key::Date),
        Column::DateTime(v) => v.get(row).copied().flatten().map(Key::DateTime),
        Column::Text(v) => v.get(row).map(Key::Text),
    }
}

/// Maps a finite float to bits whose unsigned order is the numeric order
/// (and `-0.0` to the same bits as `0.0`).
fn ordered_from_f64(value: f64) -> u64 {
    let value = if value == 0.0 { 0.0 } else { value };
    let bits = value.to_bits();
    if bits >> 63 == 1 {
        !bits
    } else {
        bits | (1 << 63)
    }
}

fn f64_from_ordered(bits: u64) -> f64 {
    if bits >> 63 == 1 {
        f64::from_bits(bits & !(1 << 63))
    } else {
        f64::from_bits(!bits)
    }
}

/// Small, seedable pseudo-random generator (SplitMix64). Not cryptographic.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..bound` (Lemire's method without the rejection step; the
    /// bias is below 2^-32 for the bounds used here).
    fn below(&mut self, bound: u64) -> u64 {
        ((u128::from(self.next()) * u128::from(bound)) >> 64) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_order_is_numeric() {
        let values = [-1e300, -2.5, -0.0, 0.0, 1e-300, 3.0, 1e300];
        let mut keys: Vec<u64> = values.iter().map(|&v| ordered_from_f64(v)).collect();
        let sorted = keys.clone();
        keys.sort_unstable();
        assert_eq!(keys, sorted);
        assert_eq!(ordered_from_f64(-0.0), ordered_from_f64(0.0));
        for v in values {
            let back = f64_from_ordered(ordered_from_f64(v));
            assert!(back == v, "{v}");
        }
    }

    #[test]
    fn rng_is_deterministic_and_in_range() {
        let mut a = SplitMix64(7);
        let mut b = SplitMix64(7);
        for _ in 0..100 {
            let x = a.below(10);
            assert_eq!(x, b.below(10));
            assert!(x < 10);
        }
    }
}
