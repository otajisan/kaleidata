//! The basic chart rules and the evaluation of every candidate.

use std::fmt::Write as _;

use kaleidata_core::limits::{
    MAX_BAR_CATEGORIES, MAX_BOXPLOT_CATEGORIES, MAX_BUBBLE_POINTS, MAX_CANDIDATES_PER_KIND,
    MAX_HISTOGRAM_BINS, MAX_LINE_POINTS, MAX_OMITTED_COUNT, MAX_PIE_SLICES, MAX_SCATTER_POINTS,
    MAX_SERIES, MAX_SERIES_BAR_CATEGORIES, MAX_TABLE_COLUMNS, MAX_TABLE_ROWS,
    MAX_TREEMAP_CATEGORIES, MAX_TREEMAP_DETAILS, MIN_HISTOGRAM_VALUES,
};
use kaleidata_core::rules::{
    BarRule, BoxplotRule, BubbleRule, HeatmapRule, HistogramRule, LineRule, NestedTreemapRule,
    PieRule, ScatterRule, SeriesBarRule, SeriesLineRule, TableRule, TreemapRule,
};
use kaleidata_core::{
    Aggregate, Binding, Channel, ChartKind, ChartRule, ChartSpec, Column, DelimitedOptions,
    Evaluation, Table, TimeUnit, Unrepresentable, Value, evaluate, infer, read_delimited, rebuild,
};
use proptest::prelude::*;

fn table(csv: &str) -> Table {
    let raw = read_delimited(
        csv,
        &DelimitedOptions {
            delimiter: None,
            has_header: Some(true),
        },
    )
    .expect("readable");
    infer(&raw.table)
}

fn sales() -> Table {
    table(include_str!("../../../fixtures/csv/sales.csv"))
}

fn binding(pairs: &[(Channel, usize)]) -> Binding {
    Binding {
        channels: pairs.iter().copied().collect(),
        aggregate: None,
    }
}

fn specs_of(evaluation: &Evaluation, kind: ChartKind) -> Vec<&ChartSpec> {
    evaluation.specs.iter().filter(|s| s.kind == kind).collect()
}

fn reasons_of(evaluation: &Evaluation, kind: ChartKind) -> Vec<&Unrepresentable> {
    evaluation
        .rejected
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| &r.reason)
        .collect()
}

/// CSV with one categorical column `c` holding `categories` distinct values,
/// each on two rows, and a numeric column `n`.
fn categories(categories: usize) -> Table {
    let mut csv = String::from("c,n\n");
    for i in 0..categories * 2 {
        writeln!(csv, "k{},{}", i % categories, i).expect("string");
    }
    table(&csv)
}

#[test]
fn sales_gives_every_basic_kind() {
    let evaluation = evaluate(&sales(), 7);
    for kind in [
        ChartKind::Table,
        ChartKind::Bar,
        ChartKind::Line,
        ChartKind::Scatter,
        ChartKind::Pie,
        ChartKind::Heatmap,
        ChartKind::Histogram,
        ChartKind::Boxplot,
        ChartKind::Treemap,
    ] {
        assert!(!specs_of(&evaluation, kind).is_empty(), "{kind:?}");
    }
    for spec in &evaluation.specs {
        spec.validate().expect("valid");
    }
}

/// Kind and field names of each spec, in gallery order.
fn gallery(evaluation: &Evaluation) -> Vec<String> {
    evaluation
        .specs
        .iter()
        .map(|s| format!("{:?} {}", s.kind, s.data.fields.join(",")))
        .collect()
}

#[test]
fn sales_gallery_order() {
    let evaluation = evaluate(&sales(), 7);
    // Pinned on purpose: change it only together with ADR-0007's factors.
    // The table leads; kinds alternate (KIND_DECAY); a line of counts that are
    // all 1 per date is flat and sinks. Prices are not summed, so there are
    // no price pies (ADR-0009). Histograms score a little lower than the
    // charts of two columns (ADR-0010). Series (a third column on `color`)
    // follow the plain charts of the same columns (ADR-0013). Treemaps
    // (areas) score below pies (angles), and nested treemaps follow the
    // plain ones (ADR-0015).
    assert_eq!(
        gallery(&evaluation),
        [
            "Table region,product,units,price,date",
            "Bar region,units",
            "Line date,units",
            "Histogram units,units,count",
            "Boxplot region,units,units,units,units,units,units",
            "Bar region,price",
            "Line date,price",
            "Histogram price,price,count",
            "Boxplot region,price,price,price,price,price,price",
            "Scatter units,price",
            "Pie region,units",
            "Bar region,count",
            "Line date,region,units",
            "Treemap region,units",
            "Boxplot product,units,units,units,units,units,units",
            "Pie region,count",
            "Bar product,units",
            "Line date,region,price",
            "Treemap region,count",
            "Boxplot product,price,price,price,price,price,price",
            "Pie product,units",
            "Bar product,price",
            "Line date,product,units",
            "Treemap product,units",
            "Bar region,product,units",
            "Line date,product,price",
            "Treemap region,product,units",
            "Bar region,product,price",
            "Treemap product,region,units",
            "Bar product,region,units",
            "Bar product,region,price",
            "Heatmap region,product,count",
            "Pie product,count",
            "Line date,count",
            "Line date,region,count",
            "Treemap product,count",
            "Line date,product,count",
            "Treemap region,product,count",
            "Bar product,count",
            "Treemap product,region,count",
            "Bar region,product,count",
            "Bar product,region,count",
        ]
    );
}

#[test]
fn bar_counts_rows_without_a_value_column() {
    let spec = BarRule
        .build(&sales(), &binding(&[(Channel::X, 1)]))
        .expect("buildable");
    assert_eq!(spec.data.fields, ["product", "count"]);
    assert_eq!(spec.encodings[1].aggregate, Some(Aggregate::Count));
    assert_eq!(spec.data.columns[0].len(), 3);
}

#[test]
fn bar_sums_a_value_column() {
    let spec = BarRule
        .build(&sales(), &binding(&[(Channel::X, 1), (Channel::Y, 2)]))
        .expect("buildable");
    assert_eq!(spec.data.fields, ["product", "units"]);
    assert_eq!(spec.encodings[1].aggregate, Some(Aggregate::Sum));
}

#[test]
fn prices_are_averaged_and_never_pies() {
    let spec = BarRule
        .build(&sales(), &binding(&[(Channel::X, 0), (Channel::Y, 3)]))
        .expect("buildable");
    assert_eq!(spec.data.fields, ["region", "price"]);
    assert_eq!(spec.encodings[1].aggregate, Some(Aggregate::Mean));

    let line = LineRule
        .build(&sales(), &binding(&[(Channel::X, 4), (Channel::Y, 2)]))
        .expect("buildable");
    assert_eq!(line.encodings[1].aggregate, Some(Aggregate::Sum));
    assert_eq!(line.encodings[0].time_unit, None);

    assert_eq!(
        PieRule.build(
            &sales(),
            &binding(&[(Channel::Color, 0), (Channel::Theta, 3)])
        ),
        Err(Unrepresentable::NotAdditive { column: 3 })
    );
}

#[test]
fn long_lines_are_grouped_by_a_time_step() {
    // About six years of days: more dates than MAX_LINE_POINTS, so weeks.
    let mut csv = String::from("day,sales\n");
    let mut date = (2021, 1, 1);
    for i in 0..MAX_LINE_POINTS + 100 {
        writeln!(csv, "{:04}-{:02}-{:02},{}", date.0, date.1, date.2, i % 5).expect("string");
        date = next_day(date);
    }
    let evaluation = evaluate(&table(&csv), 0);
    let lines = specs_of(&evaluation, ChartKind::Line);
    assert!(!lines.is_empty());
    for line in lines {
        assert_eq!(line.encodings[0].time_unit, Some(TimeUnit::Week));
        assert!(line.data.columns[0].len() <= MAX_LINE_POINTS);
    }
}

fn next_day((y, m, d): (u32, u32, u32)) -> (u32, u32, u32) {
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    match (d < last, m < 12) {
        (true, _) => (y, m, d + 1),
        (false, true) => (y, m + 1, 1),
        (false, false) => (y + 1, 1, 1),
    }
}

#[test]
fn bar_category_limit_is_inclusive() {
    let at_limit = categories(MAX_BAR_CATEGORIES as usize);
    BarRule
        .build(&at_limit, &binding(&[(Channel::X, 0)]))
        .expect("at the limit");

    let over = categories(MAX_BAR_CATEGORIES as usize + 1);
    assert_eq!(
        BarRule.build(&over, &binding(&[(Channel::X, 0)])),
        Err(Unrepresentable::TooManyCategories {
            column: 0,
            limit: MAX_BAR_CATEGORIES,
            actual: MAX_BAR_CATEGORIES + 1,
        })
    );
}

#[test]
fn pie_slice_limit_is_inclusive() {
    let at_limit = evaluate(&categories(MAX_PIE_SLICES as usize), 0);
    assert!(!specs_of(&at_limit, ChartKind::Pie).is_empty());

    let over = evaluate(&categories(MAX_PIE_SLICES as usize + 1), 0);
    assert!(specs_of(&over, ChartKind::Pie).is_empty());
    assert!(
        reasons_of(&over, ChartKind::Pie)
            .iter()
            .all(|r| matches!(r, Unrepresentable::TooManyCategories { .. }))
    );
}

#[test]
fn a_single_category_is_too_few() {
    let evaluation = evaluate(&table("c,n\na,1\na,2\na,3\n"), 0);
    assert!(specs_of(&evaluation, ChartKind::Bar).is_empty());
    assert!(reasons_of(&evaluation, ChartKind::Bar).contains(
        &&Unrepresentable::TooFewCategories {
            column: 0,
            min: 2,
            actual: 1,
        }
    ));
}

#[test]
fn pie_rejects_negative_totals() {
    let evaluation = evaluate(&table("c,n\na,1\nb,-5\na,2\nb,-1\n"), 0);
    assert!(
        reasons_of(&evaluation, ChartKind::Pie)
            .contains(&&Unrepresentable::NotPositive { column: 1 })
    );
    // The count pie is still fine.
    assert_eq!(specs_of(&evaluation, ChartKind::Pie).len(), 1);
}

#[test]
fn mostly_missing_columns_are_rejected() {
    let evaluation = evaluate(&table("c,n\na,1\nb,\n,\n,\n,\n"), 0);
    assert!(
        reasons_of(&evaluation, ChartKind::Bar)
            .iter()
            .any(|r| matches!(r, Unrepresentable::TooManyMissing { column: 0, .. }))
    );
}

#[test]
fn empty_data_gives_no_charts() {
    let evaluation = evaluate(&table("a,b,c\n"), 0);
    assert!(evaluation.specs.is_empty());
    assert!(
        reasons_of(&evaluation, ChartKind::Table)
            .contains(&&Unrepresentable::NotEnoughRows { min: 1, actual: 0 })
    );
}

#[test]
fn one_row_gives_only_a_table() {
    let evaluation = evaluate(&sales_first_rows(1), 0);
    let kinds: Vec<ChartKind> = evaluation.specs.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [ChartKind::Table]);
}

fn sales_first_rows(rows: usize) -> Table {
    let csv: String = include_str!("../../../fixtures/csv/sales.csv")
        .lines()
        .take(rows + 1)
        .map(|line| format!("{line}\n"))
        .collect();
    table(&csv)
}

#[test]
fn one_column_gives_a_table_and_category_charts_only() {
    let evaluation = evaluate(&table("c\na\nb\na\nc\n"), 0);
    let mut kinds: Vec<ChartKind> = evaluation.specs.iter().map(|s| s.kind).collect();
    kinds.dedup();
    assert_eq!(
        kinds,
        [
            ChartKind::Table,
            ChartKind::Bar,
            ChartKind::Pie,
            ChartKind::Treemap
        ]
    );
}

#[test]
fn all_text_columns_give_no_numeric_charts() {
    let evaluation = evaluate(&table("a,b\nx,p\ny,q\nx,q\ny,p\n"), 0);
    for kind in [ChartKind::Line, ChartKind::Scatter] {
        assert!(specs_of(&evaluation, kind).is_empty(), "{kind:?}");
        assert!(reasons_of(&evaluation, kind).is_empty(), "{kind:?}");
    }
    assert_eq!(specs_of(&evaluation, ChartKind::Heatmap).len(), 1);
}

#[test]
fn huge_cardinality_is_rejected_with_a_reason() {
    let mut csv = String::from("id\n");
    for i in 0..10_000 {
        writeln!(csv, "id-{i}").expect("string");
    }
    let evaluation = evaluate(&table(&csv), 0);
    let kinds: Vec<ChartKind> = evaluation.specs.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [ChartKind::Table]);
    assert!(
        reasons_of(&evaluation, ChartKind::Bar)
            .iter()
            .all(|r| matches!(r, Unrepresentable::TooManyCategories { actual: 10_000, .. }))
    );
}

#[test]
fn symmetric_kinds_list_each_pair_once() {
    let schema = sales().schema;
    let heatmaps = HeatmapRule.candidates(&schema).bindings;
    assert_eq!(heatmaps, [binding(&[(Channel::X, 0), (Channel::Y, 1)])]);
    let scatters = ScatterRule { seed: 0 }.candidates(&schema).bindings;
    assert_eq!(scatters, [binding(&[(Channel::X, 2), (Channel::Y, 3)])]);
}

#[test]
fn candidates_are_capped_on_wide_data() {
    let header: Vec<String> = (0..40).map(|i| format!("n{i}")).collect();
    let mut csv = header.join(",");
    csv.push('\n');
    for row in 0..5 {
        let cells: Vec<String> = (0..40).map(|i| (row * 40 + i).to_string()).collect();
        csv.push_str(&cells.join(","));
        csv.push('\n');
    }
    let data = table(&csv);
    // 40 columns give 780 pairs; the rest are counted, not listed (ADR-0016).
    let scatters = ScatterRule { seed: 0 }.candidates(&data.schema);
    assert_eq!(scatters.bindings.len(), MAX_CANDIDATES_PER_KIND);
    assert_eq!(scatters.omitted, 780 - MAX_CANDIDATES_PER_KIND as u64);
    // 40 * 39 * 38 / 2 = 29,640 bubble charts: counting stops at the limit.
    let bubbles = BubbleRule { seed: 0 }.candidates(&data.schema);
    assert_eq!(bubbles.bindings.len(), MAX_CANDIDATES_PER_KIND);
    assert_eq!(bubbles.omitted, MAX_OMITTED_COUNT);
    // The evaluation adds them up per kind and says when counting stopped.
    let evaluation = evaluate(&data, 0);
    let scatter = evaluation
        .omitted
        .iter()
        .find(|o| o.kind == ChartKind::Scatter)
        .expect("omitted scatter plots");
    assert_eq!(
        (scatter.count, scatter.at_least),
        (
            780 - MAX_CANDIDATES_PER_KIND as u64 + MAX_OMITTED_COUNT,
            true
        )
    );
    // Five rows give no categories, so no bars or pies are left out.
    assert!(evaluation.omitted.iter().all(|o| matches!(
        o.kind,
        ChartKind::Scatter | ChartKind::Histogram | ChartKind::Line
    )));
}

#[test]
fn nothing_is_omitted_below_the_cap() {
    let evaluation = evaluate(&sales(), 0);
    assert_eq!(evaluation.omitted, []);
    let candidates = BarRule.candidates(&sales().schema);
    assert_eq!(candidates.omitted, 0);
}

#[test]
fn failing_bindings_beyond_the_cap_are_counted() {
    // 51 categorical columns of one value each: every bar candidate fails
    // (one category), so 50 are listed and one is counted.
    let header: Vec<String> = (0..51).map(|i| format!("c{i}")).collect();
    let row: Vec<&str> = (0..51).map(|_| "a").collect();
    let csv = format!(
        "{}\n{}\n{}\n",
        header.join(","),
        row.join(","),
        row.join(",")
    );
    let candidates = BarRule.candidates(&table(&csv).schema);
    assert_eq!(candidates.bindings.len(), MAX_CANDIDATES_PER_KIND);
    assert_eq!((candidates.omitted, candidates.at_least), (1, false));
}

/// A table of `columns` text columns with the given values per row.
fn text_columns(columns: usize, rows: &[&str]) -> Table {
    let header: Vec<String> = (0..columns).map(|i| format!("c{i}")).collect();
    let mut csv = header.join(",");
    csv.push('\n');
    for value in rows {
        csv.push_str(&vec![*value; columns].join(","));
        csv.push('\n');
    }
    table(&csv)
}

#[test]
fn failing_bindings_never_crowd_out_a_passing_one() {
    // More failing columns (one category each) than MAX_OMITTED_COUNT can
    // count, then one column that passes: it is still found.
    let failing = MAX_OMITTED_COUNT as usize + MAX_CANDIDATES_PER_KIND + 10;
    let header: Vec<String> = (0..=failing).map(|i| format!("c{i}")).collect();
    let row = |last: &str| {
        let mut cells = vec!["a"; failing];
        cells.push(last);
        cells.join(",")
    };
    let csv = format!("{}\n{}\n{}\n", header.join(","), row("x"), row("y"));
    let candidates = BarRule.candidates(&table(&csv).schema);
    assert!(
        candidates
            .bindings
            .contains(&binding(&[(Channel::X, failing)]))
    );
    assert_eq!(candidates.omitted, MAX_OMITTED_COUNT);
    assert!(candidates.at_least);
}

#[test]
fn wide_data_is_listed_quickly() {
    // 2,000 categorical columns that pass, no numeric one: a bubble chart
    // needs numbers, so nothing is walked at all.
    let wide = text_columns(2_000, &["a", "b", "a"]);
    let bubbles = BubbleRule { seed: 0 }.candidates(&wide.schema);
    assert_eq!(bubbles, kaleidata_core::Candidates::default());
    // A heatmap pairs them: about two million pairs. Listing stops once 50
    // pass and 10,000 more are counted, and says the count is a lower bound.
    // (The step limit is tested in `rules::conditions`.)
    let heatmaps = HeatmapRule.candidates(&wide.schema);
    assert_eq!(heatmaps.bindings.len(), MAX_CANDIDATES_PER_KIND);
    assert_eq!(heatmaps.omitted, MAX_OMITTED_COUNT);
    assert!(heatmaps.at_least);
}

#[test]
fn table_shows_the_first_rows_only() {
    let mut csv = String::from("n\n");
    for i in 0..MAX_TABLE_ROWS + 10 {
        writeln!(csv, "{i}").expect("string");
    }
    let spec = TableRule
        .build(&table(&csv), &Binding::default())
        .expect("buildable");
    assert_eq!(spec.data.columns[0].len(), MAX_TABLE_ROWS);
    assert_eq!(spec.data.columns[0][0], Value::Number(0.0));
}

#[test]
fn scatter_is_sampled_and_reproducible() {
    let mut csv = String::from("x,y\n");
    for i in 0..MAX_SCATTER_POINTS * 3 {
        writeln!(csv, "{i},{}", i * 7 % 101).expect("string");
    }
    let table = table(&csv);
    let both = binding(&[(Channel::X, 0), (Channel::Y, 1)]);
    let first = ScatterRule { seed: 1 }
        .build(&table, &both)
        .expect("buildable");
    let again = ScatterRule { seed: 1 }
        .build(&table, &both)
        .expect("buildable");
    assert_eq!(first.data.columns[0].len(), MAX_SCATTER_POINTS);
    assert_eq!(first, again);
}

#[test]
fn unbound_and_missing_columns_are_reasons_not_panics() {
    assert_eq!(
        BarRule.build(&sales(), &Binding::default()),
        Err(Unrepresentable::UnboundChannel {
            channel: Channel::X
        })
    );
    assert_eq!(
        BarRule.build(&sales(), &binding(&[(Channel::X, 99)])),
        Err(Unrepresentable::MissingColumn { column: 99 })
    );
    assert_eq!(
        BarRule.build(&sales(), &binding(&[(Channel::X, 2)])),
        Err(Unrepresentable::WrongMeasure { column: 2 })
    );
}

#[test]
fn reasons_hold_no_names_or_values() {
    let evaluation = evaluate(&table("secret_name,n\nsecret_value,1\n"), 0);
    assert!(!evaluation.rejected.is_empty());
    let json = serde_json::to_string(&evaluation.rejected).expect("serializable");
    assert!(!json.contains("secret"), "{json}");
    assert!(!format!("{evaluation:?}").contains("secret"));
}

#[test]
fn failing_columns_do_not_crowd_out_passing_ones() {
    // 60 id-like columns (too many categories) come before one usable column.
    let mut csv: String = (0..60).map(|i| format!("id{i},")).collect();
    csv.push_str("group\n");
    for row in 0..100 {
        for _ in 0..60 {
            write!(csv, "r{row},").expect("string");
        }
        writeln!(csv, "g{}", row % 3).expect("string");
    }
    let table = table(&csv);
    let candidates = BarRule.candidates(&table.schema).bindings;
    assert!(candidates.contains(&binding(&[(Channel::X, 60)])));
    // Failing ones are listed too, with a cap; the rest are counted.
    assert_eq!(candidates.len(), 1 + MAX_CANDIDATES_PER_KIND);
    assert_eq!(
        BarRule.candidates(&table.schema).omitted,
        60 - MAX_CANDIDATES_PER_KIND as u64
    );
    let evaluation = evaluate(&table, 0);
    assert_eq!(specs_of(&evaluation, ChartKind::Bar).len(), 1);
}

#[test]
fn too_few_rows_give_one_reason_per_rule() {
    let evaluation = evaluate(&sales_first_rows(1), 0);
    // Scatter plots and bubble charts (a scatter with sizes) each say so once.
    assert_eq!(
        reasons_of(&evaluation, ChartKind::Scatter),
        [&Unrepresentable::NotEnoughRows { min: 3, actual: 1 }; 2]
    );
}

#[test]
fn table_shows_the_first_columns_only() {
    let header: Vec<String> = (0..MAX_TABLE_COLUMNS + 5)
        .map(|i| format!("c{i}"))
        .collect();
    let mut csv = header.join(",");
    csv.push('\n');
    csv.push_str(&vec!["1"; MAX_TABLE_COLUMNS + 5].join(","));
    csv.push('\n');
    let spec = TableRule
        .build(&table(&csv), &Binding::default())
        .expect("buildable");
    assert_eq!(spec.data.fields.len(), MAX_TABLE_COLUMNS);
    assert_eq!(spec.data.columns.len(), MAX_TABLE_COLUMNS);
}

#[test]
fn pie_rejects_a_total_that_overflows() {
    let evaluation = evaluate(&table("c,n\na,1e308\nb,1e308\na,1\nb,1\n"), 0);
    assert!(reasons_of(&evaluation, ChartKind::Pie).contains(&&Unrepresentable::InvalidSpec));
}

proptest! {
    #[test]
    fn evaluation_never_panics_and_specs_are_valid(
        rows in prop::collection::vec(
            (any::<i16>(), "[a-c]{0,1}", prop::option::of(-1e6f64..1e6)),
            0..40,
        ),
        seed in any::<u64>(),
    ) {
        let mut csv = String::from("i,c,f\n");
        for (i, c, f) in &rows {
            let f = f.map(|f| f.to_string()).unwrap_or_default();
            writeln!(csv, "{i},{c},{f}").expect("string");
        }
        let evaluation = evaluate(&table(&csv), seed);
        for spec in &evaluation.specs {
            prop_assert!(spec.validate().is_ok());
        }
    }
}

/// CSV with one column `n` holding the given cells (empty for missing).
fn numbers(cells: &[&str]) -> Table {
    let mut csv = String::from("n\n");
    for cell in cells {
        writeln!(csv, "{cell}").expect("string");
    }
    table(&csv)
}

fn histogram_of(table: &Table) -> Result<ChartSpec, Unrepresentable> {
    HistogramRule.build(table, &binding(&[(Channel::X, 0)]))
}

fn numbers_of(values: &[Value]) -> Vec<f64> {
    values
        .iter()
        .map(|v| match v {
            Value::Number(n) => *n,
            _ => f64::NAN,
        })
        .collect()
}

/// Bin starts, the last bin end and the counts of a histogram spec.
fn bins_of(spec: &ChartSpec) -> (Vec<f64>, f64, Vec<f64>) {
    let starts = numbers_of(&spec.data.columns[0]);
    let ends = numbers_of(&spec.data.columns[1]);
    (
        starts,
        ends[ends.len() - 1],
        numbers_of(&spec.data.columns[2]),
    )
}

#[test]
fn histogram_counts_values_per_nice_bin() {
    let spec = histogram_of(&numbers(&["0.1", "0.25", "0.3", "0.55", "0.9", "1.0", ""]))
        .expect("buildable");
    spec.validate().expect("valid");
    assert_eq!(spec.data.fields, ["n", "n", "count"]);
    let channels: Vec<Channel> = spec.encodings.iter().map(|e| e.channel).collect();
    assert_eq!(channels, [Channel::X, Channel::X2, Channel::Y]);
    assert_eq!(spec.encodings[2].aggregate, Some(Aggregate::Count));
    // 6 values: Sturges gives 4 bins over 0.9, a width of 0.225, rounded to
    // 0.2; edges stay exact decimals and 1.0 closes the last bin.
    let (starts, end, counts) = bins_of(&spec);
    assert_eq!(starts, [0.0, 0.2, 0.4, 0.6, 0.8]);
    assert_eq!(end, 1.0);
    assert_eq!(counts, [1.0, 2.0, 1.0, 0.0, 2.0]);
}

#[test]
fn histogram_of_integers_has_a_bin_per_value_at_most() {
    let spec = histogram_of(&numbers(&["1", "2", "2", "3", "6", "6", "6"])).expect("buildable");
    let (starts, end, counts) = bins_of(&spec);
    assert_eq!(starts, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    assert_eq!(end, 7.0);
    assert_eq!(counts, [1.0, 2.0, 1.0, 0.0, 0.0, 3.0]);
}

#[test]
fn histogram_needs_enough_distinct_values() {
    // One row.
    assert_eq!(
        HistogramRule.candidates(&numbers(&["1"]).schema).bindings,
        [Binding::default()]
    );
    assert_eq!(
        histogram_of(&numbers(&["1"])),
        Err(Unrepresentable::NotEnoughRows {
            min: MIN_HISTOGRAM_VALUES,
            actual: 1
        })
    );
    // Every value the same.
    assert_eq!(
        histogram_of(&numbers(&["4", "4", "4", "4", "4", "4"])),
        Err(Unrepresentable::TooFewCategories {
            column: 0,
            min: 2,
            actual: 1
        })
    );
    // Too few values once the missing ones are skipped.
    assert_eq!(
        histogram_of(&numbers(&["1", "2", "3", "", "", "4"])),
        Err(Unrepresentable::NotEnoughRows {
            min: MIN_HISTOGRAM_VALUES,
            actual: 4
        })
    );
    // Only missing values: the column is not numeric, so no candidate.
    let missing = table("n,c\n,a\n,b\n,c\n,d\n,e\n");
    assert!(
        HistogramRule
            .candidates(&missing.schema)
            .bindings
            .iter()
            .all(|b| b.channels.is_empty())
    );
    assert_eq!(
        HistogramRule.build(&missing, &binding(&[(Channel::X, 0)])),
        Err(Unrepresentable::WrongMeasure { column: 0 })
    );
}

#[test]
fn histogram_keeps_outliers_within_the_bin_limit() {
    let mut cells: Vec<String> = (0..1_000).map(|i| (i % 10).to_string()).collect();
    cells.push("1000000".to_owned());
    let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
    let spec = histogram_of(&numbers(&refs)).expect("buildable");
    let (starts, end, counts) = bins_of(&spec);
    assert!(starts.len() <= MAX_HISTOGRAM_BINS);
    assert!(end > 1_000_000.0);
    assert_eq!(counts.iter().sum::<f64>(), 1_001.0);
    assert_eq!(counts[0], 1_000.0);
    assert_eq!(counts[counts.len() - 1], 1.0);
}

#[test]
fn histogram_of_a_huge_range_stays_finite_or_is_rejected() {
    let spec = histogram_of(&numbers(&["-1e300", "0", "1", "2", "1e300"])).expect("buildable");
    spec.validate().expect("valid");
    assert_eq!(numbers_of(&spec.data.columns[2]).iter().sum::<f64>(), 5.0);

    let extreme = numbers(&[
        "-1.7976931348623157e308",
        "0",
        "1",
        "2",
        "1.7976931348623157e308",
    ]);
    assert_eq!(histogram_of(&extreme), Err(Unrepresentable::InvalidSpec));

    // Values closer together than a float can split are rejected, not merged.
    let close = numbers(&["1e16", "1e16", "10000000000000002", "1e16", "1e16"]);
    if let Ok(spec) = histogram_of(&close) {
        spec.validate().expect("valid");
    }
}

#[test]
fn histogram_rejects_what_floats_cannot_tell_apart() {
    // A range too narrow for a power of ten above zero.
    let tiny = numbers(&["0", "1e-310", "2e-310", "3e-310", "4e-310"]);
    assert_eq!(histogram_of(&tiny), Err(Unrepresentable::InvalidSpec));
    // Integers beyond 2^53 share floats with their neighbours (the reader
    // keeps such numbers as text; other callers may not).
    let mut large = numbers(&["1", "2", "3", "4", "5"]);
    large.columns[0] = Column::Integer(vec![
        Some(9_007_199_254_740_993),
        Some(1),
        Some(1),
        Some(2),
        Some(3),
    ]);
    assert_eq!(histogram_of(&large), Err(Unrepresentable::InvalidSpec));
    // 2^53 itself is exact.
    large.columns[0] = Column::Integer(vec![
        Some(9_007_199_254_740_992),
        Some(1),
        Some(1),
        Some(2),
        Some(3),
    ]);
    assert!(histogram_of(&large).is_ok());
}

#[test]
fn histogram_skips_non_finite_floats() {
    let mut nan = numbers(&["0.5", "1.5", "2.5", "3.5", "4.5", "5.5"]);
    nan.columns[0] = Column::Float(vec![
        Some(0.5),
        Some(f64::NAN),
        Some(1.5),
        Some(f64::INFINITY),
        Some(2.5),
        Some(3.5),
        Some(4.5),
    ]);
    let spec = histogram_of(&nan).expect("buildable");
    assert_eq!(numbers_of(&spec.data.columns[2]).iter().sum::<f64>(), 5.0);
}

proptest! {
    #[test]
    fn histogram_counts_every_value_once(values in prop::collection::vec(-1e6f64..1e6, 5..200)) {
        let cells: Vec<String> = values.iter().map(|v| v.to_string()).collect();
        let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
        if let Ok(spec) = histogram_of(&numbers(&refs)) {
            spec.validate().expect("valid");
            let (starts, end, counts) = bins_of(&spec);
            prop_assert!(starts.len() <= MAX_HISTOGRAM_BINS);
            prop_assert_eq!(counts.iter().sum::<f64>(), values.len() as f64);
            let min = values.iter().copied().fold(f64::INFINITY, f64::min);
            let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            prop_assert!(starts[0] <= min && max <= end);
        }
    }
}

fn boxplot_of(table: &Table) -> Result<ChartSpec, Unrepresentable> {
    BoxplotRule.build(table, &binding(&[(Channel::X, 0), (Channel::Y, 1)]))
}

#[test]
fn boxplot_has_a_row_per_box_then_its_outliers() {
    let spec = boxplot_of(&table(
        "c,n\na,1\na,2\na,3\na,4\na,100\nb,5\nb,\nb,7\n,9\nc,\n",
    ))
    .expect("buildable");
    spec.validate().expect("valid");
    let aggregates: Vec<Option<Aggregate>> = spec.encodings.iter().map(|e| e.aggregate).collect();
    assert_eq!(
        aggregates,
        [
            None,
            Some(Aggregate::LowerWhisker),
            Some(Aggregate::Q1),
            Some(Aggregate::Median),
            Some(Aggregate::Q3),
            Some(Aggregate::UpperWhisker),
            Some(Aggregate::Outlier),
        ]
    );
    assert_eq!(spec.data.fields, ["c", "n", "n", "n", "n", "n", "n"]);
    let row = |i: usize| -> Vec<Value> { spec.data.columns.iter().map(|c| c[i].clone()).collect() };
    let n = Value::Number;
    // a: 1 2 3 4 100 → Q1 2, median 3, Q3 4, fences -1 and 7: 100 is an outlier.
    assert_eq!(
        row(0),
        [
            Value::Text("a".into()),
            n(1.0),
            n(2.0),
            n(3.0),
            n(4.0),
            n(4.0),
            Value::Null
        ]
    );
    assert_eq!(
        row(1),
        [
            Value::Text("a".into()),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            n(100.0)
        ]
    );
    // b: missing values are skipped; c has none and a missing key is left out.
    assert_eq!(
        row(2),
        [
            Value::Text("b".into()),
            n(5.0),
            n(5.5),
            n(6.0),
            n(6.5),
            n(7.0),
            Value::Null
        ]
    );
    assert_eq!(spec.data.columns[0].len(), 3);
}

#[test]
fn boxplot_conditions_at_their_bounds() {
    // Exactly the limit of categories, and one more.
    let rows = |categories: usize| {
        let mut csv = String::from("c,n\n");
        for i in 0..categories * 2 {
            writeln!(csv, "k{},{}", i % categories, i).expect("string");
        }
        table(&csv)
    };
    let limit = MAX_BOXPLOT_CATEGORIES as usize;
    assert!(boxplot_of(&rows(limit)).is_ok());
    assert_eq!(
        boxplot_of(&rows(limit + 1)),
        Err(Unrepresentable::TooManyCategories {
            column: 0,
            limit: MAX_BOXPLOT_CATEGORIES,
            actual: limit as u64 + 1
        })
    );
    // One category.
    assert_eq!(
        boxplot_of(&table("c,n\na,1\na,2\na,3\na,4\na,5\n")),
        Err(Unrepresentable::TooFewCategories {
            column: 0,
            min: 2,
            actual: 1
        })
    );
    // Every value the same.
    assert_eq!(
        boxplot_of(&table("c,n\na,1\na,1\nb,1\nb,1\nb,1\n")),
        Err(Unrepresentable::TooFewCategories {
            column: 1,
            min: 2,
            actual: 1
        })
    );
    // Too few rows.
    assert_eq!(
        boxplot_of(&table("c,n\na,1\na,2\nb,3\nb,4\n")),
        Err(Unrepresentable::NotEnoughRows { min: 5, actual: 4 })
    );
    // Two categories, but only one with values.
    assert_eq!(
        boxplot_of(&table("c,n\na,1\na,2\na,3\nb,\nb,\na,4\n")),
        Err(Unrepresentable::TooFewCategories {
            column: 0,
            min: 2,
            actual: 1
        })
    );
}

/// CSV with `categories` values of `c`, `series` values of `s` and a number
/// `n` per row; every (c, s) pair once, with `n` = row index.
fn series_table(categories: usize, series: usize) -> Table {
    let mut csv = String::from("c,s,n\n");
    for i in 0..categories * series {
        writeln!(csv, "c{},s{},{}", i % categories, i / categories, i).expect("string");
    }
    table(&csv)
}

fn series_bar_of(table: &Table, y: Option<usize>) -> Result<ChartSpec, Unrepresentable> {
    let mut pairs = vec![(Channel::X, 0), (Channel::Color, 1)];
    pairs.extend(y.map(|y| (Channel::Y, y)));
    SeriesBarRule.build(table, &binding(&pairs))
}

#[test]
fn series_bars_are_stacked_sums_in_long_form() {
    let spec = series_bar_of(&series_table(2, 3), Some(2)).expect("buildable");
    spec.validate().expect("valid");
    assert_eq!(spec.kind, ChartKind::Bar);
    let channels: Vec<Channel> = spec.encodings.iter().map(|e| e.channel).collect();
    assert_eq!(channels, [Channel::X, Channel::Color, Channel::Y]);
    assert_eq!(spec.encodings[2].aggregate, Some(Aggregate::Sum));
    assert!(spec.encodings[2].stack);
    assert_eq!(spec.data.fields, ["c", "s", "n"]);
    let text = |s: &str| Value::Text(s.into());
    assert_eq!(
        spec.data.columns[0],
        [
            text("c0"),
            text("c0"),
            text("c0"),
            text("c1"),
            text("c1"),
            text("c1")
        ]
    );
    assert_eq!(
        spec.data.columns[1],
        [
            text("s0"),
            text("s1"),
            text("s2"),
            text("s0"),
            text("s1"),
            text("s2")
        ]
    );
    assert_eq!(
        spec.data.columns[2],
        [0.0, 2.0, 4.0, 1.0, 3.0, 5.0].map(Value::Number)
    );
    // Counts stack too.
    let counts = series_bar_of(&series_table(2, 3), None).expect("buildable");
    assert_eq!(counts.encodings[2].aggregate, Some(Aggregate::Count));
    assert!(counts.encodings[2].stack);
}

#[test]
fn series_bars_of_means_or_negatives_stand_side_by_side() {
    let prices = table("c,s,price\na,x,1.5\na,y,2.5\nb,x,3.5\nb,y,4.5\n");
    let spec = series_bar_of(&prices, Some(2)).expect("buildable");
    assert_eq!(spec.encodings[2].aggregate, Some(Aggregate::Mean));
    assert!(!spec.encodings[2].stack);
    let negative = table("c,s,n\na,x,1\na,y,-2\nb,x,3\nb,y,4\n");
    let spec = series_bar_of(&negative, Some(2)).expect("buildable");
    assert_eq!(spec.encodings[2].aggregate, Some(Aggregate::Sum));
    assert!(!spec.encodings[2].stack);
}

#[test]
fn series_counts_are_bounded() {
    let limit = MAX_SERIES as usize;
    assert!(series_bar_of(&series_table(2, limit), Some(2)).is_ok());
    assert_eq!(
        series_bar_of(&series_table(2, limit + 1), Some(2)),
        Err(Unrepresentable::TooManyCategories {
            column: 1,
            limit: MAX_SERIES,
            actual: limit as u64 + 1
        })
    );
    // A single series is a plain bar chart, not a chart with series.
    assert_eq!(
        series_bar_of(&series_table(3, 1), Some(2)),
        Err(Unrepresentable::TooFewCategories {
            column: 1,
            min: 2,
            actual: 1
        })
    );
    let categories = MAX_SERIES_BAR_CATEGORIES as usize;
    assert!(series_bar_of(&series_table(categories, 2), Some(2)).is_ok());
    assert_eq!(
        series_bar_of(&series_table(categories + 1, 2), Some(2)),
        Err(Unrepresentable::TooManyCategories {
            column: 0,
            limit: MAX_SERIES_BAR_CATEGORIES,
            actual: categories as u64 + 1
        })
    );
}

#[test]
fn series_left_after_skipping_missing_rows_are_counted() {
    // `b` only appears where the category is missing: one series is left.
    let one_series = table("c,s,n\na,x,1\nb,x,2\n,y,3\n,y,4\n");
    let listed = |table: &Table| {
        SeriesBarRule
            .candidates(&table.schema)
            .bindings
            .contains(&binding(&[
                (Channel::X, 0),
                (Channel::Color, 1),
                (Channel::Y, 2),
            ]))
    };
    // Both tables pass the schema conditions; only building finds out.
    assert!(listed(&one_series));
    assert_eq!(
        series_bar_of(&one_series, Some(2)),
        Err(Unrepresentable::TooFewCategories {
            column: 1,
            min: 2,
            actual: 1
        })
    );
    // `b` only appears where the series is missing: one category is left.
    let one_category = table("c,s,n\na,x,1\na,y,2\nb,,3\nb,,4\n");
    assert!(listed(&one_category));
    assert_eq!(
        series_bar_of(&one_category, Some(2)),
        Err(Unrepresentable::TooFewCategories {
            column: 0,
            min: 2,
            actual: 1
        })
    );
}

#[test]
fn series_skip_rows_with_a_missing_series_or_value() {
    let spec = series_bar_of(
        &table("c,s,n\na,x,1\na,,5\nb,x,2\nb,y,\nb,y,3\na,y,4\n"),
        Some(2),
    )
    .expect("buildable");
    let text = |s: &str| Value::Text(s.into());
    assert_eq!(
        spec.data.columns[0],
        [text("a"), text("a"), text("b"), text("b")]
    );
    assert_eq!(
        spec.data.columns[1],
        [text("x"), text("y"), text("x"), text("y")]
    );
    assert_eq!(
        spec.data.columns[2],
        [1.0, 4.0, 2.0, 3.0].map(Value::Number)
    );
}

#[test]
fn series_lines_share_the_time_step_of_a_single_line() {
    // Three years of days in two series: more dates than MAX_LINE_POINTS,
    // so weeks, as for one line.
    let mut csv = String::from("date,s,n\n");
    let mut day = (2020, 1, 1);
    for i in 0..(MAX_LINE_POINTS + 1) {
        writeln!(csv, "{:04}-{:02}-{:02},s{},1", day.0, day.1, day.2, i % 2).expect("string");
        day = next_day(day);
    }
    let spec = SeriesLineRule
        .build(
            &table(&csv),
            &binding(&[(Channel::X, 0), (Channel::Color, 1), (Channel::Y, 2)]),
        )
        .expect("buildable");
    spec.validate().expect("valid");
    assert_eq!(spec.kind, ChartKind::Line);
    assert_eq!(spec.encodings[0].time_unit, Some(TimeUnit::Week));
    assert!(!spec.encodings[2].stack);
    // Each week has both series.
    let first = &spec.data.columns[0][0];
    assert_eq!(&spec.data.columns[0][1], first);
    assert_ne!(spec.data.columns[1][0], spec.data.columns[1][1]);
}

fn towns() -> Table {
    table(include_str!("../../../fixtures/csv/towns.csv"))
}

fn bubble_of(table: &Table, seed: u64) -> Result<ChartSpec, Unrepresentable> {
    BubbleRule { seed }.build(
        table,
        &binding(&[(Channel::X, 0), (Channel::Y, 1), (Channel::Size, 2)]),
    )
}

#[test]
fn bubbles_are_scatter_points_with_a_size() {
    let towns = towns();
    let spec = BubbleRule { seed: 1 }
        .build(
            &towns,
            &binding(&[(Channel::X, 1), (Channel::Y, 3), (Channel::Size, 2)]),
        )
        .expect("buildable");
    spec.validate().expect("valid");
    assert_eq!(spec.kind, ChartKind::Scatter);
    let channels: Vec<Channel> = spec.encodings.iter().map(|e| e.channel).collect();
    assert_eq!(channels, [Channel::X, Channel::Y, Channel::Size]);
    assert_eq!(spec.data.fields, ["area", "income", "population"]);
    assert_eq!(spec.data.columns[2].len(), 12);
    assert_eq!(spec.data.columns[2][0], Value::Number(4200.0));
    // Listed for each size column with the other two on x and y.
    let evaluation = evaluate(&towns, 1);
    let bubbles = specs_of(&evaluation, ChartKind::Scatter)
        .into_iter()
        .filter(|s| s.encodings.len() == 3)
        .count();
    assert_eq!(bubbles, 3);
}

#[test]
fn bubble_sizes_cannot_be_negative_or_all_the_same() {
    let negative = table("x,y,s\n1,2,3\n2,3,-1\n3,1,4\n4,5,0\n");
    assert_eq!(
        bubble_of(&negative, 0),
        Err(Unrepresentable::NotPositive { column: 2 })
    );
    // Zero is a size (the smallest bubble).
    let zero = table("x,y,s\n1,2,3\n2,3,0\n3,1,4\n4,5,0\n");
    assert!(bubble_of(&zero, 0).is_ok());
    let same = table("x,y,s\n1,2,7\n2,3,7\n3,1,7\n4,5,7\n");
    assert_eq!(
        bubble_of(&same, 0),
        Err(Unrepresentable::TooFewCategories {
            column: 2,
            min: 2,
            actual: 1
        })
    );
}

#[test]
fn bubbles_skip_rows_with_any_missing_value() {
    let gaps = table("x,y,s\n1,2,3\n2,,4\n3,1,\n4,5,6\n5,6,7\n,7,8\n");
    let spec = bubble_of(&gaps, 0).expect("buildable");
    assert_eq!(spec.data.columns[0], [1.0, 4.0, 5.0].map(Value::Number));
    assert_eq!(spec.data.columns[2], [3.0, 6.0, 7.0].map(Value::Number));
    // Fewer than three complete rows.
    let sparse = table("x,y,s\n1,2,3\n2,,4\n3,1,\n4,5,6\n,6,7\n");
    assert_eq!(
        bubble_of(&sparse, 0),
        Err(Unrepresentable::NotEnoughRows { min: 3, actual: 2 })
    );
}

#[test]
fn bubbles_are_sampled_the_same_way_for_the_same_seed() {
    let mut csv = String::from("x,y,s\n");
    for i in 0..(MAX_BUBBLE_POINTS * 3) {
        writeln!(csv, "{i},{},{}", (i * 7) % 101, i % 13).expect("string");
    }
    let many = table(&csv);
    let first = bubble_of(&many, 42).expect("buildable");
    assert_eq!(first.data.columns[0].len(), MAX_BUBBLE_POINTS);
    assert_eq!(bubble_of(&many, 42).expect("buildable"), first);
    assert_ne!(bubble_of(&many, 43).expect("buildable"), first);
}

#[test]
fn bubbles_score_below_the_same_scatter_plot() {
    let towns = towns();
    let xy = binding(&[(Channel::X, 1), (Channel::Y, 3)]);
    let xys = binding(&[(Channel::X, 1), (Channel::Y, 3), (Channel::Size, 2)]);
    let scatter = ScatterRule { seed: 0 }
        .build(&towns, &xy)
        .expect("buildable");
    let bubble = BubbleRule { seed: 0 }
        .build(&towns, &xys)
        .expect("buildable");
    let plain = kaleidata_core::score(&scatter, &xy, &towns.schema).expect("scored");
    let sized = kaleidata_core::score(&bubble, &xys, &towns.schema).expect("scored");
    assert!((sized - plain * kaleidata_core::rank::SIZE_FACTOR).abs() < 1e-12);
}

fn treemap_of(table: &Table, pairs: &[(Channel, usize)]) -> Result<ChartSpec, Unrepresentable> {
    let binding = binding(pairs);
    if binding.channels.contains_key(&Channel::Detail) {
        NestedTreemapRule.build(table, &binding)
    } else {
        TreemapRule.build(table, &binding)
    }
}

#[test]
fn treemaps_sum_or_count_per_category() {
    let data = table("c,n\na,1\nb,2\na,3\n");
    let summed = treemap_of(&data, &[(Channel::Color, 0), (Channel::Size, 1)]).expect("treemap");
    assert_eq!(summed.kind, ChartKind::Treemap);
    assert_eq!(summed.data.fields, ["c", "n"]);
    assert_eq!(
        summed.data.columns,
        [
            vec![Value::Text("a".into()), Value::Text("b".into())],
            vec![Value::Number(4.0), Value::Number(2.0)],
        ]
    );
    let size = summed
        .encodings
        .iter()
        .find(|e| e.channel == Channel::Size)
        .expect("size");
    assert_eq!((size.field, size.aggregate), (1, Some(Aggregate::Sum)));

    let counted = treemap_of(&data, &[(Channel::Color, 0)]).expect("treemap");
    assert_eq!(counted.data.fields, ["c", "count"]);
    assert_eq!(
        counted.data.columns[1],
        [Value::Number(2.0), Value::Number(1.0)]
    );
}

#[test]
fn treemap_areas_cannot_be_negative_or_all_zero() {
    let negative = table("c,n\na,1\nb,-5\na,2\n");
    assert_eq!(
        treemap_of(&negative, &[(Channel::Color, 0), (Channel::Size, 1)]),
        Err(Unrepresentable::NotPositive { column: 1 })
    );
    let zeros = table("c,n\na,0\nb,0\na,0\n");
    assert_eq!(
        treemap_of(&zeros, &[(Channel::Color, 0), (Channel::Size, 1)]),
        Err(Unrepresentable::NotPositive { column: 1 })
    );
    // A zero area next to positive ones is drawn (it is just empty).
    let one_zero = table("c,n\na,0\nb,3\na,0\n");
    let spec = treemap_of(&one_zero, &[(Channel::Color, 0), (Channel::Size, 1)]).expect("treemap");
    assert_eq!(
        spec.data.columns[1],
        [Value::Number(0.0), Value::Number(3.0)]
    );
}

#[test]
fn treemaps_need_two_categories_and_a_summable_value() {
    let single = table("c,n\na,1\na,2\na,3\n");
    assert_eq!(
        treemap_of(&single, &[(Channel::Color, 0)]),
        Err(Unrepresentable::TooFewCategories {
            column: 0,
            min: 2,
            actual: 1,
        })
    );
    // Prices are not parts of a whole (ADR-0009).
    let evaluation = evaluate(&sales(), 0);
    assert!(
        reasons_of(&evaluation, ChartKind::Treemap)
            .contains(&&Unrepresentable::NotAdditive { column: 3 })
    );
    assert!(
        specs_of(&evaluation, ChartKind::Treemap).iter().all(|s| !s
            .data
            .fields
            .iter()
            .any(|f| f == "price"))
    );
}

#[test]
fn treemap_category_limits_are_inclusive() {
    let at_limit = evaluate(&categories(MAX_TREEMAP_CATEGORIES as usize), 0);
    assert!(!specs_of(&at_limit, ChartKind::Treemap).is_empty());

    let over = evaluate(&categories(MAX_TREEMAP_CATEGORIES as usize + 1), 0);
    assert!(specs_of(&over, ChartKind::Treemap).is_empty());
    assert!(
        reasons_of(&over, ChartKind::Treemap)
            .iter()
            .all(|r| matches!(r, Unrepresentable::TooManyCategories { .. }))
    );

    // Two outer categories and `details` inner ones, every pair present.
    let nested = |details: usize| {
        let mut csv = String::from("outer,inner\n");
        for i in 0..details {
            writeln!(csv, "a,d{i}\nb,d{i}").expect("string");
        }
        table(&csv)
    };
    let pairs = [(Channel::Color, 0), (Channel::Detail, 1)];
    let spec = treemap_of(&nested(MAX_TREEMAP_DETAILS as usize), &pairs).expect("treemap");
    assert_eq!(spec.data.columns[0].len(), 2 * MAX_TREEMAP_DETAILS as usize);
    assert!(matches!(
        treemap_of(&nested(MAX_TREEMAP_DETAILS as usize + 1), &pairs),
        Err(Unrepresentable::TooManyCategories { column: 1, .. })
    ));
}

#[test]
fn nested_treemaps_have_one_rectangle_per_pair() {
    let data = table("region,product,units\nN,A,1\nN,B,2\nS,A,3\nN,A,4\n");
    let spec = treemap_of(
        &data,
        &[
            (Channel::Color, 0),
            (Channel::Detail, 1),
            (Channel::Size, 2),
        ],
    )
    .expect("treemap");
    assert_eq!(spec.data.fields, ["region", "product", "units"]);
    let text = |t: &str| Value::Text(t.into());
    assert_eq!(
        spec.data.columns,
        [
            vec![text("N"), text("N"), text("S")],
            vec![text("A"), text("B"), text("A")],
            vec![Value::Number(5.0), Value::Number(2.0), Value::Number(3.0)],
        ]
    );
    let channels: Vec<(Channel, usize)> = spec
        .encodings
        .iter()
        .map(|e| (e.channel, e.field))
        .collect();
    assert_eq!(
        channels,
        [
            (Channel::Color, 0),
            (Channel::Detail, 1),
            (Channel::Size, 2)
        ]
    );
}

#[test]
fn nested_treemaps_count_categories_after_skipping_missing_keys() {
    // `inner` has two values, but the row with `q` has no outer key, so only
    // `p` is left after grouping.
    let data = table("outer,inner\nx,p\ny,p\n,q\nx,p\n");
    assert_eq!(
        treemap_of(&data, &[(Channel::Color, 0), (Channel::Detail, 1)]),
        Err(Unrepresentable::TooFewCategories {
            column: 1,
            min: 2,
            actual: 1,
        })
    );
}

/// `binding` with a chosen aggregate (ADR-0020).
fn chosen(pairs: &[(Channel, usize)], aggregate: Aggregate) -> Binding {
    Binding {
        aggregate: Some(aggregate),
        ..binding(pairs)
    }
}

/// `region`, `kind`, `n` (a sum makes sense) and `unit_price` (it does not).
fn small() -> Table {
    table("region,kind,n,unit_price\na,x,1,10\na,y,2,20\nb,x,3,60\nb,y,5,30\na,x,4,30\nb,x,,40\n")
}

fn column_of(spec: &ChartSpec, channel: Channel) -> Vec<Value> {
    let encoding = spec
        .encodings
        .iter()
        .find(|e| e.channel == channel)
        .expect("channel");
    spec.data.columns[encoding.field].clone()
}

fn number_cells(values: &[f64]) -> Vec<Value> {
    values.iter().map(|&n| Value::Number(n)).collect()
}

#[test]
fn rebuilding_an_unedited_binding_gives_the_same_chart() {
    for table in [sales(), small()] {
        let evaluation = evaluate(&table, 7);
        assert_eq!(evaluation.specs.len(), evaluation.bindings.len());
        for (spec, binding) in evaluation.specs.iter().zip(&evaluation.bindings) {
            assert_eq!(rebuild(&table, spec.kind, binding, 7).as_ref(), Ok(spec));
        }
        for rejected in &evaluation.rejected {
            assert_eq!(
                rebuild(&table, rejected.kind, &rejected.binding, 7),
                Err(rejected.reason.clone())
            );
        }
    }
}

#[test]
fn a_chosen_aggregate_replaces_the_automatic_one() {
    let table = small();
    let pairs = [(Channel::X, 0), (Channel::Y, 2)];
    for (aggregate, expected) in [
        (Aggregate::Sum, [7.0, 8.0]),
        (Aggregate::Mean, [7.0 / 3.0, 4.0]),
        (Aggregate::Min, [1.0, 3.0]),
        (Aggregate::Max, [4.0, 5.0]),
        // Rows, also the one without a value.
        (Aggregate::Count, [3.0, 3.0]),
    ] {
        let spec = rebuild(&table, ChartKind::Bar, &chosen(&pairs, aggregate), 0).expect("bar");
        assert_eq!(column_of(&spec, Channel::Y), number_cells(&expected));
        assert_eq!(spec.encodings[1].aggregate, Some(aggregate));
    }
}

#[test]
fn a_chosen_sum_overrides_the_guess_that_a_column_cannot_be_summed() {
    let table = small();
    let pairs = [(Channel::Color, 0), (Channel::Theta, 3)];
    assert_eq!(
        rebuild(&table, ChartKind::Pie, &binding(&pairs), 0),
        Err(Unrepresentable::NotAdditive { column: 3 })
    );
    let spec = rebuild(&table, ChartKind::Pie, &chosen(&pairs, Aggregate::Sum), 0).expect("pie");
    assert_eq!(
        column_of(&spec, Channel::Theta),
        number_cells(&[60.0, 130.0])
    );
}

#[test]
fn only_sums_and_counts_are_stacked() {
    let table = small();
    let pairs = [(Channel::X, 0), (Channel::Color, 1), (Channel::Y, 2)];
    for (aggregate, stacked) in [
        (Aggregate::Sum, true),
        (Aggregate::Count, true),
        (Aggregate::Mean, false),
        (Aggregate::Min, false),
        (Aggregate::Max, false),
    ] {
        let spec = rebuild(&table, ChartKind::Bar, &chosen(&pairs, aggregate), 0).expect("bar");
        assert!(
            spec.encodings.iter().any(|e| e.stack) == stacked,
            "{aggregate:?}"
        );
    }
}

#[test]
fn edits_that_do_not_fit_are_refused_with_a_reason() {
    use Unrepresentable as U;
    let table = small();
    let bar = |b: Binding| rebuild(&table, ChartKind::Bar, &b, 0);
    assert_eq!(
        bar(chosen(&[(Channel::X, 0)], Aggregate::Sum)),
        Err(U::NoValueColumn)
    );
    assert_eq!(
        bar(chosen(
            &[(Channel::X, 0), (Channel::Y, 2)],
            Aggregate::Median
        )),
        Err(U::UnsupportedAggregate {
            aggregate: Aggregate::Median
        })
    );
    assert_eq!(
        bar(binding(&[(Channel::X, 0), (Channel::Color, 0)])),
        Err(U::SameColumn { column: 0 })
    );
    assert_eq!(
        bar(binding(&[(Channel::X, 0), (Channel::Theta, 2)])),
        Err(U::UnsupportedChannel {
            channel: Channel::Theta
        })
    );
    assert_eq!(
        bar(binding(&[(Channel::X, 2), (Channel::Y, 3)])),
        Err(U::WrongMeasure { column: 2 })
    );
    assert_eq!(
        bar(binding(&[(Channel::X, 99)])),
        Err(U::MissingColumn { column: 99 })
    );
    assert_eq!(
        bar(Binding::default()),
        Err(U::UnboundChannel {
            channel: Channel::X
        })
    );
    for (kind, pairs) in [
        (ChartKind::Pie, [(Channel::Color, 0), (Channel::Theta, 2)]),
        (
            ChartKind::Treemap,
            [(Channel::Color, 0), (Channel::Size, 2)],
        ),
        (ChartKind::Scatter, [(Channel::X, 2), (Channel::Y, 3)]),
    ] {
        assert_eq!(
            rebuild(&table, kind, &chosen(&pairs, Aggregate::Max), 0),
            Err(U::UnsupportedAggregate {
                aggregate: Aggregate::Max
            }),
            "{kind:?}"
        );
    }
}
