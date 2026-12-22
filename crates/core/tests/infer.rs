//! Type inference from raw text cells to a typed table and its schema.

use kaleidata_core::{
    Column, DataType, DelimitedOptions, MeasureType, TYPE_THRESHOLD, Table, infer, read_delimited,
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
    .expect("readable")
    .table;
    infer(raw)
}

fn types(table: &Table) -> Vec<DataType> {
    table.schema.columns.iter().map(|c| c.data_type).collect()
}

#[test]
fn infers_fixture_types_and_measures() {
    let table = table(include_str!("../../../fixtures/csv/sales.csv"));
    assert_eq!(
        types(&table),
        [
            DataType::String,
            DataType::String,
            DataType::Integer,
            DataType::Float,
            DataType::Date
        ]
    );
    let measures: Vec<_> = table.schema.columns.iter().map(|c| c.measure).collect();
    assert_eq!(
        measures,
        [
            MeasureType::Nominal,
            MeasureType::Nominal,
            MeasureType::Quantitative,
            MeasureType::Quantitative,
            MeasureType::Temporal
        ]
    );
    assert_eq!(table.schema.row_count, 6);
    let region = &table.schema.columns[0];
    assert_eq!(region.name, "region");
    assert_eq!(region.cardinality, 4);
    assert_eq!(region.missing_ratio, 0.0);
    assert!(matches!(&table.columns[2], Column::Integer(v) if v[0] == Some(12)));
}

#[test]
fn missing_markers_and_misfits_become_missing() {
    let table =
        table("n\n1\nNA\n\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\nx\n");
    assert_eq!(types(&table), [DataType::Integer]);
    let profile = &table.schema.columns[0];
    // The blank line is skipped by the reader; NA and "x" (1 misfit in 20, at
    // the threshold) are missing.
    assert_eq!(table.schema.row_count, 21);
    assert_eq!(profile.cardinality, 19);
    assert!((profile.missing_ratio - 2.0 / 21.0).abs() < 1e-9);
}

#[test]
fn too_many_misfits_keep_the_column_as_text() {
    let table = table("n\n1\n2\nx\n");
    assert_eq!(types(&table), [DataType::String]);
}

#[test]
fn just_below_the_threshold_stays_text() {
    // 18 of 20 cells are integers: 90%, below the 95% threshold.
    let mut csv = String::from("n\n");
    for i in 1..=18 {
        csv.push_str(&format!("{i}\n"));
    }
    csv.push_str("x\ny\n");
    assert_eq!(types(&table(&csv)), [DataType::String]);
}

#[test]
fn offsets_are_converted_to_utc() {
    let table = table("at\n1970-01-01T09:00:00+09:00\n1970-01-01T00:00:00Z\n");
    assert!(matches!(&table.columns[0], Column::DateTime(v) if v[..] == [Some(0), Some(0)]));
    assert_eq!(table.schema.columns[0].cardinality, 1);
}

#[test]
fn negative_and_positive_zero_are_one_value() {
    let table = table("x\n0.0\n-0.0\n1.5\n");
    assert_eq!(table.schema.columns[0].cardinality, 2);
}

#[test]
fn integers_and_floats_mix_into_float() {
    let table = table("n\n1\n2.5\n-3\n1e2\n");
    assert_eq!(types(&table), [DataType::Float]);
    assert!(matches!(&table.columns[0], Column::Float(v) if v[3] == Some(100.0)));
}

#[test]
fn codes_with_leading_zeros_and_big_ids_stay_text() {
    let table = table("zip,id\n0123,9007199254740993\n0456,9007199254740994\n");
    assert_eq!(types(&table), [DataType::String, DataType::String]);
}

#[test]
fn booleans_dates_and_datetimes() {
    let table =
        table("flag,day,at\nTRUE,2024/1/3,2024-01-03T10:00:00Z\nfalse,2024-01-04,2024-01-04\n");
    assert_eq!(
        types(&table),
        [DataType::Boolean, DataType::Date, DataType::DateTime]
    );
    assert!(matches!(&table.columns[1], Column::Date(v) if v[0] == Some(19_725)));
    assert!(matches!(&table.columns[2], Column::DateTime(v) if v[1] == Some(19_726 * 86_400_000)));
}

#[test]
fn a_few_datetimes_among_dates_make_a_datetime_column() {
    let mut csv = String::from("at\n");
    for day in 1..=28 {
        csv.push_str(&format!("2024-02-{day:02}\n"));
    }
    csv.push_str("2024-03-01T12:30:00\n");
    let table = table(&csv);
    assert_eq!(types(&table), [DataType::DateTime]);
    assert_eq!(table.schema.columns[0].missing_ratio, 0.0);
}

#[test]
fn all_missing_column_is_text_and_fully_missing() {
    let table = table("a,b\n1,\n2,NA\n");
    assert_eq!(types(&table), [DataType::Integer, DataType::String]);
    assert_eq!(table.schema.columns[1].missing_ratio, 1.0);
    assert_eq!(table.schema.columns[1].cardinality, 0);
}

#[test]
fn header_only_table_has_zero_rows() {
    let table = table("a,b\n");
    assert_eq!(table.schema.row_count, 0);
    assert!(table.schema.columns.iter().all(|c| c.missing_ratio == 0.0));
    assert!(table.columns.iter().all(|c| c.is_empty()));
}

#[test]
fn text_cells_are_trimmed() {
    let table = table("name\n  alpha \nalpha\n");
    assert_eq!(table.schema.columns[0].cardinality, 1);
}

#[test]
fn text_columns_keep_clean_cells_and_trim_the_others() {
    // `clean` needs no change; `messy` has spaces, a missing marker and an
    // empty cell.
    let table = table("clean,messy\nab,  ab \ncd,NA\nef,\ngh,cd\n");
    let cells = |index: usize| match &table.columns[index] {
        Column::Text(cells) => cells
            .iter()
            .map(|cell| cell.map(str::to_owned))
            .collect::<Vec<_>>(),
        _ => panic!("not text"),
    };
    let some = |cell: &str| Some(cell.to_owned());
    assert_eq!(cells(0), [some("ab"), some("cd"), some("ef"), some("gh")]);
    assert_eq!(cells(1), [some("ab"), None, None, some("cd")]);
    assert_eq!(table.schema.columns[0].cardinality, 4);
    assert_eq!(table.schema.columns[1].cardinality, 2);
    assert_eq!(table.schema.columns[1].missing_ratio, 0.5);
}

#[test]
fn high_cardinality_is_counted_exactly() {
    let mut csv = String::from("id,label\n");
    for i in 0..50_000 {
        csv.push_str(&format!("{i},item{i}\n"));
    }
    let table = table(&csv);
    assert_eq!(table.schema.columns[0].cardinality, 50_000);
    assert_eq!(table.schema.columns[1].cardinality, 50_000);
}

#[test]
fn threshold_is_documented_value() {
    assert_eq!(TYPE_THRESHOLD, 0.95);
}

proptest! {
    #[test]
    fn never_panics_and_keeps_shape(cells in proptest::collection::vec(".{0,12}", 0..40)) {
        let csv: String = std::iter::once("c".to_owned())
            .chain(cells.iter().map(|c| format!("\"{}\"", c.replace('"', "\"\""))))
            .collect::<Vec<_>>()
            .join("\n");
        let raw = read_delimited(&csv, &DelimitedOptions { delimiter: None, has_header: Some(true) });
        if let Ok(raw) = raw {
            let table = infer(raw.table);
            prop_assert_eq!(table.columns.len(), table.schema.columns.len());
            for (column, profile) in table.columns.iter().zip(&table.schema.columns) {
                prop_assert_eq!(column.len() as u64, table.schema.row_count);
                prop_assert!((0.0..=1.0).contains(&profile.missing_ratio));
                prop_assert!(profile.cardinality <= table.schema.row_count);
            }
        }
    }

    #[test]
    fn text_cells_are_trimmed_with_markers_missing(cells in proptest::collection::vec("[ ab]{0,3}|NA|x", 1..40)) {
        // "x" keeps the column text even when every other cell is missing.
        let csv: String = std::iter::once("c".to_owned())
            .chain(std::iter::once("x".to_owned()))
            .chain(cells.iter().map(|c| format!("\"{c}\"")))
            .collect::<Vec<_>>()
            .join("\n");
        let table = table(&csv);
        let Column::Text(column) = &table.columns[0] else {
            panic!("not text");
        };
        let expected = std::iter::once("x").chain(cells.iter().map(String::as_str)).map(|cell| {
            let cell = cell.trim();
            (!cell.is_empty() && cell != "NA").then_some(cell)
        });
        prop_assert!(column.iter().eq(expected));
    }

    #[test]
    fn numeric_columns_round_trip(values in proptest::collection::vec(-1_000_000i64..1_000_000, 1..30)) {
        let csv = std::iter::once("n".to_owned())
            .chain(values.iter().map(i64::to_string))
            .collect::<Vec<_>>()
            .join("\n");
        let table = table(&csv);
        prop_assert_eq!(table.schema.columns[0].data_type, DataType::Integer);
        let Column::Integer(parsed) = &table.columns[0] else {
            return Err(TestCaseError::fail("not an integer column"));
        };
        let expected: Vec<Option<i64>> = values.iter().copied().map(Some).collect();
        prop_assert_eq!(parsed, &expected);
    }
}
