//! The basic chart rules: table, bar, line, scatter, pie, heatmap,
//! histogram, box plot, bars and lines with series, bubble charts and
//! treemaps.
//!
//! Each rule declares its conditions in a `Conditions` constant and builds
//! its `ChartSpec` from aggregated or sampled data.

use super::conditions::{
    CATEGORICAL, ChannelCondition, Conditions, MAX_MISSING_RATIO, QUANTITATIVE, TEMPORAL,
};
use crate::aggregate::{
    cell_value, group_by, group_by2, group_by2_time, group_over_time, group_values, is_additive,
    line_time_unit, sample_rows,
};
use crate::boxplot::box_stats;
use crate::histogram::histogram;
use crate::limits::{
    MAX_BAR_CATEGORIES, MAX_BOXPLOT_CATEGORIES, MAX_BOXPLOT_OUTLIERS, MAX_BUBBLE_POINTS,
    MAX_HEATMAP_CATEGORIES, MAX_HISTOGRAM_BINS, MAX_LINE_POINTS, MAX_PIE_SLICES,
    MAX_SCATTER_POINTS, MAX_SERIES, MAX_SERIES_BAR_CATEGORIES, MAX_TABLE_COLUMNS, MAX_TABLE_ROWS,
    MAX_TREEMAP_CATEGORIES, MAX_TREEMAP_DETAILS, MIN_BOXPLOT_ROWS, MIN_HISTOGRAM_VALUES,
};
use crate::rule::{Binding, Candidates, ChartRule, Unrepresentable};
use crate::schema::{MeasureType, Schema};
use crate::spec::{Aggregate, Channel, ChartData, ChartKind, ChartSpec, Encoding, SPEC_VERSION};
use crate::table::{Column, Table, Value};

/// Aggregates of charts that show one value per group.
const ANY_AGGREGATE: &[Aggregate] = &[
    Aggregate::Count,
    Aggregate::Sum,
    Aggregate::Mean,
    Aggregate::Min,
    Aggregate::Max,
];
/// Aggregates of charts that show parts of a whole: they must add up.
const PARTS: &[Aggregate] = &[Aggregate::Count, Aggregate::Sum];

/// Field name used for row counts. A label only; it may equal a column name.
const COUNT_FIELD: &str = "count";

const fn channel(
    channel: Channel,
    measures: &'static [MeasureType],
    min_cardinality: u64,
    max_cardinality: u64,
    optional: bool,
) -> ChannelCondition {
    ChannelCondition {
        channel,
        measures,
        min_cardinality,
        max_cardinality,
        max_missing_ratio: MAX_MISSING_RATIO,
        optional,
    }
}

fn bound(binding: &Binding, channel: Channel) -> Result<usize, Unrepresentable> {
    binding
        .channels
        .get(&channel)
        .copied()
        .ok_or(Unrepresentable::UnboundChannel { channel })
}

fn name(table: &Table, column: usize) -> Result<String, Unrepresentable> {
    table
        .schema
        .column(column)
        .map(|profile| profile.name.clone())
        .ok_or(Unrepresentable::MissingColumn { column })
}

fn encoding(channel: Channel, field: usize, measure: MeasureType) -> Encoding {
    Encoding {
        channel,
        field,
        measure,
        aggregate: None,
        time_unit: None,
        stack: false,
    }
}

fn spec(
    kind: ChartKind,
    encodings: Vec<Encoding>,
    fields: Vec<String>,
    columns: Vec<Vec<Value>>,
) -> ChartSpec {
    ChartSpec {
        spec_version: SPEC_VERSION,
        kind,
        encodings,
        data: ChartData { fields, columns },
    }
}

/// The value column on `channel` and how it is aggregated. Without a choice
/// in the binding (ADR-0020): the sum if summing the column means something,
/// otherwise the mean; the row count without a value column (ADR-0009).
/// Counting rows needs no value column, so a count never returns one.
fn measured(
    table: &Table,
    binding: &Binding,
    channel: Channel,
) -> Result<(Option<usize>, Aggregate), Unrepresentable> {
    let value = binding.channels.get(&channel).copied();
    match (value, binding.aggregate) {
        (_, Some(Aggregate::Count)) | (None, None) => Ok((None, Aggregate::Count)),
        (None, Some(_)) => Err(Unrepresentable::NoValueColumn),
        (Some(_), Some(aggregate)) => Ok((value, aggregate)),
        (Some(column), None) if is_additive(table, column) => Ok((value, Aggregate::Sum)),
        (Some(_), None) => Ok((value, Aggregate::Mean)),
    }
}

/// As `measured`, for parts of a whole: a mean is not a part of anything.
fn measured_parts(
    table: &Table,
    binding: &Binding,
    channel: Channel,
) -> Result<(Option<usize>, Aggregate), Unrepresentable> {
    match measured(table, binding, channel)? {
        (Some(column), Aggregate::Mean) => Err(Unrepresentable::NotAdditive { column }),
        measured => Ok(measured),
    }
}

/// Grouped values per category, aggregated as `measured` says.
fn category_totals(
    table: &Table,
    category: usize,
    (value, aggregate): (Option<usize>, Aggregate),
) -> Result<(String, Vec<Value>, Vec<Value>), Unrepresentable> {
    let grouped = group_by(table, category, value, aggregate)?;
    let value_name = match value {
        Some(column) => name(table, column)?,
        None => COUNT_FIELD.to_owned(),
    };
    Ok((value_name, grouped.keys, grouped.values))
}

/// A table of the first rows and columns.
pub struct TableRule;

impl TableRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[],
        aggregates: &[],
        min_rows: 1,
        symmetric: false,
    };
}

impl ChartRule for TableRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Table
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn candidates(&self, schema: &Schema) -> Candidates {
        if schema.columns.is_empty() {
            return Candidates::default();
        }
        Self::CONDITIONS.candidates(schema)
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let rows = table
            .columns
            .first()
            .map_or(0, |c| c.len())
            .min(MAX_TABLE_ROWS);
        let fields = table
            .schema
            .columns
            .iter()
            .take(MAX_TABLE_COLUMNS)
            .map(|c| c.name.clone())
            .collect();
        let columns = table
            .columns
            .iter()
            .take(MAX_TABLE_COLUMNS)
            .map(|column| (0..rows).map(|row| cell_value(column, row)).collect())
            .collect();
        Ok(spec(ChartKind::Table, Vec::new(), fields, columns))
    }
}

/// Bars per category: the row count, or the sum or mean of a quantitative
/// column (ADR-0009).
pub struct BarRule;

impl BarRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::X, CATEGORICAL, 2, MAX_BAR_CATEGORIES, false),
            channel(Channel::Y, QUANTITATIVE, 1, u64::MAX, true),
        ],
        aggregates: ANY_AGGREGATE,
        min_rows: 2,
        symmetric: false,
    };
}

impl ChartRule for BarRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Bar
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let (y, aggregate) = measured(table, binding, Channel::Y)?;
        let (value_name, keys, values) = category_totals(table, x, (y, aggregate))?;
        let x_measure = table
            .schema
            .column(x)
            .map_or(MeasureType::Nominal, |c| c.measure);
        Ok(spec(
            ChartKind::Bar,
            vec![
                encoding(Channel::X, 0, x_measure),
                Encoding {
                    aggregate: Some(aggregate),
                    ..encoding(Channel::Y, 1, MeasureType::Quantitative)
                },
            ],
            vec![name(table, x)?, value_name],
            vec![keys, values],
        ))
    }
}

/// A line over time: the row count, or the sum or mean of a quantitative
/// column, per distinct time or, when there are too many, per time step
/// (ADR-0009).
pub struct LineRule;

impl LineRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::X, TEMPORAL, 2, u64::MAX, false),
            channel(Channel::Y, QUANTITATIVE, 1, u64::MAX, true),
        ],
        aggregates: ANY_AGGREGATE,
        min_rows: 2,
        symmetric: false,
    };
}

impl ChartRule for LineRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Line
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let (y, aggregate) = measured(table, binding, Channel::Y)?;
        let (grouped, time_unit) = group_over_time(table, x, y, aggregate, MAX_LINE_POINTS)?;
        let value_name = match y {
            Some(column) => name(table, column)?,
            None => COUNT_FIELD.to_owned(),
        };
        Ok(spec(
            ChartKind::Line,
            vec![
                Encoding {
                    time_unit,
                    ..encoding(Channel::X, 0, MeasureType::Temporal)
                },
                Encoding {
                    aggregate: Some(aggregate),
                    ..encoding(Channel::Y, 1, MeasureType::Quantitative)
                },
            ],
            vec![name(table, x)?, value_name],
            vec![grouped.keys, grouped.values],
        ))
    }
}

/// Points for two quantitative columns, sampled when there are many rows.
pub struct ScatterRule {
    /// Seed for sampling; the same seed gives the same points.
    pub seed: u64,
}

impl ScatterRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::X, QUANTITATIVE, 2, u64::MAX, false),
            channel(Channel::Y, QUANTITATIVE, 2, u64::MAX, false),
        ],
        aggregates: &[],
        min_rows: 3,
        symmetric: true,
    };
}

impl ChartRule for ScatterRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Scatter
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let y = bound(binding, Channel::Y)?;
        let rows = sample_rows(table, &[x, y], MAX_SCATTER_POINTS, self.seed)?;
        if rows.len() < 3 {
            return Err(Unrepresentable::NotEnoughRows {
                min: 3,
                actual: rows.len() as u64,
            });
        }
        let column = |index: usize| -> Result<Vec<Value>, Unrepresentable> {
            let column = table
                .columns
                .get(index)
                .ok_or(Unrepresentable::MissingColumn { column: index })?;
            Ok(rows.iter().map(|&row| cell_value(column, row)).collect())
        };
        Ok(spec(
            ChartKind::Scatter,
            vec![
                encoding(Channel::X, 0, MeasureType::Quantitative),
                encoding(Channel::Y, 1, MeasureType::Quantitative),
            ],
            vec![name(table, x)?, name(table, y)?],
            vec![column(x)?, column(y)?],
        ))
    }
}

/// Checks that aggregated `values` can be parts of a whole (pie slices,
/// treemap areas): none is negative and their total is positive and finite.
/// `column` is the one a `NotPositive` reason names.
fn parts_of_a_whole(values: &[Value], column: usize) -> Result<(), Unrepresentable> {
    let mut total = 0.0;
    for v in values {
        if let Value::Number(n) = v {
            if *n < 0.0 {
                return Err(Unrepresentable::NotPositive { column });
            }
            total += n;
        }
    }
    // Proportions need a finite total.
    if !total.is_finite() {
        return Err(Unrepresentable::InvalidSpec);
    }
    if total <= 0.0 {
        return Err(Unrepresentable::NotPositive { column });
    }
    Ok(())
}

/// Slices per category: the row count, or the sum of a non-negative column
/// whose sum means something (ADR-0009).
pub struct PieRule;

impl PieRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::Color, CATEGORICAL, 2, MAX_PIE_SLICES, false),
            channel(Channel::Theta, QUANTITATIVE, 1, u64::MAX, true),
        ],
        aggregates: PARTS,
        min_rows: 2,
        symmetric: false,
    };
}

impl ChartRule for PieRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Pie
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let category = bound(binding, Channel::Color)?;
        let (value, aggregate) = measured_parts(table, binding, Channel::Theta)?;
        let (value_name, keys, values) = category_totals(table, category, (value, aggregate))?;
        // A slice cannot be negative, and an all-zero pie shows nothing.
        parts_of_a_whole(&values, value.unwrap_or(category))?;
        let measure = table
            .schema
            .column(category)
            .map_or(MeasureType::Nominal, |c| c.measure);
        Ok(spec(
            ChartKind::Pie,
            vec![
                encoding(Channel::Color, 0, measure),
                Encoding {
                    aggregate: Some(aggregate),
                    ..encoding(Channel::Theta, 1, MeasureType::Quantitative)
                },
            ],
            vec![name(table, category)?, value_name],
            vec![keys, values],
        ))
    }
}

/// Row counts for every pair of categories of two columns.
pub struct HeatmapRule;

impl HeatmapRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::X, CATEGORICAL, 2, MAX_HEATMAP_CATEGORIES, false),
            channel(Channel::Y, CATEGORICAL, 2, MAX_HEATMAP_CATEGORIES, false),
        ],
        aggregates: &[],
        min_rows: 2,
        symmetric: true,
    };
}

impl ChartRule for HeatmapRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Heatmap
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let y = bound(binding, Channel::Y)?;
        let grouped = group_by2(table, x, y, None, Aggregate::Count)?;
        let measure = |column: usize| {
            table
                .schema
                .column(column)
                .map_or(MeasureType::Nominal, |c| c.measure)
        };
        Ok(spec(
            ChartKind::Heatmap,
            vec![
                encoding(Channel::X, 0, measure(x)),
                encoding(Channel::Y, 1, measure(y)),
                Encoding {
                    aggregate: Some(Aggregate::Count),
                    ..encoding(Channel::Color, 2, MeasureType::Quantitative)
                },
            ],
            vec![name(table, x)?, name(table, y)?, COUNT_FIELD.to_owned()],
            vec![grouped.x, grouped.y, grouped.values],
        ))
    }
}

/// Row counts per equal-width bin of one quantitative column (ADR-0010).
pub struct HistogramRule;

impl HistogramRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[channel(Channel::X, QUANTITATIVE, 2, u64::MAX, false)],
        aggregates: &[],
        min_rows: MIN_HISTOGRAM_VALUES,
        symmetric: false,
    };
}

impl ChartRule for HistogramRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Histogram
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let bins = histogram(table, x, MAX_HISTOGRAM_BINS)?;
        if bins.values < MIN_HISTOGRAM_VALUES {
            return Err(Unrepresentable::NotEnoughRows {
                min: MIN_HISTOGRAM_VALUES,
                actual: bins.values,
            });
        }
        let starts = bins.edges.iter().take(bins.counts.len());
        let ends = bins.edges.iter().skip(1);
        let name = name(table, x)?;
        Ok(spec(
            ChartKind::Histogram,
            vec![
                encoding(Channel::X, 0, MeasureType::Quantitative),
                encoding(Channel::X2, 1, MeasureType::Quantitative),
                Encoding {
                    aggregate: Some(Aggregate::Count),
                    ..encoding(Channel::Y, 2, MeasureType::Quantitative)
                },
            ],
            vec![name.clone(), name, COUNT_FIELD.to_owned()],
            vec![
                starts.map(|&e| Value::number(e)).collect(),
                ends.map(|&e| Value::number(e)).collect(),
                bins.counts
                    .iter()
                    .map(|&c| Value::number(c as f64))
                    .collect(),
            ],
        ))
    }
}

/// Quartiles, whiskers and outliers of a quantitative column per category
/// (ADR-0011).
pub struct BoxplotRule;

impl BoxplotRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::X, CATEGORICAL, 2, MAX_BOXPLOT_CATEGORIES, false),
            channel(Channel::Y, QUANTITATIVE, 2, u64::MAX, false),
        ],
        aggregates: &[],
        min_rows: MIN_BOXPLOT_ROWS,
        symmetric: false,
    };

    /// Statistic of each `y` field after the category, in field order.
    const STATISTICS: [Aggregate; 6] = [
        Aggregate::LowerWhisker,
        Aggregate::Q1,
        Aggregate::Median,
        Aggregate::Q3,
        Aggregate::UpperWhisker,
        Aggregate::Outlier,
    ];
}

impl ChartRule for BoxplotRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Boxplot
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    /// One row per box (the five statistics, no outlier) followed by one row
    /// per outlier of that box (the outlier only), so that every field keeps
    /// one value per row.
    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let y = bound(binding, Channel::Y)?;
        let grouped = group_values(table, x, y)?;
        if grouped.keys.len() < 2 {
            return Err(Unrepresentable::TooFewCategories {
                column: x,
                min: 2,
                actual: grouped.keys.len() as u64,
            });
        }
        let mut columns: [Vec<Value>; 7] = Default::default();
        for (index, key) in grouped.keys.iter().enumerate() {
            let stats = grouped
                .group(index)
                .and_then(|values| box_stats(values, MAX_BOXPLOT_OUTLIERS))
                .ok_or(Unrepresentable::InvalidSpec)?;
            let five = [stats.lower, stats.q1, stats.median, stats.q3, stats.upper];
            columns[0].push(key.clone());
            for (column, &v) in columns[1..6].iter_mut().zip(&five) {
                if !v.is_finite() {
                    return Err(Unrepresentable::InvalidSpec);
                }
                column.push(Value::Number(v));
            }
            columns[6].push(Value::Null);
            for &outlier in &stats.outliers {
                columns[0].push(key.clone());
                for column in &mut columns[1..6] {
                    column.push(Value::Null);
                }
                columns[6].push(Value::number(outlier));
            }
        }
        let measure = table
            .schema
            .column(x)
            .map_or(MeasureType::Nominal, |c| c.measure);
        let value_name = name(table, y)?;
        let mut encodings = vec![encoding(Channel::X, 0, measure)];
        let mut fields = vec![name(table, x)?];
        for (i, statistic) in Self::STATISTICS.into_iter().enumerate() {
            encodings.push(Encoding {
                aggregate: Some(statistic),
                ..encoding(Channel::Y, i + 1, MeasureType::Quantitative)
            });
            fields.push(value_name.clone());
        }
        Ok(spec(ChartKind::Boxplot, encodings, fields, columns.into()))
    }
}

/// Checks that the grouped `keys` of `column` hold at least two distinct
/// values. Stops at the first key that differs from the first one.
fn two_distinct(column: usize, keys: &[Value]) -> Result<(), Unrepresentable> {
    let actual = match keys.first() {
        None => 0,
        Some(first) if keys.iter().any(|k| k != first) => return Ok(()),
        Some(_) => 1,
    };
    Err(Unrepresentable::TooFewCategories {
        column,
        min: 2,
        actual,
    })
}

/// The series of a chart (ADR-0013): the `x` keys, the `color` keys and the
/// aggregated values per (x, color) cell, as long-form fields.
fn series_spec(
    table: &Table,
    kind: ChartKind,
    x: (usize, Encoding),
    color: usize,
    (y, aggregate): (Option<usize>, Aggregate),
    unit: Option<crate::spec::TimeUnit>,
) -> Result<ChartSpec, Unrepresentable> {
    let (x, x_encoding) = x;
    let grouped = group_by2_time(table, x, unit, color, y, aggregate)?;
    // The schema counts values on rows that grouping may skip (a missing x
    // or color), so count what is left: one series or one category is not
    // a chart with series.
    two_distinct(x, &grouped.x)?;
    two_distinct(color, &grouped.y)?;
    // Stacked bars add up to a whole: sums or counts with no negative part.
    let stack = kind == ChartKind::Bar
        && PARTS.contains(&aggregate)
        && !grouped
            .values
            .iter()
            .any(|v| matches!(v, Value::Number(n) if *n < 0.0));
    let value_name = match y {
        Some(column) => name(table, column)?,
        None => COUNT_FIELD.to_owned(),
    };
    let color_measure = table
        .schema
        .column(color)
        .map_or(MeasureType::Nominal, |c| c.measure);
    Ok(spec(
        kind,
        vec![
            x_encoding,
            encoding(Channel::Color, 1, color_measure),
            Encoding {
                aggregate: Some(aggregate),
                stack,
                ..encoding(Channel::Y, 2, MeasureType::Quantitative)
            },
        ],
        vec![name(table, x)?, name(table, color)?, value_name],
        vec![grouped.x, grouped.y, grouped.values],
    ))
}

/// Bars per category split into series by a second category (ADR-0013):
/// stacked when they add up to a whole, side by side otherwise.
pub struct SeriesBarRule;

impl SeriesBarRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::X, CATEGORICAL, 2, MAX_SERIES_BAR_CATEGORIES, false),
            channel(Channel::Color, CATEGORICAL, 2, MAX_SERIES, false),
            channel(Channel::Y, QUANTITATIVE, 1, u64::MAX, true),
        ],
        aggregates: ANY_AGGREGATE,
        min_rows: 2,
        symmetric: false,
    };
}

impl ChartRule for SeriesBarRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Bar
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let color = bound(binding, Channel::Color)?;
        let y = measured(table, binding, Channel::Y)?;
        let x_measure = table
            .schema
            .column(x)
            .map_or(MeasureType::Nominal, |c| c.measure);
        series_spec(
            table,
            ChartKind::Bar,
            (x, encoding(Channel::X, 0, x_measure)),
            color,
            y,
            None,
        )
    }
}

/// One line over time per series of a category (ADR-0013), grouped by the
/// same time step as a single line (ADR-0009).
pub struct SeriesLineRule;

impl SeriesLineRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::X, TEMPORAL, 2, u64::MAX, false),
            channel(Channel::Color, CATEGORICAL, 2, MAX_SERIES, false),
            channel(Channel::Y, QUANTITATIVE, 1, u64::MAX, true),
        ],
        aggregates: ANY_AGGREGATE,
        min_rows: 2,
        symmetric: false,
    };
}

impl ChartRule for SeriesLineRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Line
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let color = bound(binding, Channel::Color)?;
        let y = measured(table, binding, Channel::Y)?;
        let time_unit = line_time_unit(table, x, MAX_LINE_POINTS)?;
        series_spec(
            table,
            ChartKind::Line,
            (
                x,
                Encoding {
                    time_unit,
                    ..encoding(Channel::X, 0, MeasureType::Temporal)
                },
            ),
            color,
            y,
            time_unit,
        )
    }
}

/// Points for two quantitative columns sized by a third (ADR-0014), sampled
/// when there are many rows. A scatter plot with a `size` channel.
pub struct BubbleRule {
    /// Seed for sampling; the same seed gives the same bubbles.
    pub seed: u64,
}

impl BubbleRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(Channel::X, QUANTITATIVE, 2, u64::MAX, false),
            channel(Channel::Y, QUANTITATIVE, 2, u64::MAX, false),
            channel(Channel::Size, QUANTITATIVE, 2, u64::MAX, false),
        ],
        aggregates: &[],
        min_rows: 3,
        symmetric: true,
    };
}

impl ChartRule for BubbleRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Scatter
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        let x = bound(binding, Channel::X)?;
        let y = bound(binding, Channel::Y)?;
        let size = bound(binding, Channel::Size)?;
        let sizes = table
            .columns
            .get(size)
            .ok_or(Unrepresentable::MissingColumn { column: size })?;
        // An area cannot be negative; checked on every row, not the sample,
        // so that the answer does not depend on the seed.
        let negative = match sizes {
            Column::Integer(v) => v.iter().flatten().any(|&n| n < 0),
            Column::Float(v) => v.iter().flatten().any(|&n| n < 0.0),
            _ => return Err(Unrepresentable::NotNumeric { column: size }),
        };
        if negative {
            return Err(Unrepresentable::NotPositive { column: size });
        }
        let rows = sample_rows(table, &[x, y, size], MAX_BUBBLE_POINTS, self.seed)?;
        if rows.len() < 3 {
            return Err(Unrepresentable::NotEnoughRows {
                min: 3,
                actual: rows.len() as u64,
            });
        }
        let column = |index: usize| -> Result<Vec<Value>, Unrepresentable> {
            let column = table
                .columns
                .get(index)
                .ok_or(Unrepresentable::MissingColumn { column: index })?;
            Ok(rows.iter().map(|&row| cell_value(column, row)).collect())
        };
        Ok(spec(
            ChartKind::Scatter,
            vec![
                encoding(Channel::X, 0, MeasureType::Quantitative),
                encoding(Channel::Y, 1, MeasureType::Quantitative),
                encoding(Channel::Size, 2, MeasureType::Quantitative),
            ],
            vec![name(table, x)?, name(table, y)?, name(table, size)?],
            vec![column(x)?, column(y)?, column(size)?],
        ))
    }
}

/// Rectangles whose areas are the row counts or sums per category
/// (ADR-0015).
pub struct TreemapRule;

impl TreemapRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(
                Channel::Color,
                CATEGORICAL,
                2,
                MAX_TREEMAP_CATEGORIES,
                false,
            ),
            channel(Channel::Size, QUANTITATIVE, 1, u64::MAX, true),
        ],
        aggregates: PARTS,
        min_rows: 2,
        symmetric: false,
    };
}

impl ChartRule for TreemapRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Treemap
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        treemap_spec(table, binding)
    }
}

/// A treemap whose rectangles are split again by a second category on
/// `detail` (ADR-0015). A separate rule from `TreemapRule`, so that it
/// follows the plain treemap of the same columns in the gallery.
pub struct NestedTreemapRule;

impl NestedTreemapRule {
    const CONDITIONS: Conditions = Conditions {
        channels: &[
            channel(
                Channel::Color,
                CATEGORICAL,
                2,
                MAX_TREEMAP_CATEGORIES,
                false,
            ),
            channel(Channel::Detail, CATEGORICAL, 2, MAX_TREEMAP_DETAILS, false),
            channel(Channel::Size, QUANTITATIVE, 1, u64::MAX, true),
        ],
        aggregates: PARTS,
        min_rows: 2,
        symmetric: false,
    };
}

impl ChartRule for NestedTreemapRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Treemap
    }

    fn conditions(&self) -> &'static Conditions {
        &Self::CONDITIONS
    }

    fn build(&self, table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        Self::CONDITIONS.check(&table.schema, binding)?;
        treemap_spec(table, binding)
    }
}

/// Builds a treemap from `color`, an optional `detail` and an optional
/// `size` (the row count without one). The binding's conditions are already
/// checked.
fn treemap_spec(table: &Table, binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
    let category = bound(binding, Channel::Color)?;
    let detail = binding.channels.get(&Channel::Detail).copied();
    let (value, aggregate) = measured_parts(table, binding, Channel::Size)?;
    let measure = |column: usize| {
        table
            .schema
            .column(column)
            .map_or(MeasureType::Nominal, |c| c.measure)
    };
    let mut encodings = vec![encoding(Channel::Color, 0, measure(category))];
    let mut fields = vec![name(table, category)?];
    let mut columns = Vec::with_capacity(3);
    let values = match detail {
        None => {
            let grouped = group_by(table, category, value, aggregate)?;
            columns.push(grouped.keys);
            grouped.values
        }
        Some(detail) => {
            let grouped = group_by2(table, category, detail, value, aggregate)?;
            // Rows with a missing key are skipped, so count what is left:
            // one category or one detail is not a nested treemap.
            two_distinct(category, &grouped.x)?;
            two_distinct(detail, &grouped.y)?;
            encodings.push(encoding(Channel::Detail, 1, measure(detail)));
            fields.push(name(table, detail)?);
            columns.push(grouped.x);
            columns.push(grouped.y);
            grouped.values
        }
    };
    // An area cannot be negative, and an all-zero treemap shows nothing.
    parts_of_a_whole(&values, value.unwrap_or(category))?;
    encodings.push(Encoding {
        aggregate: Some(aggregate),
        ..encoding(Channel::Size, columns.len(), MeasureType::Quantitative)
    });
    fields.push(match value {
        Some(column) => name(table, column)?,
        None => COUNT_FIELD.to_owned(),
    });
    columns.push(values);
    Ok(spec(ChartKind::Treemap, encodings, fields, columns))
}
