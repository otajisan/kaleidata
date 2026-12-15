//! Aggregation and sampling before charting.

use std::time::Instant;

use kaleidata_core::limits::MAX_SCATTER_POINTS;
use kaleidata_core::{
    Aggregate, DelimitedOptions, Table, Unrepresentable, Value, group_by, group_by2, infer,
    read_delimited, sample_rows,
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

fn text(s: &str) -> Value {
    Value::Text(s.to_owned())
}

fn sales() -> Table {
    table(include_str!("../../../fixtures/csv/sales.csv"))
}

#[test]
fn counts_rows_per_category_in_key_order() {
    let grouped = group_by(&sales(), 1, None, Aggregate::Count).expect("groupable");
    assert_eq!(
        grouped.keys,
        [text("Apple"), text("Banana"), text("Cherry")]
    );
    assert_eq!(
        grouped.values,
        [Value::Number(2.0), Value::Number(2.0), Value::Number(2.0)]
    );
    assert_eq!(grouped.skipped, 0);
}

#[test]
fn sums_means_and_extremes() {
    let table = sales();
    let sum = group_by(&table, 0, Some(2), Aggregate::Sum).expect("groupable");
    assert_eq!(sum.keys[1], text("North"));
    assert_eq!(sum.values[1], Value::Number(30.0));
    let mean = group_by(&table, 0, Some(3), Aggregate::Mean).expect("groupable");
    assert_eq!(mean.values[1], Value::Number((1.5 + 0.25) / 2.0));
    let min = group_by(&table, 0, Some(2), Aggregate::Min).expect("groupable");
    let max = group_by(&table, 0, Some(2), Aggregate::Max).expect("groupable");
    assert_eq!(
        (&min.values[1], &max.values[1]),
        (&Value::Number(12.0), &Value::Number(18.0))
    );
}

#[test]
fn missing_keys_are_skipped_and_empty_groups_are_null() {
    let table = table("k,v\na,1\n,2\nb,\na,3\n");
    let grouped = group_by(&table, 0, Some(1), Aggregate::Sum).expect("groupable");
    assert_eq!(grouped.keys, [text("a"), text("b")]);
    assert_eq!(grouped.values, [Value::Number(4.0), Value::Null]);
    assert_eq!(grouped.skipped, 1);
    let count = group_by(&table, 0, None, Aggregate::Count).expect("groupable");
    assert_eq!(count.values, [Value::Number(2.0), Value::Number(1.0)]);
}

#[test]
fn numeric_and_date_keys_sort_naturally() {
    let table = table("n,d\n10,2024-01-10\n9,2024-01-09\n-1,2023-12-31\n10,2024-01-10\n");
    let by_number = group_by(&table, 0, None, Aggregate::Count).expect("groupable");
    assert_eq!(
        by_number.keys,
        [Value::Number(-1.0), Value::Number(9.0), Value::Number(10.0)]
    );
    let by_date = group_by(&table, 1, None, Aggregate::Count).expect("groupable");
    assert_eq!(
        by_date.keys,
        [text("2023-12-31"), text("2024-01-09"), text("2024-01-10")]
    );
}

#[test]
fn groups_by_two_columns() {
    let grouped = group_by2(&sales(), 0, 1, Some(2), Aggregate::Sum).expect("groupable");
    assert_eq!(grouped.x.len(), 6);
    assert_eq!(grouped.x[0], text("East"));
    assert_eq!(grouped.y[0], text("Cherry"));
    assert_eq!(grouped.values[0], Value::Number(30.0));
}

#[test]
fn wrong_columns_are_explained() {
    let table = sales();
    assert_eq!(
        group_by(&table, 9, None, Aggregate::Count),
        Err(Unrepresentable::MissingColumn { column: 9 })
    );
    assert_eq!(
        group_by(&table, 0, Some(1), Aggregate::Sum),
        Err(Unrepresentable::NotNumeric { column: 1 })
    );
    assert_eq!(
        group_by(&table, 0, None, Aggregate::Mean),
        Err(Unrepresentable::NoValueColumn)
    );
}

#[test]
fn empty_table_groups_to_nothing() {
    let table = table("k,v\n");
    let grouped = group_by(&table, 0, Some(1), Aggregate::Count).expect("groupable");
    assert!(grouped.keys.is_empty() && grouped.values.is_empty());
    assert!(
        sample_rows(&table, &[0, 1], 10, 1)
            .expect("sampleable")
            .is_empty()
    );
}

#[test]
fn sampling_is_deterministic_bounded_and_skips_incomplete_rows() {
    let mut csv = String::from("x,y\n");
    for i in 0..1_000 {
        if i % 10 == 0 {
            csv.push_str(&format!("{i},\n"));
        } else {
            csv.push_str(&format!("{i},{}\n", i * 2));
        }
    }
    let table = table(&csv);
    let a = sample_rows(&table, &[0, 1], 100, 42).expect("sampleable");
    let b = sample_rows(&table, &[0, 1], 100, 42).expect("sampleable");
    let c = sample_rows(&table, &[0, 1], 100, 43).expect("sampleable");
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.len(), 100);
    assert!(a.windows(2).all(|w| w[0] < w[1]));
    assert!(a.iter().all(|row| row % 10 != 0));
    // Fewer complete rows than the limit: all of them, in order.
    let all = sample_rows(&table, &[0, 1], 10_000, 42).expect("sampleable");
    assert_eq!(all.len(), 900);
}

#[test]
fn large_data_is_fast() {
    let mut csv = String::from("category,value,x\n");
    for i in 0..100_000 {
        csv.push_str(&format!("c{},{}.5,{}\n", i % 40, i % 997, i));
    }
    let table = table(&csv);
    let start = Instant::now();
    let grouped = group_by(&table, 0, Some(1), Aggregate::Mean).expect("groupable");
    let sample = sample_rows(&table, &[1, 2], MAX_SCATTER_POINTS, 7).expect("sampleable");
    let elapsed = start.elapsed();
    assert_eq!(grouped.keys.len(), 40);
    assert_eq!(sample.len(), MAX_SCATTER_POINTS);
    // Generous bound for slow CI machines and debug builds.
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}

proptest! {
    #[test]
    fn counts_add_up_to_rows(keys in proptest::collection::vec(proptest::option::of(0u8..5), 0..60)) {
        let csv = std::iter::once("k".to_owned())
            .chain(keys.iter().map(|k| k.map_or(String::new(), |k| format!("k{k}"))))
            .collect::<Vec<_>>()
            .join("\n");
        let raw = read_delimited(&csv, &DelimitedOptions { delimiter: None, has_header: Some(true) });
        if let Ok(raw) = raw {
            let table = infer(&raw.table);
            let grouped = group_by(&table, 0, None, Aggregate::Count).expect("groupable");
            let total: f64 = grouped.values.iter().map(|v| match v { Value::Number(n) => *n, _ => 0.0 }).sum();
            prop_assert_eq!(total as u64 + grouped.skipped as u64, table.schema.row_count);
        }
    }

    #[test]
    fn samples_are_unique_sorted_and_bounded(rows in 0usize..300, limit in 0usize..50, seed in any::<u64>()) {
        let csv = std::iter::once("x".to_owned()).chain((0..rows).map(|i| i.to_string())).collect::<Vec<_>>().join("\n");
        let raw = read_delimited(&csv, &DelimitedOptions { delimiter: None, has_header: Some(true) }).expect("readable");
        let table = infer(&raw.table);
        let sample = sample_rows(&table, &[0], limit, seed).expect("sampleable");
        prop_assert_eq!(sample.len(), limit.min(rows));
        prop_assert!(sample.windows(2).all(|w| w[0] < w[1]));
        prop_assert!(sample.iter().all(|&r| r < rows));
    }
}
