//! Reading JSON into a raw table.

use kaleidata_core::{Error, RawTable, read_json, read_ndjson};
use proptest::prelude::*;

fn cells(table: &RawTable, column: usize) -> Vec<Option<&str>> {
    table.columns()[column].iter().collect()
}

#[test]
fn reads_array_of_objects_in_first_seen_key_order() {
    let table = read_json(include_str!("../../../fixtures/json/objects.json")).expect("readable");
    assert_eq!(
        table.names(),
        ["region", "units", "price", "active", "date", "note"]
    );
    assert_eq!(table.row_count(), 4);
    assert_eq!(
        cells(&table, 0),
        [Some("North"), Some("South"), Some("East"), Some("West!")]
    );
    // Numbers and booleans keep their literal text; null and absent keys are missing.
    assert_eq!(
        cells(&table, 2),
        [Some("1.5"), Some("0.25"), None, Some("1.5")]
    );
    assert_eq!(
        cells(&table, 3),
        [Some("true"), Some("false"), None, Some("true")]
    );
    assert_eq!(cells(&table, 5), [None, None, Some("late"), None]);
}

#[test]
fn reads_array_of_arrays_with_header() {
    let table = read_json(include_str!("../../../fixtures/json/arrays.json")).expect("readable");
    assert_eq!(table.names(), ["city", "temperature", "rainfall"]);
    assert_eq!(table.row_count(), 3);
    assert_eq!(cells(&table, 2), [Some("0.8"), Some("1.2"), None]);
}

#[test]
fn reads_array_of_arrays_without_header() {
    let table = read_json("[[1, 2], [3, 4, 5]]").expect("readable");
    assert_eq!(table.names(), ["column_1", "column_2", "column_3"]);
    assert_eq!(cells(&table, 2), [None, Some("5")]);
}

#[test]
fn reads_array_of_scalars_as_one_column() {
    let table = read_json(include_str!("../../../fixtures/json/scalars.json")).expect("readable");
    assert_eq!(table.names(), ["value"]);
    assert_eq!(table.row_count(), 8);
    assert_eq!(cells(&table, 0)[..3], [Some("3"), Some("1"), Some("4")]);
}

#[test]
fn keeps_big_integers_arrays_and_unicode() {
    let table =
        read_json(include_str!("../../../fixtures/json/mixed_cells.json")).expect("readable");
    assert_eq!(table.names(), ["id", "tags", "meta.k", "名前", "meta"]);
    assert_eq!(cells(&table, 0), [Some("9007199254740993"), Some("1e3")]);
    assert_eq!(cells(&table, 1), [Some(r#"["a", "b"]"#), Some("[]")]);
    assert_eq!(cells(&table, 2), [Some("1"), None]);
    assert_eq!(cells(&table, 4), [None, Some("{}")]);
    assert_eq!(cells(&table, 3), [Some("テスト"), Some("改行\nあり")]);
}

#[test]
fn empty_first_array_is_not_a_header() {
    let table = read_json("[[], [1, 2]]").expect("readable");
    assert_eq!(table.row_count(), 2);
    assert_eq!(table.names(), ["column_1", "column_2"]);
}

#[test]
fn sparse_objects_are_readable() {
    // 5,000 rows, 60 optional keys, two or three keys per row.
    let rows: Vec<String> = (0..5_000)
        .map(|i| format!(r#"{{"id":{i},"k{}":1,"k{}":2}}"#, i % 60, (i * 7) % 60))
        .collect();
    let input = format!("[{}]", rows.join(","));
    let table = read_json(&input).expect("readable");
    assert_eq!(table.row_count(), 5_000);
    assert_eq!(table.names().len(), 61);
}

#[test]
fn duplicate_keys_keep_the_last_value() {
    let table = read_json(r#"[{"a": 1, "a": 2}]"#).expect("readable");
    assert_eq!(table.names(), ["a"]);
    assert_eq!(cells(&table, 0), [Some("2")]);
}

#[test]
fn null_rows_are_skipped_and_bom_is_ignored() {
    let table = read_json("\u{feff}[null, {\"a\": 1}, null]").expect("readable");
    assert_eq!(table.row_count(), 1);
}

#[test]
fn empty_inputs_are_rejected() {
    for input in [
        "", "  \n", "[]", "[null]", "\u{feff}", "[{}, {}]", "[[]]", "[[], []]", "{}",
    ] {
        assert_eq!(read_json(input), Err(Error::EmptyInput), "{input:?}");
    }
}

#[test]
fn unsupported_shapes_are_rejected() {
    for input in [
        r#"{"a": [{"x": 1}], "b": [{"y": 1}]}"#,
        "1",
        r#""text""#,
        r#"[{"a": 1}, [1]]"#,
        "[1, {}]",
    ] {
        assert!(
            matches!(read_json(input), Err(Error::UnsupportedJson { .. })),
            "{input}"
        );
    }
}

#[test]
fn invalid_json_reports_position_without_content() {
    let error = read_json("[{\"secret\": }]").expect_err("invalid");
    assert!(
        matches!(error, Error::InvalidJson { line: 1, .. }),
        "{error:?}"
    );
    assert!(!error.to_string().contains("secret"));
}

#[test]
fn deep_nesting_does_not_crash() {
    for depth in [10_000, 1_000_000] {
        let input = format!("[{}{}]", "[".repeat(depth), "]".repeat(depth));
        let result = read_json(&input);
        assert!(
            matches!(result, Ok(_) | Err(Error::InvalidJson { .. })),
            "{depth}: {result:?}"
        );
    }
    let objects = format!("[{}{}]", r#"{"a":"#.repeat(100_000), "}".repeat(100_000));
    let result = read_json(&objects);
    assert!(
        matches!(result, Ok(_) | Err(Error::InvalidJson { .. })),
        "{result:?}"
    );
}

#[test]
fn many_keys_cannot_blow_up_memory() {
    // Each row adds new keys, which backfills every earlier row.
    let rows: Vec<String> = (0..3_000).map(|i| format!(r#"{{"k{i}":1}}"#)).collect();
    let input = format!("[{}]", rows.join(","));
    assert!(matches!(
        read_json(&input),
        Err(Error::TooManyCells { .. } | Error::TooManyColumns { .. })
    ));
}

#[test]
fn debug_output_has_no_user_data() {
    let table = read_json(r#"[{"secret_key": "secret_value"}]"#).expect("readable");
    assert!(!format!("{table:?}").contains("secret"));
}

#[test]
fn nested_objects_become_columns_named_by_path() {
    let table = read_json(include_str!("../../../fixtures/json/nested.json")).expect("readable");
    assert_eq!(
        table.names(),
        [
            "id",
            "user.name",
            "user.address.city",
            "items",
            "total",
            "user.address.zip"
        ]
    );
    assert_eq!(table.row_count(), 3);
    assert_eq!(cells(&table, 1), [Some("Aoi"), Some("Ren"), None]);
    assert_eq!(cells(&table, 2), [Some("North"), Some("South"), None]);
    // Arrays inside a row stay JSON text.
    assert_eq!(
        cells(&table, 3),
        [Some(r#"[{ "sku": "x", "n": 2 }]"#), Some("[]"), None]
    );
}

#[test]
fn paths_never_merge_with_keys_that_contain_dots() {
    let table = read_json(r#"[{"a.b": 1, "a": {"b": 2}}, {"a": {"b": 3}}]"#).expect("readable");
    assert_eq!(table.names(), ["a.b", "a.b_2"]);
    assert_eq!(cells(&table, 0), [Some("1"), None]);
    assert_eq!(cells(&table, 1), [Some("2"), Some("3")]);
}

#[test]
fn a_key_with_both_objects_and_scalars_keeps_both() {
    let table = read_json(r#"[{"a": 1}, {"a": {"b": 2}}, {"a": null}]"#).expect("readable");
    assert_eq!(table.names(), ["a", "a.b"]);
    assert_eq!(cells(&table, 0), [Some("1"), None, None]);
    assert_eq!(cells(&table, 1), [None, Some("2"), None]);
}

#[test]
fn null_in_place_of_an_object_adds_no_column() {
    let table = read_json(r#"[{"a": null, "n": null}, {"a": {"b": 2}}]"#).expect("readable");
    // `n` is never an object, so its (empty) column stays.
    assert_eq!(table.names(), ["n", "a.b"]);
    assert_eq!(cells(&table, 1), [None, Some("2")]);
}

#[test]
fn duplicate_keys_keep_the_last_value_when_nested() {
    let table = read_json(r#"[{"a": {"x": 1}, "a": {"y": 2, "y": 3}}]"#).expect("readable");
    assert_eq!(table.names(), ["a.y"]);
    assert_eq!(cells(&table, 0), [Some("3")]);
}

#[test]
fn objects_below_the_deepest_path_stay_text() {
    let nest = |depth: usize| {
        let open: String = (1..=depth).map(|i| format!(r#"{{"k{i}":"#)).collect();
        format!("[{open}1{}]", "}".repeat(depth))
    };
    let table = read_json(&nest(8)).expect("readable");
    assert_eq!(table.names(), ["k1.k2.k3.k4.k5.k6.k7.k8"]);
    assert_eq!(cells(&table, 0), [Some("1")]);
    let table = read_json(&nest(9)).expect("readable");
    assert_eq!(table.names(), ["k1.k2.k3.k4.k5.k6.k7.k8"]);
    assert_eq!(cells(&table, 0), [Some(r#"{"k9":1}"#)]);
}

#[test]
fn an_object_with_one_array_of_objects_is_that_array() {
    let table =
        read_json(r#"{"total": 2, "tags": ["a"], "none": [], "data": [{"a": 1}, null, {"a": 2}]}"#)
            .expect("readable");
    assert_eq!(table.names(), ["a"]);
    assert_eq!(cells(&table, 0), [Some("1"), Some("2")]);
}

#[test]
fn an_object_without_records_is_one_row() {
    let table = read_json(r#"{"a": {"b": 1}, "c": [1, 2]}"#).expect("readable");
    assert_eq!(table.names(), ["a.b", "c"]);
    assert_eq!(table.row_count(), 1);
    assert_eq!(cells(&table, 1), [Some("[1, 2]")]);
}

#[test]
fn reads_ndjson_and_skips_blank_lines() {
    let table =
        read_ndjson(include_str!("../../../fixtures/json/events.ndjson")).expect("readable");
    assert_eq!(table.names(), ["time", "kind", "user.plan", "ms"]);
    assert_eq!(table.row_count(), 6);
    let table = read_ndjson("\u{feff}{\"a\":1}\r\n\r\n  \nnull\n{\"a\":2}").expect("readable");
    assert_eq!(cells(&table, 0), [Some("1"), Some("2")]);
}

#[test]
fn ndjson_errors_name_the_line_without_content() {
    let error = read_ndjson("{\"a\":1}\n\n{\"secret\":\n").expect_err("invalid");
    assert!(
        matches!(error, Error::InvalidJson { line: 3, .. }),
        "{error:?}"
    );
    assert!(!error.to_string().contains("secret"));
    assert_eq!(read_ndjson(" \n"), Err(Error::EmptyInput));
    assert!(matches!(
        read_ndjson("{\"a\":1}\n[1]"),
        Err(Error::UnsupportedJson { .. })
    ));
}

proptest! {
    #[test]
    fn ndjson_never_panics(input in r#"[\[\]{}",:.0-9a-c ntrue\n\r]{0,60}"#) {
        if let Ok(table) = read_ndjson(&input) {
            prop_assert_eq!(table.names().len(), table.columns().len());
            prop_assert!(table.columns().iter().all(|c| c.len() == table.row_count()));
        }
    }

    #[test]
    fn ndjson_reads_the_same_as_an_array(
        rows in proptest::collection::vec(("[a-c]", "[a-c.]{1,3}", any::<i32>()), 2..8)) {
        let lines: Vec<String> = rows
            .iter()
            .map(|(outer, inner, n)| format!(r#"{{"{outer}":{{"{inner}":{n}}}}}"#))
            .collect();
        let array = read_json(&format!("[{}]", lines.join(","))).expect("readable");
        let ndjson = read_ndjson(&lines.join("\n")).expect("readable");
        prop_assert!(array == ndjson);
        // Every value survives somewhere.
        let present: usize = array.columns().iter().map(|c| c.iter().flatten().count()).sum();
        prop_assert_eq!(present, rows.len());
    }

    #[test]
    fn never_panics_on_arbitrary_text(input in any::<String>()) {
        let _ = read_json(&input);
    }

    #[test]
    fn json_like_input_keeps_invariants(input in r#"[\[\]{}",:0-9a-z ntrue]{0,40}"#) {
        if let Ok(table) = read_json(&input) {
            prop_assert_eq!(table.names().len(), table.columns().len());
            prop_assert!(table.columns().iter().all(|c| c.len() == table.row_count()));
        }
    }

    #[test]
    fn objects_round_trip(rows in proptest::collection::vec(
        proptest::collection::btree_map("[a-c]", any::<i32>(), 0..3), 1..10)) {
        let json = serde_json::to_string(&rows).expect("serializable");
        if rows.iter().all(|row| row.is_empty()) {
            prop_assert_eq!(read_json(&json), Err(Error::EmptyInput));
            return Ok(());
        }
        let table = read_json(&json).expect("readable");
        prop_assert_eq!(table.row_count(), rows.len());
        for (index, name) in table.names().iter().enumerate() {
            let column: Vec<Option<String>> = table.columns()[index].iter().map(|c| c.map(str::to_owned)).collect();
            let expected: Vec<Option<String>> = rows.iter().map(|row| row.get(name).map(i32::to_string)).collect();
            prop_assert_eq!(column, expected);
        }
    }
}
