//! Reading CSV / TSV: delimiter and header detection, quoting, ragged records.

use kaleidata_core::{DelimitedOptions, Delimiter, Error, RawTable, read_delimited};
use proptest::prelude::*;

fn guess(input: &str) -> kaleidata_core::Delimited {
    read_delimited(input, &DelimitedOptions::default()).expect("readable input")
}

fn cells(table: &RawTable, column: usize) -> Vec<Option<&str>> {
    table.columns()[column].iter().collect()
}

#[test]
fn reads_comma_separated_fixture() {
    let result = guess(include_str!("../../../fixtures/csv/sales.csv"));
    assert_eq!(result.delimiter, Delimiter::Comma);
    assert!(result.has_header);
    let table = result.table;
    assert_eq!(
        table.names(),
        ["region", "product", "units", "price", "date"]
    );
    assert_eq!(table.row_count(), 6);
    assert_eq!(cells(&table, 2)[..2], [Some("12"), Some("7")]);
}

#[test]
fn reads_tab_separated_fixture_like_csv() {
    let csv = guess(include_str!("../../../fixtures/csv/sales.csv"));
    let tsv = guess(include_str!("../../../fixtures/csv/sales.tsv"));
    assert_eq!(tsv.delimiter, Delimiter::Tab);
    assert_eq!(tsv.table, csv.table);
}

#[test]
fn detects_semicolon_with_decimal_commas() {
    let result = guess(include_str!("../../../fixtures/csv/semicolon.csv"));
    assert_eq!(result.delimiter, Delimiter::Semicolon);
    assert!(result.has_header);
    assert_eq!(cells(&result.table, 1)[0], Some("12,5"));
}

#[test]
fn detects_missing_header() {
    let result = guess(include_str!("../../../fixtures/csv/no_header.csv"));
    assert!(!result.has_header);
    assert_eq!(result.table.names(), ["column_1", "column_2", "column_3"]);
    assert_eq!(result.table.row_count(), 4);
}

#[test]
fn handles_quotes_line_breaks_and_crlf() {
    let result = guess(include_str!("../../../fixtures/csv/quoted.csv"));
    let table = result.table;
    assert!(result.has_header);
    assert_eq!(table.row_count(), 5);
    assert_eq!(
        cells(&table, 1),
        [
            Some("plain"),
            Some("has, comma"),
            Some("line one\r\nline two"),
            Some("say \"hi\""),
            Some(""),
        ]
    );
    // A trailing delimiter gives an empty (present) cell.
    assert_eq!(cells(&table, 2)[3], Some(""));
}

#[test]
fn handles_ragged_records_blank_lines_and_bad_names() {
    let result = read_delimited(
        include_str!("../../../fixtures/csv/ragged.csv"),
        &DelimitedOptions {
            delimiter: Some(Delimiter::Comma),
            has_header: Some(true),
        },
    )
    .expect("readable");
    let table = result.table;
    assert_eq!(
        table.names(),
        ["name", "column_2", "name_2", "value", "column_5"]
    );
    assert_eq!(table.row_count(), 3, "blank line is skipped");
    assert_eq!(cells(&table, 0), [Some("a"), Some("b"), Some("c")]);
    assert_eq!(cells(&table, 2), [None, Some("x"), None]);
    assert_eq!(cells(&table, 4), [None, Some("extra"), None]);
}

#[test]
fn strips_bom_and_keeps_japanese_names() {
    let result = guess(include_str!("../../../fixtures/csv/japanese.csv"));
    assert!(result.has_header);
    assert_eq!(result.table.names(), ["地域", "商品", "数量"]);
    assert_eq!(cells(&result.table, 1)[1], Some("みかん"));
}

#[test]
fn header_only_gives_columns_without_rows() {
    let result = guess(include_str!("../../../fixtures/csv/header_only.csv"));
    assert!(result.has_header);
    assert_eq!(result.table.names(), ["alpha", "beta", "gamma"]);
    assert_eq!(result.table.row_count(), 0);
    assert!(result.table.columns().iter().all(|c| c.is_empty()));
}

#[test]
fn single_numeric_row_is_data() {
    let result = guess("1,2,3\n");
    assert!(!result.has_header);
    assert_eq!(result.table.row_count(), 1);
}

#[test]
fn single_column_without_delimiters() {
    let result = guess("name\nalpha\nbeta\n");
    assert_eq!(result.table.columns().len(), 1);
    assert_eq!(result.table.names(), ["name"]);
    assert_eq!(result.table.row_count(), 2);
}

#[test]
fn all_text_with_repeated_first_row_values_has_no_header() {
    let result = guess("a,a\nb,c\n");
    assert!(!result.has_header);
}

#[test]
fn options_override_guesses() {
    let result = read_delimited(
        "a;b\n1;2\n",
        &DelimitedOptions {
            delimiter: Some(Delimiter::Comma),
            has_header: Some(false),
        },
    )
    .expect("readable");
    assert_eq!(result.table.columns().len(), 1);
    assert_eq!(result.table.row_count(), 2);
}

#[test]
fn empty_inputs_are_rejected() {
    for input in ["", "\u{feff}", "\n\n", "\r\n"] {
        assert_eq!(
            read_delimited(input, &DelimitedOptions::default()),
            Err(Error::EmptyInput),
            "{input:?}"
        );
    }
}

#[test]
fn too_many_columns_are_rejected() {
    let wide = ",".repeat(kaleidata_core::read::MAX_COLUMNS);
    assert_eq!(
        read_delimited(&wide, &DelimitedOptions::default()),
        Err(Error::TooManyColumns {
            limit: kaleidata_core::read::MAX_COLUMNS
        })
    );
}

#[test]
fn ragged_input_cannot_blow_up_memory() {
    // One wide record followed by many one-field records.
    let mut input = ",".repeat(10_000);
    input.push('\n');
    input.push_str(&"x\n".repeat(10_000));
    let result = read_delimited(
        &input,
        &DelimitedOptions {
            delimiter: Some(Delimiter::Comma),
            has_header: Some(false),
        },
    );
    assert!(
        matches!(result, Err(Error::TooManyCells { .. })),
        "{result:?}"
    );
}

#[test]
fn late_wide_record_is_rejected_before_backfilling() {
    // Many one-field records, then one wide record.
    let mut input = "x\n".repeat(10_000);
    input.push_str(&",".repeat(10_000));
    let result = read_delimited(
        &input,
        &DelimitedOptions {
            delimiter: Some(Delimiter::Comma),
            has_header: Some(false),
        },
    );
    assert!(
        matches!(result, Err(Error::TooManyCells { .. })),
        "{result:?}"
    );
}

#[test]
fn wide_header_without_rows_is_rejected() {
    let wide = ",".repeat(kaleidata_core::read::MAX_COLUMNS);
    let result = read_delimited(
        &wide,
        &DelimitedOptions {
            delimiter: Some(Delimiter::Comma),
            has_header: Some(true),
        },
    );
    assert!(
        matches!(result, Err(Error::TooManyColumns { .. })),
        "{result:?}"
    );
}

#[test]
fn errors_and_debug_output_have_no_user_data() {
    let result = guess("secret_name,value\nsecret_value,1\n");
    let debug = format!("{result:?}");
    assert!(!debug.contains("secret"), "{debug}");
}

proptest! {
    #[test]
    fn never_panics_and_keeps_invariants(
        input in any::<String>(),
        delimiter in proptest::option::of(prop_oneof![
            Just(Delimiter::Comma),
            Just(Delimiter::Tab),
            Just(Delimiter::Semicolon),
            Just(Delimiter::Pipe),
        ]),
        has_header in proptest::option::of(any::<bool>()),
    ) {
        let options = DelimitedOptions { delimiter, has_header };
        if let Ok(result) = read_delimited(&input, &options) {
            let table = result.table;
            prop_assert_eq!(table.names().len(), table.columns().len());
            prop_assert!(table.columns().iter().all(|c| c.len() == table.row_count()));
            let unique: std::collections::HashSet<_> = table.names().iter().collect();
            prop_assert_eq!(unique.len(), table.names().len());
            prop_assert!(table.names().iter().all(|n| !n.is_empty()));
        }
    }

    #[test]
    fn csv_like_input_never_panics(
        rows in proptest::collection::vec(
            proptest::collection::vec("[a-z0-9 \",;|\t\r\n.-]{0,6}", 0..6),
            0..20,
        ),
    ) {
        let input = rows.iter().map(|r| r.join(",")).collect::<Vec<_>>().join("\n");
        let _ = read_delimited(&input, &DelimitedOptions::default());
    }
}
