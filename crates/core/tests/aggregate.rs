//! Aggregation and sampling before charting.

use std::time::Instant;

use std::fmt::Write as _;

use kaleidata_core::limits::{MAX_LINE_POINTS, MAX_SCATTER_POINTS};
use kaleidata_core::{
    Aggregate, DelimitedOptions, Table, TimeUnit, Unrepresentable, Value, group_by, group_by_time,
    group_by2, group_over_time, group_values, infer, is_additive, read_delimited, sample_rows,
    time_steps,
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
    infer(raw.table)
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
            let table = infer(raw.table);
            let grouped = group_by(&table, 0, None, Aggregate::Count).expect("groupable");
            let total: f64 = grouped.values.iter().map(|v| match v { Value::Number(n) => *n, _ => 0.0 }).sum();
            prop_assert_eq!(total as u64 + grouped.skipped as u64, table.schema.row_count);
        }
    }

    #[test]
    fn grouped_values_match_a_sort_of_pairs(
        rows in proptest::collection::vec((proptest::option::of(0u8..6), proptest::option::of(-20i8..20)), 0..80),
    ) {
        // Halves test the float order; -20 stands for "-0", which reads as 0.
        let number = |v: i8| if v == -20 { ("-0".to_owned(), 0.0) } else { let v = f64::from(v) / 2.0; (v.to_string(), v) };
        // The first row has no key, so it is left out, but makes `v` numeric
        // even when every other value is missing.
        let csv = ["k,v".to_owned(), ",0.5".to_owned()]
            .into_iter()
            .chain(rows.iter().map(|(k, v)| {
                let k = k.map_or(String::new(), |k| format!("k{k}"));
                let v = v.map_or(String::new(), |v| number(v).0);
                format!("{k},{v}")
            }))
            .collect::<Vec<_>>()
            .join("\n");
        let table = table(&csv);
        let grouped = group_values(&table, 0, 1).expect("numeric");
        let mut pairs: Vec<(String, f64)> = rows
            .iter()
            .filter_map(|&(k, v)| Some((format!("k{}", k?), number(v?).1)))
            .collect();
        pairs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut keys: Vec<Value> = pairs.iter().map(|(k, _)| text(k)).collect();
        keys.dedup();
        let values: Vec<f64> = pairs.iter().map(|&(_, v)| v).collect();
        prop_assert_eq!(&grouped.keys, &keys);
        prop_assert_eq!(&grouped.values, &values);
        prop_assert!(grouped.values.iter().all(|v| v.is_sign_positive() || *v != 0.0));
        prop_assert_eq!(grouped.ends.len(), keys.len());
        for (index, key) in keys.iter().enumerate() {
            let group: Vec<f64> = pairs.iter().filter(|(k, _)| text(k) == *key).map(|&(_, v)| v).collect();
            prop_assert_eq!(grouped.group(index), Some(&group[..]));
        }
    }

    #[test]
    fn samples_are_unique_sorted_and_bounded(rows in 0usize..300, limit in 0usize..50, seed in any::<u64>()) {
        let csv = std::iter::once("x".to_owned()).chain((0..rows).map(|i| i.to_string())).collect::<Vec<_>>().join("\n");
        let raw = read_delimited(&csv, &DelimitedOptions { delimiter: None, has_header: Some(true) }).expect("readable");
        let table = infer(raw.table);
        let sample = sample_rows(&table, &[0], limit, seed).expect("sampleable");
        prop_assert_eq!(sample.len(), limit.min(rows));
        prop_assert!(sample.windows(2).all(|w| w[0] < w[1]));
        prop_assert!(sample.iter().all(|&r| r < rows));
    }
}

/// Every date from `start` (year, month, day) for `days` days, `YYYY-MM-DD`.
fn dates(start: (u32, u32, u32), days: usize) -> Vec<String> {
    let (mut y, mut m, mut d) = start;
    let mut out = Vec::with_capacity(days);
    for _ in 0..days {
        out.push(format!("{y:04}-{m:02}-{d:02}"));
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let month_days = match m {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        d += 1;
        if d > month_days {
            d = 1;
            m += 1;
            if m > 12 {
                m = 1;
                y += 1;
            }
        }
    }
    out
}

/// A `t,n` table with one row per time and `n` = 1 on every row.
fn times(times: &[String]) -> Table {
    let mut csv = String::from("t,n\n");
    for t in times {
        writeln!(csv, "{t},1").expect("string");
    }
    table(&csv)
}

#[test]
fn a_single_day_is_not_grouped() {
    let table = times(&dates((2024, 3, 5), 1));
    let (grouped, unit) =
        group_over_time(&table, 0, Some(1), Aggregate::Sum, MAX_LINE_POINTS).expect("groupable");
    assert_eq!(unit, None);
    assert_eq!(grouped.keys, [text("2024-03-05")]);
}

#[test]
fn up_to_the_limit_every_date_is_a_point() {
    let table = times(&dates((2020, 1, 1), MAX_LINE_POINTS));
    let (grouped, unit) =
        group_over_time(&table, 0, None, Aggregate::Count, MAX_LINE_POINTS).expect("groupable");
    assert_eq!(unit, None);
    assert_eq!(grouped.keys.len(), MAX_LINE_POINTS);
}

#[test]
fn years_of_days_are_grouped_by_week_from_monday() {
    // 2024-01-03 is a Wednesday; its week starts on Monday 2024-01-01.
    let table = times(&dates((2024, 1, 3), MAX_LINE_POINTS + 1));
    let (grouped, unit) =
        group_over_time(&table, 0, Some(1), Aggregate::Sum, MAX_LINE_POINTS).expect("groupable");
    assert_eq!(unit, Some(TimeUnit::Week));
    assert_eq!(grouped.keys.first(), Some(&text("2024-01-01")));
    assert_eq!(grouped.values.first(), Some(&Value::Number(5.0)));
    assert_eq!(grouped.values.get(1), Some(&Value::Number(7.0)));
    assert!(grouped.keys.len() <= MAX_LINE_POINTS);
}

#[test]
fn decades_of_days_are_grouped_by_month_and_millennia_fail() {
    // 60 years of days, 1950-01-15 to 2010-01-14: too many weeks, few
    // enough months (1950-01 to 2010-01).
    let daily = times(&dates((1950, 1, 15), 21_915));
    let (grouped, unit) =
        group_over_time(&daily, 0, None, Aggregate::Count, MAX_LINE_POINTS).expect("groupable");
    assert_eq!(unit, Some(TimeUnit::Month));
    assert_eq!(grouped.keys.first(), Some(&text("1950-01-01")));
    assert_eq!(grouped.values.first(), Some(&Value::Number(17.0)));
    assert_eq!(grouped.keys.len(), 721);

    // One date per year for 2,100 years: too many months, too many years.
    let mut csv = String::from("t\n");
    for year in 1000..3100 {
        writeln!(csv, "{year:04}-06-15").expect("string");
    }
    let yearly = table(&csv);
    assert_eq!(
        time_steps(&yearly, 0, TimeUnit::Year),
        Ok(2_100),
        "years from 1000 to 3099"
    );
    assert_eq!(
        group_over_time(&yearly, 0, None, Aggregate::Count, MAX_LINE_POINTS),
        Err(Unrepresentable::TooManyCategories {
            column: 0,
            limit: MAX_LINE_POINTS as u64,
            actual: 2_100,
        })
    );
}

#[test]
fn date_times_are_grouped_by_minute_hour_or_day() {
    // A reading every 10 seconds for 6 hours: 2,160 times, 360 minutes.
    let mut seconds = Vec::new();
    for i in 0..2_160 {
        let s = i * 10;
        seconds.push(format!(
            "2024-05-01T{:02}:{:02}:{:02}",
            s / 3600,
            s / 60 % 60,
            s % 60
        ));
    }
    let table = times(&seconds);
    let (grouped, unit) =
        group_over_time(&table, 0, Some(1), Aggregate::Sum, MAX_LINE_POINTS).expect("groupable");
    assert_eq!(unit, Some(TimeUnit::Minute));
    assert_eq!(grouped.keys.first(), Some(&text("2024-05-01T00:00:00")));
    assert_eq!(grouped.values.first(), Some(&Value::Number(6.0)));
    assert_eq!(grouped.keys.len(), 360);

    // Days and longer steps give dates, not date-times.
    let grouped =
        group_by_time(&table, 0, TimeUnit::Month, None, Aggregate::Count).expect("groupable");
    assert_eq!(grouped.keys, [text("2024-05-01")]);
    assert_eq!(time_steps(&table, 0, TimeUnit::Hour), Ok(6));
}

#[test]
fn missing_times_are_skipped_when_grouping_by_step() {
    let monthly = table("t,n\n2024-01-01,1\n,5\n2024-02-10,2\n2024-02-20,3\n");
    let grouped =
        group_by_time(&monthly, 0, TimeUnit::Month, Some(1), Aggregate::Sum).expect("groupable");
    assert_eq!(grouped.keys, [text("2024-01-01"), text("2024-02-01")]);
    assert_eq!(grouped.values, [Value::Number(1.0), Value::Number(5.0)]);
    assert_eq!(grouped.skipped, 1);
    assert_eq!(time_steps(&monthly, 0, TimeUnit::Month), Ok(2));
}

#[test]
fn only_time_columns_have_steps() {
    assert_eq!(
        time_steps(&sales(), 0, TimeUnit::Day),
        Err(Unrepresentable::WrongMeasure { column: 0 })
    );
    assert_eq!(
        time_steps(&sales(), 9, TimeUnit::Day),
        Err(Unrepresentable::MissingColumn { column: 9 })
    );
}

#[test]
fn amounts_are_summed_and_prices_and_rates_averaged() {
    let columns = table(concat!(
        "units,price,unitPrice,conversion_rate,単価,達成率,Growth %,storage,share,weight,label,",
        "USDPrice,price2024,TEMP_C,APIUsage\n",
        "3,1.5,2,10,100,50,1,7,0.25,0.5,a,3,4,5,6\n",
        "4,2.5,3,20,200,60,2,8,0.75,1.5,b,4,5,6,7\n",
    ));
    let additive: Vec<bool> = (0..15).map(|c| is_additive(&columns, c)).collect();
    assert_eq!(
        additive,
        [
            true,  // units
            false, // price
            false, // unitPrice
            false, // conversion_rate
            false, // 単価
            false, // 達成率
            false, // Growth %
            true,  // storage: "age" only as part of a word
            false, // share: fractions between 0 and 1
            true,  // weight: goes above 1
            false, // label: not numeric
            false, // USDPrice
            false, // price2024
            false, // TEMP_C
            true,  // APIUsage: "API" and "Usage", no "age" word
        ]
    );
    assert!(!is_additive(&columns, 99));
}

#[test]
fn steps_start_on_monday_before_1970_and_across_years() {
    // 1969-12-28 is a Sunday, 1969-12-29 a Monday, 1970-01-01 a Thursday.
    let weeks = table("t\n1969-12-28\n1969-12-29\n1970-01-01\n1970-01-04\n1970-01-05\n");
    let grouped = group_by_time(&weeks, 0, TimeUnit::Week, None, Aggregate::Count).expect("ok");
    assert_eq!(
        grouped.keys,
        [text("1969-12-22"), text("1969-12-29"), text("1970-01-05")]
    );
    assert_eq!(
        grouped.values,
        [Value::Number(1.0), Value::Number(3.0), Value::Number(1.0)]
    );
    assert_eq!(time_steps(&weeks, 0, TimeUnit::Week), Ok(3));
    assert_eq!(time_steps(&weeks, 0, TimeUnit::Month), Ok(2));
    assert_eq!(time_steps(&weeks, 0, TimeUnit::Year), Ok(2));

    // Before 1970, minutes and hours round down, not toward zero.
    let early = table("t\n1969-12-31T23:59:30\n1969-12-31T23:00:01\n");
    let grouped = group_by_time(&early, 0, TimeUnit::Minute, None, Aggregate::Count).expect("ok");
    assert_eq!(
        grouped.keys,
        [text("1969-12-31T23:00:00"), text("1969-12-31T23:59:00")]
    );
    let grouped = group_by_time(&early, 0, TimeUnit::Hour, None, Aggregate::Count).expect("ok");
    assert_eq!(grouped.keys, [text("1969-12-31T23:00:00")]);
}

#[test]
fn a_burst_of_times_within_a_minute_is_not_a_line() {
    let mut csv = String::from("t\n");
    for ms in 0..MAX_LINE_POINTS + 1 {
        writeln!(csv, "2024-05-01T12:00:{:02}.{:03}", ms / 1000, ms % 1000).expect("string");
    }
    let burst = table(&csv);
    assert!(burst.schema.columns[0].cardinality > MAX_LINE_POINTS as u64);
    assert_eq!(
        group_over_time(&burst, 0, None, Aggregate::Count, MAX_LINE_POINTS),
        Err(Unrepresentable::TooFewCategories {
            column: 0,
            min: 2,
            actual: 1,
        })
    );
}

#[test]
fn values_are_grouped_and_sorted_without_missing_ones() {
    let grouped =
        group_values(&table("c,n\nb,3\na,2.5\nb,-1\n,4\na,\nb,3\nc,\n"), 0, 1).expect("numeric");
    assert_eq!(
        grouped.keys,
        [Value::Text("a".into()), Value::Text("b".into())]
    );
    assert_eq!(grouped.values, [2.5, -1.0, 3.0, 3.0]);
    assert_eq!(grouped.ends, [1, 4]);
    assert_eq!(grouped.group(0), Some(&[2.5][..]));
    assert_eq!(grouped.group(1), Some(&[-1.0, 3.0, 3.0][..]));
    assert_eq!(grouped.group(2), None);
    assert_eq!(
        group_values(&table("c,n\na,x\nb,y\n"), 0, 1),
        Err(Unrepresentable::NotNumeric { column: 1 })
    );
}
