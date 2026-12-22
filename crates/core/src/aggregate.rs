//! Aggregation and sampling of a typed [`Table`] before charting.
//!
//! Charts never get every row of a large table: rules group rows by category
//! or time, or sample points, with the functions here. Results are already in
//! the [`Value`] form that [`ChartData`](crate::ChartData) uses. Nothing here
//! uses a global random number generator; sampling takes a seed.

use std::collections::HashMap;

use crate::date::{civil_from_days, days_from_civil, format_date, format_datetime};
use crate::rule::Unrepresentable;
use crate::spec::{Aggregate, TimeUnit};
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
    Ok(group_rows(
        keys.len(),
        &|row| key_at(keys, row),
        values.as_ref(),
        aggregate,
    ))
}

/// Values of a numeric column per group, each sorted ascending (for box
/// plots).
#[derive(Clone, PartialEq, Default)]
pub struct Distributions {
    /// One key per group, in the order of [`Grouped::keys`].
    pub keys: Vec<Value>,
    /// The finite values of every group, group after group, each group
    /// sorted ascending.
    pub values: Vec<f64>,
    /// End of each group in `values` (exclusive); the group starts where the
    /// previous one ends. Groups are never empty.
    pub ends: Vec<usize>,
}

// Values are user data; show the shape only.
impl Distributions {
    /// The sorted values of group `index`, or `None` past the last group.
    pub fn group(&self, index: usize) -> Option<&[f64]> {
        let end = *self.ends.get(index)?;
        let start = index
            .checked_sub(1)
            .map_or(0, |i| self.ends.get(i).copied().unwrap_or(0));
        self.values.get(start..end)
    }
}

impl std::fmt::Debug for Distributions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Distributions(<{} groups redacted>)", self.keys.len())
    }
}

/// Groups the values of the numeric `value` column by the `key` column and
/// sorts each group, leaving out rows whose key or value is missing.
///
/// Values are first placed group after group, so the sort then compares
/// plain integers within one group and never the keys: sorting every (key,
/// value) pair at once spent most of its time comparing keys.
///
/// # Errors
///
/// [`Unrepresentable::MissingColumn`] if a column does not exist and
/// [`Unrepresentable::NotNumeric`] if `value` is not numeric.
pub fn group_values(
    table: &Table,
    key: usize,
    value: usize,
) -> Result<Distributions, Unrepresentable> {
    let keys = column(table, key)?;
    let values = match column(table, value)? {
        Column::Integer(v) => Numbers::Integer(v),
        Column::Float(v) => Numbers::Float(v),
        _ => return Err(Unrepresentable::NotNumeric { column: value }),
    };
    // The group of every row (`usize::MAX` if the row is left out), with
    // groups numbered in the order their keys first appear.
    let mut ids: HashMap<Key<'_>, usize> = HashMap::new();
    let mut firsts: Vec<(Key<'_>, u64)> = Vec::new();
    let mut sizes: Vec<usize> = Vec::new();
    let mut row_groups = Vec::with_capacity(keys.len());
    for row in 0..keys.len() {
        let group = match (key_at(keys, row), values.get(row)) {
            (Some(k), Some(v)) if v.is_finite() => {
                let next = sizes.len();
                let id = *ids.entry(k).or_insert(next);
                if id == next {
                    sizes.push(0);
                    firsts.push((k, id as u64));
                }
                if let Some(size) = sizes.get_mut(id) {
                    *size += 1;
                }
                id
            }
            _ => usize::MAX,
        };
        row_groups.push(group);
    }
    drop(ids);

    // Groups in key order. Keys are distinct, so the group number never
    // decides the order.
    heap_sort(&mut firsts);
    let mut grouped = Distributions {
        keys: Vec::with_capacity(firsts.len()),
        values: Vec::new(),
        ends: Vec::with_capacity(firsts.len()),
    };
    let mut next_slot = vec![0; sizes.len()];
    let mut end = 0;
    for (k, id) in firsts {
        if let Some((slot, size)) = usize::try_from(id)
            .ok()
            .and_then(|id| next_slot.get_mut(id).zip(sizes.get(id)))
        {
            *slot = end;
            end += size;
        }
        grouped.keys.push(k.to_value());
        grouped.ends.push(end);
    }

    let mut bits = vec![0; end];
    for (row, &group) in row_groups.iter().enumerate() {
        if let (Some(slot), Some(v)) = (next_slot.get_mut(group), values.get(row)) {
            if let Some(b) = bits.get_mut(*slot) {
                *b = ordered_from_f64(v);
            }
            *slot += 1;
        }
    }
    drop(row_groups);
    let mut start = 0;
    for &end in &grouped.ends {
        if let Some(group) = bits.get_mut(start..end) {
            heap_sort(group);
        }
        start = end;
    }
    grouped.values = bits.into_iter().map(f64_from_ordered).collect();
    Ok(grouped)
}

/// Sorts in place with heapsort: O(n log n) without recursion or extra
/// memory, and much less WASM than the standard sorts for one more element
/// type (ADR-0011). Not stable, which equal pairs do not need.
fn heap_sort<T: Ord>(v: &mut [T]) {
    fn sift_down<T: Ord>(v: &mut [T], mut root: usize, end: usize) {
        loop {
            let mut child = 2 * root + 1;
            if child >= end {
                return;
            }
            if child + 1 < end && less(v, child, child + 1) {
                child += 1;
            }
            if !less(v, root, child) {
                return;
            }
            v.swap(root, child);
            root = child;
        }
    }
    // `cmp` rather than `<`: `Key` already has `cmp` in the WASM, not
    // `partial_cmp`.
    fn less<T: Ord>(v: &[T], a: usize, b: usize) -> bool {
        match (v.get(a), v.get(b)) {
            (Some(a), Some(b)) => a.cmp(b).is_lt(),
            _ => false,
        }
    }
    let len = v.len();
    for root in (0..len / 2).rev() {
        sift_down(v, root, len);
    }
    for end in (1..len).rev() {
        v.swap(0, end);
        sift_down(v, 0, end);
    }
}

/// Groups rows by the time step `unit` of the temporal `key` column and
/// aggregates the `value` column. Each key is the start of its step (ISO
/// 8601): a date for days and longer steps, a date-time for minutes and
/// hours. Rows with a missing time are skipped. See [`group_by`] for `value`
/// and `aggregate`.
///
/// # Errors
///
/// As [`group_by`], and [`Unrepresentable::WrongMeasure`] if `key` is not a
/// date or date-time column.
pub fn group_by_time(
    table: &Table,
    key: usize,
    unit: TimeUnit,
    value: Option<usize>,
    aggregate: Aggregate,
) -> Result<Grouped, Unrepresentable> {
    let keys = temporal(table, key)?;
    let values = numeric_values(table, value, aggregate)?;
    Ok(group_rows(
        keys.len(),
        &|row| step_at(keys, row, unit),
        values.as_ref(),
        aggregate,
    ))
}

/// Number of time steps of `unit` from the earliest to the latest value of
/// the temporal `key` column, both included; 0 if every value is missing.
/// This bounds the number of groups [`group_by_time`] returns.
///
/// # Errors
///
/// [`Unrepresentable::MissingColumn`] if the column does not exist and
/// [`Unrepresentable::WrongMeasure`] if it is not a date or date-time column.
pub fn time_steps(table: &Table, key: usize, unit: TimeUnit) -> Result<u64, Unrepresentable> {
    let keys = temporal(table, key)?;
    let mut range: Option<(Key<'_>, Key<'_>)> = None;
    for row in 0..keys.len() {
        if let Some(step) = step_at(keys, row, unit) {
            range = Some(range.map_or((step, step), |(lo, hi)| (lo.min(step), hi.max(step))));
        }
    }
    Ok(range.map_or(0, |(first, last)| steps_between(first, last, unit)))
}

/// Groups a line chart's rows over time (ADR-0009) by the step that
/// [`line_time_unit`] picks. Returns the step used, if any.
///
/// # Errors
///
/// As [`group_by_time`] and [`line_time_unit`].
pub fn group_over_time(
    table: &Table,
    key: usize,
    value: Option<usize>,
    aggregate: Aggregate,
    max_points: usize,
) -> Result<(Grouped, Option<TimeUnit>), Unrepresentable> {
    let unit = line_time_unit(table, key, max_points)?;
    let grouped = match unit {
        Some(unit) => group_by_time(table, key, unit, value, aggregate)?,
        None => group_by(table, key, value, aggregate)?,
    };
    Ok((grouped, unit))
}

/// The time step a line over the temporal `key` column is grouped by
/// (ADR-0009): `None` (each distinct time) if there are at most `max_points`
/// of them, otherwise the finest step that gives at most `max_points` steps
/// (minutes up to years for date-times, weeks up to years for dates).
///
/// # Errors
///
/// [`Unrepresentable::MissingColumn`] and [`Unrepresentable::WrongMeasure`]
/// as [`group_by_time`], [`Unrepresentable::TooManyCategories`] if even
/// years give more than `max_points` steps, and
/// [`Unrepresentable::TooFewCategories`] if that finest step gives a single
/// point. Without grouping, a single distinct time is accepted: the line
/// rules' conditions already ask for two.
pub fn line_time_unit(
    table: &Table,
    key: usize,
    max_points: usize,
) -> Result<Option<TimeUnit>, Unrepresentable> {
    let units: &[TimeUnit] = match temporal(table, key)? {
        Column::Date(_) => &[TimeUnit::Week, TimeUnit::Month, TimeUnit::Year],
        _ => &[
            TimeUnit::Minute,
            TimeUnit::Hour,
            TimeUnit::Day,
            TimeUnit::Week,
            TimeUnit::Month,
            TimeUnit::Year,
        ],
    };
    // The schema's cardinality is the exact number of distinct times.
    let distinct = table.schema.column(key).map_or(u64::MAX, |c| c.cardinality);
    if distinct <= max_points as u64 {
        return Ok(None);
    }
    let mut steps = 0;
    for &unit in units {
        steps = time_steps(table, key, unit)?;
        if steps <= max_points as u64 {
            // Coarser steps give no more points, so a line of one point is
            // not drawn at all.
            if steps < 2 {
                return Err(Unrepresentable::TooFewCategories {
                    column: key,
                    min: 2,
                    actual: steps,
                });
            }
            return Ok(Some(unit));
        }
    }
    Err(Unrepresentable::TooManyCategories {
        column: key,
        limit: max_points as u64,
        actual: steps,
    })
}

/// Whether summing the numeric column `index` gives a meaningful total
/// (ADR-0009). Prices, rates, averages, temperatures, ages and scores, told
/// by the column name, and ratios (every value between 0 and 1, some of them
/// fractional) are not; anything else is. A missing column is not either.
pub fn is_additive(table: &Table, index: usize) -> bool {
    let Some(profile) = table.schema.column(index) else {
        return false;
    };
    if named_like_an_average(&profile.name) {
        return false;
    }
    match table.columns.get(index) {
        Some(Column::Float(values)) => !is_ratio(values),
        Some(Column::Integer(_)) => true,
        _ => false,
    }
}

/// English words (matched whole, case-insensitively) that name quantities
/// whose sum means nothing.
const AVERAGE_WORDS: &[&str] = &[
    "price",
    "prices",
    "rate",
    "rates",
    "ratio",
    "ratios",
    "percent",
    "percentage",
    "pct",
    "avg",
    "avgs",
    "average",
    "averages",
    "mean",
    "means",
    "median",
    "medians",
    "score",
    "scores",
    "temperature",
    "temperatures",
    "temp",
    "temps",
    "age",
    "ages",
];

/// Text (matched anywhere in the name) with the same meaning, for names
/// without word boundaries such as Japanese ones.
const AVERAGE_TEXT: &[&str] = &[
    "%", "単価", "価格", "率", "割合", "平均", "気温", "温度", "年齢", "点数", "得点",
];

fn named_like_an_average(name: &str) -> bool {
    let bytes = name.as_bytes();
    if AVERAGE_TEXT
        .iter()
        .any(|text| bytes.windows(text.len()).any(|w| w == text.as_bytes()))
    {
        return true;
    }
    // ASCII words: split at anything that is not an ASCII letter or digit,
    // where a lower-case letter is followed by an upper-case one ("unitPrice"),
    // before the last capital of a run followed by a lower-case letter
    // ("USDPrice"), and between letters and digits ("price2024"). Plain loops
    // keep the WASM small.
    let mut start = 0;
    for end in 0..=bytes.len() {
        let boundary = match (
            end.checked_sub(1).and_then(|i| bytes.get(i)),
            bytes.get(end),
        ) {
            (_, None) => true,
            (_, Some(b)) if !b.is_ascii_alphanumeric() => true,
            (Some(a), Some(b)) => {
                let next_lower = bytes.get(end + 1).is_some_and(u8::is_ascii_lowercase);
                (a.is_ascii_lowercase() && b.is_ascii_uppercase())
                    || (a.is_ascii_uppercase() && b.is_ascii_uppercase() && next_lower)
                    || (a.is_ascii_alphabetic() && b.is_ascii_digit())
                    || (a.is_ascii_digit() && b.is_ascii_alphabetic())
            }
            (None, Some(_)) => false,
        };
        if !boundary {
            continue;
        }
        if let Some(word) = bytes.get(start..end)
            && AVERAGE_WORDS
                .iter()
                .any(|known| known.as_bytes().eq_ignore_ascii_case(word))
        {
            return true;
        }
        // A separator is not part of the next word; a case change is.
        start = match bytes.get(end) {
            Some(b) if !b.is_ascii_alphanumeric() => end + 1,
            _ => end,
        };
    }
    false
}

fn is_ratio(values: &[Option<f64>]) -> bool {
    let mut fractional = false;
    for value in values.iter().flatten() {
        if !(0.0..=1.0).contains(value) {
            return false;
        }
        fractional |= value.fract() != 0.0;
    }
    fractional
}

fn group_rows<'a>(
    rows: usize,
    // `dyn` keeps one copy of this function in the WASM for every key kind.
    key: &dyn Fn(usize) -> Option<Key<'a>>,
    values: Option<&Numbers<'_>>,
    aggregate: Aggregate,
) -> Grouped {
    let mut groups: HashMap<Key<'a>, Accumulator> = HashMap::new();
    let mut skipped = 0;
    for row in 0..rows {
        let Some(group) = key(row) else {
            skipped += 1;
            continue;
        };
        groups
            .entry(group)
            .or_default()
            .add(values.map_or(Some(1.0), |v| v.get(row)));
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    let (keys, values) = groups
        .into_iter()
        .map(|(group, acc)| (group.to_value(), acc.finish(aggregate)))
        .unzip();
    Grouped {
        keys,
        values,
        skipped,
    }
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
    group_by2_time(table, x, None, y, value, aggregate)
}

/// As [`group_by2`], but with the `x` column grouped by the time step `unit`
/// when it is given (as [`group_by_time`]; lines with series, ADR-0013).
///
/// # Errors
///
/// As [`group_by2`], and [`Unrepresentable::WrongMeasure`] if `unit` is
/// given and `x` is not a date or date-time column.
pub fn group_by2_time(
    table: &Table,
    x: usize,
    unit: Option<TimeUnit>,
    y: usize,
    value: Option<usize>,
    aggregate: Aggregate,
) -> Result<Grouped2, Unrepresentable> {
    let x_keys = match unit {
        Some(_) => temporal(table, x)?,
        None => column(table, x)?,
    };
    let y_keys = column(table, y)?;
    let values = numeric_values(table, value, aggregate)?;
    let x_key = |row| match unit {
        Some(unit) => step_at(x_keys, row, unit),
        None => key_at(x_keys, row),
    };
    let mut cells: HashMap<(Key<'_>, Key<'_>), Accumulator> = HashMap::new();
    let mut skipped = 0;
    for row in 0..x_keys.len() {
        let (Some(a), Some(b)) = (x_key(row), key_at(y_keys, row)) else {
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

fn temporal(table: &Table, index: usize) -> Result<&Column, Unrepresentable> {
    match column(table, index)? {
        c @ (Column::Date(_) | Column::DateTime(_)) => Ok(c),
        _ => Err(Unrepresentable::WrongMeasure { column: index }),
    }
}

const MILLIS_PER_MINUTE: i64 = 60_000;
const MILLIS_PER_HOUR: i64 = 3_600_000;
const MILLIS_PER_DAY: i64 = 86_400_000;

/// The step of `unit` that the time at `row` falls in, as the key of the
/// step's start. `None` if the time is missing or outside the years 0 to 9999
/// (the parser never produces those).
fn step_at(column: &Column, row: usize, unit: TimeUnit) -> Option<Key<'static>> {
    match column {
        Column::Date(v) => start_day(v.get(row).copied().flatten()?, unit).map(Key::Date),
        Column::DateTime(v) => {
            let millis = v.get(row).copied().flatten()?;
            match unit {
                TimeUnit::Minute => {
                    Some(Key::DateTime(millis - millis.rem_euclid(MILLIS_PER_MINUTE)))
                }
                TimeUnit::Hour => Some(Key::DateTime(millis - millis.rem_euclid(MILLIS_PER_HOUR))),
                TimeUnit::Day | TimeUnit::Week | TimeUnit::Month | TimeUnit::Year => {
                    let day = i32::try_from(millis.div_euclid(MILLIS_PER_DAY)).ok()?;
                    start_day(day, unit).map(Key::Date)
                }
            }
        }
        _ => None,
    }
}

/// First day of the step of `unit` (a day or longer) that contains `day`.
fn start_day(day: i32, unit: TimeUnit) -> Option<i32> {
    let (year, month, _) = civil_from_days(day);
    if !(0..=9_999).contains(&year) {
        return None;
    }
    let year = i32::try_from(year).ok()?;
    match unit {
        TimeUnit::Minute | TimeUnit::Hour | TimeUnit::Day => Some(day),
        // 1970-01-01 was a Thursday, three days after a Monday.
        TimeUnit::Week => day.checked_sub((i64::from(day) + 3).rem_euclid(7) as i32),
        TimeUnit::Month => Some(days_from_civil(year, month, 1)),
        TimeUnit::Year => Some(days_from_civil(year, 1, 1)),
    }
}

/// Steps from `first` to `last` (keys from [`step_at`] with `unit`), both
/// included.
fn steps_between(first: Key<'_>, last: Key<'_>, unit: TimeUnit) -> u64 {
    let between = match (first, last) {
        (Key::DateTime(a), Key::DateTime(b)) => {
            let step = if unit == TimeUnit::Minute {
                MILLIS_PER_MINUTE
            } else {
                MILLIS_PER_HOUR
            };
            b.saturating_sub(a) / step
        }
        (Key::Date(a), Key::Date(b)) => {
            let days = i64::from(b) - i64::from(a);
            match unit {
                TimeUnit::Week => days / 7,
                TimeUnit::Month | TimeUnit::Year => {
                    let (ya, ma, _) = civil_from_days(a);
                    let (yb, mb, _) = civil_from_days(b);
                    // Years are within 0 to 9999 here (see `start_day`).
                    if unit == TimeUnit::Year {
                        yb - ya
                    } else {
                        (yb - ya) * 12 + i64::from(mb) - i64::from(ma)
                    }
                }
                TimeUnit::Minute | TimeUnit::Hour | TimeUnit::Day => days,
            }
        }
        _ => 0,
    };
    u64::try_from(between).map_or(0, |n| n.saturating_add(1))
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
            // Box plot statistics need every value; see `group_values`.
            _ => None,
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
