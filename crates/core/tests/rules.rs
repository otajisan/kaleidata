//! The six basic chart rules and the evaluation of every candidate.

use std::fmt::Write as _;

use kaleidata_core::limits::{
    MAX_BAR_CATEGORIES, MAX_CANDIDATES_PER_KIND, MAX_LINE_POINTS, MAX_PIE_SLICES,
    MAX_SCATTER_POINTS, MAX_TABLE_COLUMNS, MAX_TABLE_ROWS,
};
use kaleidata_core::rules::{BarRule, HeatmapRule, LineRule, PieRule, ScatterRule, TableRule};
use kaleidata_core::{
    Aggregate, Binding, Channel, ChartKind, ChartRule, ChartSpec, DelimitedOptions, Evaluation,
    Table, TimeUnit, Unrepresentable, Value, evaluate, infer, read_delimited,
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
    // no price pies (ADR-0009).
    assert_eq!(
        gallery(&evaluation),
        [
            "Table region,product,units,price,date",
            "Bar region,units",
            "Line date,units",
            "Bar region,price",
            "Line date,price",
            "Scatter units,price",
            "Pie region,units",
            "Bar region,count",
            "Pie region,count",
            "Bar product,units",
            "Pie product,units",
            "Bar product,price",
            "Heatmap region,product,count",
            "Line date,count",
            "Pie product,count",
            "Bar product,count",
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
    assert_eq!(kinds, [ChartKind::Table, ChartKind::Bar, ChartKind::Pie]);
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
    let heatmaps = HeatmapRule.candidates(&schema);
    assert_eq!(heatmaps, [binding(&[(Channel::X, 0), (Channel::Y, 1)])]);
    let scatters = ScatterRule { seed: 0 }.candidates(&schema);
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
    let schema = table(&csv).schema;
    // 40 columns give 780 pairs.
    assert_eq!(
        ScatterRule { seed: 0 }.candidates(&schema).len(),
        MAX_CANDIDATES_PER_KIND
    );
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
    let candidates = BarRule.candidates(&table.schema);
    assert!(candidates.contains(&binding(&[(Channel::X, 60)])));
    // Failing ones are listed too, with a cap.
    assert_eq!(candidates.len(), 1 + MAX_CANDIDATES_PER_KIND);
    let evaluation = evaluate(&table, 0);
    assert_eq!(specs_of(&evaluation, ChartKind::Bar).len(), 1);
}

#[test]
fn too_few_rows_give_one_reason_per_kind() {
    let evaluation = evaluate(&sales_first_rows(1), 0);
    assert_eq!(
        reasons_of(&evaluation, ChartKind::Scatter),
        [&Unrepresentable::NotEnoughRows { min: 3, actual: 1 }]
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
