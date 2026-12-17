//! Ranking of chart candidates for the gallery (ADR-0007).
//!
//! Rules decide whether and how a chart can be drawn; this module only
//! decides the order. A score is a product of factors between 0 and 1, each
//! of which can be explained on its own, and the gallery order spreads kinds
//! so that one kind does not fill the top.

use crate::rule::Binding;
use crate::schema::{MeasureType, Schema};
use crate::spec::{Channel, ChartKind, ChartSpec};
use crate::table::Value;

/// Each further chart of a kind already placed multiplies its score by this.
pub const KIND_DECAY: f64 = 0.8;

/// Factor for a bubble chart: sizes (areas) are read less accurately than
/// positions (Cleveland & McGill, 1984; ADR-0014).
pub const SIZE_FACTOR: f64 = 0.8;

/// Factor for a chart whose plotted values are all the same.
pub const FLAT_FACTOR: f64 = 0.1;

/// Base score of a kind: how accurately people read its values (position >
/// angle > color; Cleveland & McGill, 1984). `None` for the table, which is
/// not scored.
pub fn base_score(kind: ChartKind) -> Option<f64> {
    match kind {
        ChartKind::Bar | ChartKind::Line | ChartKind::Scatter => Some(1.0),
        // One column on its own says less than a relation between two (ADR-0010).
        ChartKind::Histogram => Some(0.9),
        // Five numbers per category take longer to read than one bar (ADR-0011).
        ChartKind::Boxplot => Some(0.9),
        ChartKind::Heatmap => Some(0.8),
        ChartKind::Pie => Some(0.7),
        // Areas are read less accurately than angles (ADR-0015).
        ChartKind::Treemap => Some(0.6),
        ChartKind::Table => None,
    }
}

/// Number of categories that reads well on each categorical channel of a
/// kind, as an inclusive range.
fn readable_categories(kind: ChartKind) -> Option<(u64, u64)> {
    match kind {
        ChartKind::Bar | ChartKind::Boxplot => Some((3, 12)),
        ChartKind::Pie => Some((2, 6)),
        ChartKind::Heatmap => Some((3, 20)),
        ChartKind::Treemap => Some((3, 30)),
        ChartKind::Table | ChartKind::Line | ChartKind::Scatter | ChartKind::Histogram => None,
    }
}

/// Channel whose values the chart shows as amounts.
fn value_channel(kind: ChartKind) -> Option<Channel> {
    match kind {
        ChartKind::Bar | ChartKind::Line | ChartKind::Histogram => Some(Channel::Y),
        ChartKind::Pie => Some(Channel::Theta),
        ChartKind::Heatmap => Some(Channel::Color),
        ChartKind::Treemap => Some(Channel::Size),
        // A box plot's `y` fields are several statistics, not one amount.
        ChartKind::Table | ChartKind::Scatter | ChartKind::Boxplot => None,
    }
}

/// `1 - mean missing ratio` of the bound columns.
fn missing_factor(binding: &Binding, schema: &Schema) -> f64 {
    let (sum, count) = binding
        .channels
        .values()
        .filter_map(|&column| schema.column(column))
        .fold((0.0, 0.0), |(sum, count), profile| {
            // A NaN ratio would make the score NaN, which sorts first.
            let ratio = if profile.missing_ratio.is_nan() {
                0.0
            } else {
                profile.missing_ratio.clamp(0.0, 1.0)
            };
            (sum + ratio, count + 1.0)
        });
    if count == 0.0 { 1.0 } else { 1.0 - sum / count }
}

/// 1 inside `[low, high]`, `count / low` below it and `high / count` above.
fn range_fit(count: u64, low: u64, high: u64) -> f64 {
    if count < low {
        count as f64 / low as f64
    } else if count > high {
        high as f64 / count as f64
    } else {
        1.0
    }
}

/// Product of `range_fit` over the channels bound to categorical columns.
fn category_factor(kind: ChartKind, binding: &Binding, schema: &Schema) -> f64 {
    let Some((low, high)) = readable_categories(kind) else {
        return 1.0;
    };
    binding
        .channels
        .values()
        .filter_map(|&column| schema.column(column))
        .filter(|profile| matches!(profile.measure, MeasureType::Nominal | MeasureType::Ordinal))
        .map(|profile| range_fit(profile.cardinality, low, high))
        .product()
}

/// Column of the field that drives `channel`.
fn field(spec: &ChartSpec, channel: Channel) -> Option<&[Value]> {
    spec.encodings
        .iter()
        .find(|encoding| encoding.channel == channel)
        .and_then(|encoding| spec.data.columns.get(encoding.field))
        .map(Vec::as_slice)
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => Some(*n),
        _ => None,
    }
}

/// True if the numbers of the field that drives `channel` are all the same
/// (or there are none). Missing values are skipped.
fn is_flat(spec: &ChartSpec, channel: Channel) -> bool {
    let mut numbers = field(spec, channel)
        .unwrap_or_default()
        .iter()
        .filter_map(number);
    match numbers.next() {
        Some(first) => numbers.all(|n| n == first),
        None => true,
    }
}

/// Pearson correlation of the x and y numbers; 0 when it is undefined.
/// Pairs with a missing value are skipped.
fn correlation(spec: &ChartSpec) -> f64 {
    let (Some(xs), Some(ys)) = (field(spec, Channel::X), field(spec, Channel::Y)) else {
        return 0.0;
    };
    let pairs = || {
        xs.iter()
            .zip(ys)
            .filter_map(|(x, y)| Some((number(x)?, number(y)?)))
    };
    let (mut n, mut sum_x, mut sum_y) = (0.0, 0.0, 0.0);
    for (x, y) in pairs() {
        n += 1.0;
        sum_x += x;
        sum_y += y;
    }
    if n < 3.0 {
        return 0.0;
    }
    let (mean_x, mean_y) = (sum_x / n, sum_y / n);
    // Scale the deviations to at most 1 before squaring, so that tiny or huge
    // values neither underflow nor overflow; r does not depend on the scale.
    let (mut scale_x, mut scale_y) = (0.0_f64, 0.0_f64);
    for (x, y) in pairs() {
        scale_x = scale_x.max((x - mean_x).abs());
        scale_y = scale_y.max((y - mean_y).abs());
    }
    if scale_x == 0.0 || scale_y == 0.0 {
        return 0.0;
    }
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in pairs() {
        let (dx, dy) = ((x - mean_x) / scale_x, (y - mean_y) / scale_y);
        sxy += dx * dy;
        sxx += dx * dx;
        syy += dy * dy;
    }
    let r = sxy / (sxx * syy).sqrt();
    if r.is_finite() {
        r.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// How much the plotted values vary: `FLAT_FACTOR` if they are all the same;
/// for scatter plots, `0.5 + 0.5 * |r|`.
fn signal_factor(spec: &ChartSpec) -> f64 {
    if spec.kind == ChartKind::Scatter {
        let has_size = spec.encodings.iter().any(|e| e.channel == Channel::Size);
        if is_flat(spec, Channel::X)
            || is_flat(spec, Channel::Y)
            || (has_size && is_flat(spec, Channel::Size))
        {
            return FLAT_FACTOR;
        }
        return 0.5 + 0.5 * correlation(spec).abs();
    }
    match value_channel(spec.kind) {
        Some(channel) if is_flat(spec, channel) => FLAT_FACTOR,
        _ => 1.0,
    }
}

/// Score of a built chart, from 0 to 1; `None` for the table.
///
/// `binding` is the one the chart was built from and `schema` the table's.
pub fn score(spec: &ChartSpec, binding: &Binding, schema: &Schema) -> Option<f64> {
    let base = base_score(spec.kind)?;
    // A treemap shows its amounts as areas anyway; its base score says so.
    let size = if spec.kind == ChartKind::Scatter
        && spec.encodings.iter().any(|e| e.channel == Channel::Size)
    {
        SIZE_FACTOR
    } else {
        1.0
    };
    Some(
        base * size
            * missing_factor(binding, schema)
            * category_factor(spec.kind, binding, schema)
            * signal_factor(spec),
    )
}

/// Orders built charts for the gallery.
///
/// `candidates` must be in rule order, then in the order each rule listed its
/// bindings; that order breaks ties. Tables come first. The rest are picked
/// one at a time: the next is the one with the highest
/// `score * KIND_DECAY^n`, where `n` is how many charts of its kind are
/// already placed.
pub fn rank(candidates: Vec<(ChartSpec, Binding)>, schema: &Schema) -> Vec<(ChartSpec, Binding)> {
    // Scores first, so that the specs can be moved out afterwards. Candidates
    // are few (at most MAX_CANDIDATES_PER_KIND per kind), so picking by a
    // linear scan is cheap, and it avoids a sort of large elements (WASM size).
    let scores: Vec<Option<f64>> = candidates
        .iter()
        .map(|(spec, binding)| score(spec, binding, schema))
        .collect();
    let mut slots: Vec<Option<(ChartSpec, Binding)>> = candidates.into_iter().map(Some).collect();
    let mut ordered = Vec::with_capacity(slots.len());
    for (slot, score) in slots.iter_mut().zip(&scores) {
        if score.is_none() {
            ordered.extend(slot.take());
        }
    }
    // Charts of each kind placed so far, by kind.
    let mut placed: Vec<(ChartKind, i32)> = Vec::new();
    let placed_of = |placed: &[(ChartKind, i32)], kind| {
        placed
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(0, |(_, n)| *n)
    };
    loop {
        // Strictly greater wins, so the earliest candidate wins a tie.
        let mut best: Option<(usize, f64)> = None;
        for (index, (slot, score)) in slots.iter().zip(&scores).enumerate() {
            let (Some((spec, _)), Some(score)) = (slot, score) else {
                continue;
            };
            let effective = score * KIND_DECAY.powi(placed_of(&placed, spec.kind));
            if best.is_none_or(|(_, best_score)| effective.total_cmp(&best_score).is_gt()) {
                best = Some((index, effective));
            }
        }
        let Some((spec, binding)) = best
            .and_then(|(index, _)| slots.get_mut(index))
            .and_then(Option::take)
        else {
            break;
        };
        match placed.iter_mut().find(|(k, _)| *k == spec.kind) {
            Some((_, n)) => *n = n.saturating_add(1),
            None => placed.push((spec.kind, 1)),
        }
        ordered.push((spec, binding));
    }
    ordered
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{ColumnProfile, DataType};
    use crate::spec::{ChartData, Encoding, SPEC_VERSION};

    fn profile(measure: MeasureType, cardinality: u64, missing_ratio: f64) -> ColumnProfile {
        ColumnProfile {
            name: "c".to_owned(),
            data_type: match measure {
                MeasureType::Quantitative => DataType::Float,
                MeasureType::Temporal => DataType::Date,
                _ => DataType::String,
            },
            measure,
            cardinality,
            missing_ratio,
        }
    }

    fn schema(columns: Vec<ColumnProfile>) -> Schema {
        Schema {
            row_count: 100,
            columns,
        }
    }

    fn numbers_column(values: &[f64]) -> Vec<Value> {
        values.iter().map(|&n| Value::Number(n)).collect()
    }

    fn texts_column(count: usize) -> Vec<Value> {
        (0..count).map(|i| Value::Text(format!("k{i}"))).collect()
    }

    /// A chart of `kind` with column 0 on `first` and column 1 on `second`.
    fn chart(
        kind: ChartKind,
        (first, second): (Channel, Channel),
        columns: Vec<Vec<Value>>,
    ) -> (ChartSpec, Binding) {
        let spec = ChartSpec {
            spec_version: SPEC_VERSION,
            kind,
            encodings: vec![
                Encoding {
                    channel: first,
                    field: 0,
                    measure: MeasureType::Nominal,
                    aggregate: None,
                    time_unit: None,
                    stack: false,
                },
                Encoding {
                    channel: second,
                    field: 1,
                    measure: MeasureType::Quantitative,
                    aggregate: None,
                    time_unit: None,
                    stack: false,
                },
            ],
            data: ChartData {
                fields: vec!["a".to_owned(), "b".to_owned()],
                columns,
            },
        };
        let binding = Binding {
            channels: [(first, 0), (second, 1)].into_iter().collect(),
            aggregate: None,
        };
        (spec, binding)
    }

    fn bar(values: &[f64]) -> (ChartSpec, Binding) {
        chart(
            ChartKind::Bar,
            (Channel::X, Channel::Y),
            vec![texts_column(values.len()), numbers_column(values)],
        )
    }

    fn scatter(xs: &[f64], ys: &[f64]) -> (ChartSpec, Binding) {
        chart(
            ChartKind::Scatter,
            (Channel::X, Channel::Y),
            vec![numbers_column(xs), numbers_column(ys)],
        )
    }

    fn approx(actual: Option<f64>, expected: f64) {
        let actual = actual.expect("scored");
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    #[test]
    fn kinds_read_by_position_score_highest() {
        assert_eq!(base_score(ChartKind::Bar), Some(1.0));
        assert_eq!(base_score(ChartKind::Line), Some(1.0));
        assert_eq!(base_score(ChartKind::Scatter), Some(1.0));
        assert_eq!(base_score(ChartKind::Heatmap), Some(0.8));
        assert_eq!(base_score(ChartKind::Pie), Some(0.7));
        assert_eq!(base_score(ChartKind::Histogram), Some(0.9));
        assert_eq!(base_score(ChartKind::Table), None);
    }

    #[test]
    fn a_readable_bar_chart_scores_its_base() {
        let schema = schema(vec![
            profile(MeasureType::Nominal, 5, 0.0),
            profile(MeasureType::Quantitative, 5, 0.0),
        ]);
        let (spec, binding) = bar(&[1.0, 2.0, 3.0, 4.0, 5.0]);
        approx(score(&spec, &binding, &schema), 1.0);
    }

    #[test]
    fn missing_values_lower_the_score() {
        let schema = schema(vec![
            profile(MeasureType::Nominal, 5, 0.2),
            profile(MeasureType::Quantitative, 5, 0.4),
        ]);
        let (spec, binding) = bar(&[1.0, 2.0, 3.0]);
        approx(score(&spec, &binding, &schema), 0.7);
    }

    #[test]
    fn categories_outside_the_readable_range_lower_the_score() {
        assert_eq!(range_fit(3, 3, 12), 1.0);
        assert_eq!(range_fit(12, 3, 12), 1.0);
        assert_eq!(range_fit(2, 3, 12), 2.0 / 3.0);
        assert_eq!(range_fit(24, 3, 12), 0.5);
        let schema = schema(vec![
            profile(MeasureType::Nominal, 48, 0.0),
            profile(MeasureType::Quantitative, 5, 0.0),
        ]);
        let (spec, binding) = bar(&[1.0, 2.0]);
        approx(score(&spec, &binding, &schema), 0.25);
    }

    #[test]
    fn flat_values_sink() {
        let schema = schema(vec![
            profile(MeasureType::Nominal, 5, 0.0),
            profile(MeasureType::Quantitative, 1, 0.0),
        ]);
        let (spec, binding) = bar(&[2.0, 2.0, 2.0]);
        approx(score(&spec, &binding, &schema), FLAT_FACTOR);
    }

    #[test]
    fn scatter_plots_rank_by_the_strength_of_the_relation() {
        let schema = schema(vec![
            profile(MeasureType::Quantitative, 5, 0.0),
            profile(MeasureType::Quantitative, 5, 0.0),
        ]);
        let (line, binding) = scatter(&[1.0, 2.0, 3.0, 4.0], &[8.0, 6.0, 4.0, 2.0]);
        approx(score(&line, &binding, &schema), 1.0);
        let (none, binding) = scatter(&[1.0, 2.0, 3.0, 4.0], &[1.0, 3.0, 3.0, 1.0]);
        approx(score(&none, &binding, &schema), 0.5);
        let (flat, binding) = scatter(&[1.0, 2.0, 3.0], &[5.0, 5.0, 5.0]);
        approx(score(&flat, &binding, &schema), FLAT_FACTOR);
    }

    #[test]
    fn correlation_survives_tiny_and_huge_values() {
        let (tiny, _) = scatter(&[1e-200, 2e-200, 3e-200], &[2e-200, 4e-200, 6e-200]);
        assert!((correlation(&tiny) - 1.0).abs() < 1e-9);
        let (huge, _) = scatter(&[1e160, 2e160, 3e160], &[3e160, 2e160, 1e160]);
        assert!((correlation(&huge) + 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_nan_missing_ratio_counts_as_none() {
        let schema = schema(vec![
            profile(MeasureType::Nominal, 5, f64::NAN),
            profile(MeasureType::Quantitative, 5, 0.0),
        ]);
        let (spec, binding) = bar(&[1.0, 2.0]);
        approx(score(&spec, &binding, &schema), 1.0);
    }

    #[test]
    fn correlation_needs_three_pairs() {
        let (spec, _) = scatter(&[1.0, 2.0], &[1.0, 2.0]);
        assert_eq!(correlation(&spec), 0.0);
    }

    #[test]
    fn tables_lead_and_kinds_alternate() {
        let schema = schema(vec![
            profile(MeasureType::Nominal, 5, 0.0),
            profile(MeasureType::Quantitative, 5, 0.0),
        ]);
        let (table, _) = chart(
            ChartKind::Table,
            (Channel::X, Channel::Y),
            vec![texts_column(2), numbers_column(&[1.0, 2.0])],
        );
        let mut candidates = vec![bar(&[1.0, 2.0]), bar(&[3.0, 4.0]), bar(&[5.0, 6.0])];
        candidates.push(chart(
            ChartKind::Pie,
            (Channel::Color, Channel::Theta),
            vec![texts_column(2), numbers_column(&[1.0, 2.0])],
        ));
        candidates.push((table, Binding::default()));
        let kinds: Vec<ChartKind> = rank(candidates, &schema)
            .iter()
            .map(|(spec, _)| spec.kind)
            .collect();
        // Bars score 1.0, 0.8, 0.64 after decay; the pie scores 0.7.
        assert_eq!(
            kinds,
            [
                ChartKind::Table,
                ChartKind::Bar,
                ChartKind::Bar,
                ChartKind::Pie,
                ChartKind::Bar
            ]
        );
    }

    #[test]
    fn ties_keep_the_rule_order() {
        let schema = schema(vec![
            profile(MeasureType::Nominal, 5, 0.0),
            profile(MeasureType::Quantitative, 5, 0.0),
        ]);
        let first = bar(&[1.0, 2.0]);
        let second = bar(&[3.0, 4.0]);
        let ranked = rank(vec![first.clone(), second.clone()], &schema);
        assert_eq!(ranked, [first, second]);
    }

    #[test]
    fn nothing_in_nothing_out() {
        assert!(rank(Vec::new(), &schema(Vec::new())).is_empty());
    }
}
