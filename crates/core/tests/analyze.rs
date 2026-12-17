//! The pipeline from decoded text to charts.

use kaleidata_core::{ChartKind, Delimiter, Error, InputFormat, analyze};

#[test]
fn reads_csv_and_lists_charts() {
    let analysis = analyze(include_str!("../../../fixtures/csv/sales.csv"), 1).expect("readable");
    assert_eq!(
        analysis.format,
        InputFormat::Delimited {
            delimiter: Delimiter::Comma,
            has_header: true,
        }
    );
    assert_eq!(analysis.schema.columns[0].name, "region");
    assert!(analysis.specs.iter().any(|s| s.kind == ChartKind::Bar));
    for spec in &analysis.specs {
        spec.validate().expect("valid");
    }
}

#[test]
fn reads_tsv() {
    let analysis = analyze(include_str!("../../../fixtures/csv/sales.tsv"), 1).expect("readable");
    assert!(matches!(
        analysis.format,
        InputFormat::Delimited {
            delimiter: Delimiter::Tab,
            ..
        }
    ));
}

#[test]
fn reads_json_when_text_starts_with_a_bracket() {
    let analysis =
        analyze(include_str!("../../../fixtures/json/objects.json"), 1).expect("readable");
    assert_eq!(analysis.format, InputFormat::Json);
    assert!(!analysis.specs.is_empty());
}

#[test]
fn reads_one_json_value_per_line_as_ndjson() {
    let analysis =
        analyze(include_str!("../../../fixtures/json/events.ndjson"), 1).expect("readable");
    assert_eq!(analysis.format, InputFormat::Ndjson);
    assert!(analysis.specs.iter().any(|s| s.kind == ChartKind::Bar));
    let arrays = analyze("[1, 2]\n[3, 4]\n", 0).expect("readable");
    assert_eq!(arrays.format, InputFormat::Ndjson);
    assert_eq!(arrays.schema.row_count, 2);
}

#[test]
fn json_over_several_lines_is_not_ndjson() {
    let analysis = analyze("{\n\"a\": 1\n}", 0).expect("readable");
    assert_eq!(analysis.format, InputFormat::Json);
    let broken = analyze("[\n{\"a\": 1}\n{\"a\": 2}\n]", 0).map(|_| ());
    assert!(matches!(broken, Err(Error::InvalidJson { .. })));
    // The first line is fine, so the broken one is reported.
    let broken = analyze("{\"a\": 1}\n{\"a\": ", 0).map(|_| ());
    assert!(matches!(broken, Err(Error::InvalidJson { line: 2, .. })));
}

#[test]
fn ignores_a_byte_order_mark_and_leading_whitespace() {
    let analysis = analyze("\u{feff}\n  [{\"a\": 1}, {\"a\": 2}]", 0).expect("readable");
    assert_eq!(analysis.format, InputFormat::Json);
}

#[test]
fn empty_text_is_an_error() {
    assert_eq!(analyze("", 0).map(|_| ()), Err(Error::EmptyInput));
    assert_eq!(
        analyze("\u{feff} \n", 0).map(|_| ()),
        Err(Error::EmptyInput)
    );
}

#[test]
fn error_kinds_hold_no_user_data() {
    let error = analyze("[{\"secret\": ", 0)
        .map(|_| ())
        .expect_err("invalid");
    assert_eq!(error.kind(), "invalid_json");
}

#[test]
fn same_seed_gives_same_charts() {
    let text = include_str!("../../../fixtures/csv/sales.csv");
    assert_eq!(
        analyze(text, 9).expect("readable"),
        analyze(text, 9).expect("readable")
    );
}

#[test]
fn debug_output_holds_no_names_or_values() {
    let analysis = analyze("secret_name,n\nsecret_value,1\nother,2\n", 0).expect("readable");
    assert!(!format!("{analysis:?}").contains("secret"));
}

#[test]
fn keeps_an_empty_first_cell_in_delimited_text() {
    // As written by tools that put an unnamed index column first.
    let analysis = analyze("\tname\tage\n0\tA\t3\n1\tB\t4\n", 0).expect("readable");
    assert_eq!(analysis.schema.columns.len(), 3);
    assert_eq!(analysis.schema.columns[1].name, "name");
    assert_eq!(analysis.schema.columns[2].name, "age");
}

#[test]
fn skips_leading_blank_lines_in_delimited_text() {
    let analysis = analyze("\n\na,b\n1,2\n3,4\n", 0).expect("readable");
    assert_eq!(analysis.schema.columns[0].name, "a");
}

#[test]
fn skips_leading_lines_of_whitespace_only() {
    let analysis = analyze("  \n\t\na,b\n1,2\n3,4\n", 0).expect("readable");
    assert_eq!(analysis.schema.columns.len(), 2);
    assert_eq!(analysis.schema.columns[0].name, "a");
}
