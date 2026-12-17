//! The JSON shape of ChartSpec and related types is a contract with the front
//! end (ADR-0004). These tests pin it down.

use std::collections::BTreeMap;

use kaleidata_core::rules::Conditions;
use kaleidata_core::{
    Aggregate, Binding, Bins, Candidates, Channel, ChartData, ChartKind, ChartRule, ChartSpec,
    Column, ColumnProfile, DataType, Encoding, Error, MeasureType, SPEC_VERSION, Schema, Table,
    TextColumn, TimeUnit, Unrepresentable, Value,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) {
    let text = serde_json::to_string(value).unwrap();
    let back: T = serde_json::from_str(&text).unwrap();
    assert_eq!(&back, value);
}

fn sample_spec() -> ChartSpec {
    ChartSpec {
        spec_version: SPEC_VERSION,
        kind: ChartKind::Bar,
        encodings: vec![
            Encoding {
                channel: Channel::X,
                field: 0,
                measure: MeasureType::Nominal,
                aggregate: None,
                time_unit: None,
                stack: false,
            },
            Encoding {
                channel: Channel::Y,
                field: 1,
                measure: MeasureType::Quantitative,
                aggregate: Some(Aggregate::Sum),
                time_unit: None,
                stack: false,
            },
        ],
        data: ChartData {
            fields: vec!["category".into(), "amount".into()],
            columns: vec![
                vec![
                    Value::Text("a".into()),
                    Value::Text("b".into()),
                    Value::Null,
                ],
                vec![Value::Number(1.5), Value::Number(2.0), Value::Bool(true)],
            ],
        },
    }
}

fn sample_schema() -> Schema {
    Schema {
        row_count: 3,
        columns: vec![ColumnProfile {
            name: "category".into(),
            data_type: DataType::String,
            measure: MeasureType::Nominal,
            cardinality: 2,
            missing_ratio: 0.25,
        }],
    }
}

#[test]
fn chart_spec_json_shape_is_stable() {
    let value = serde_json::to_value(sample_spec()).unwrap();
    assert_eq!(
        value,
        json!({
            "spec_version": 1,
            "kind": "bar",
            "encodings": [
                { "channel": "x", "field": 0, "measure": "nominal" },
                { "channel": "y", "field": 1, "measure": "quantitative", "aggregate": "sum" }
            ],
            "data": {
                "fields": ["category", "amount"],
                "columns": [["a", "b", null], [1.5, 2.0, true]]
            }
        })
    );
}

#[test]
fn time_unit_is_a_snake_case_string_on_the_encoding() {
    let encoding = Encoding {
        channel: Channel::X,
        field: 0,
        measure: MeasureType::Temporal,
        aggregate: None,
        time_unit: Some(TimeUnit::Month),
        stack: false,
    };
    round_trip(&encoding);
    assert_eq!(
        serde_json::to_value(&encoding).unwrap(),
        json!({ "channel": "x", "field": 0, "measure": "temporal", "time_unit": "month" })
    );
    let unknown =
        json!({ "channel": "x", "field": 0, "measure": "temporal", "time_unit": "decade" });
    assert!(serde_json::from_value::<Encoding>(unknown).is_err());
}

#[test]
fn histogram_kind_and_x2_channel_are_snake_case_strings() {
    assert_eq!(
        serde_json::to_value(ChartKind::Histogram).unwrap(),
        json!("histogram")
    );
    assert_eq!(serde_json::to_value(Channel::X2).unwrap(), json!("x2"));
    round_trip(&ChartKind::Histogram);
    round_trip(&Channel::X2);
}

#[test]
fn boxplot_kind_and_statistics_are_snake_case_strings() {
    assert_eq!(
        serde_json::to_value(ChartKind::Boxplot).unwrap(),
        json!("boxplot")
    );
    let names: Vec<serde_json::Value> = [
        Aggregate::LowerWhisker,
        Aggregate::Q1,
        Aggregate::Median,
        Aggregate::Q3,
        Aggregate::UpperWhisker,
        Aggregate::Outlier,
    ]
    .iter()
    .map(|a| serde_json::to_value(a).unwrap())
    .collect();
    assert_eq!(
        names,
        [
            json!("lower_whisker"),
            json!("q1"),
            json!("median"),
            json!("q3"),
            json!("upper_whisker"),
            json!("outlier")
        ]
    );
}

#[test]
fn stack_is_written_only_when_true() {
    let mut encoding = Encoding {
        channel: Channel::Y,
        field: 2,
        measure: MeasureType::Quantitative,
        aggregate: Some(Aggregate::Sum),
        time_unit: None,
        stack: true,
    };
    round_trip(&encoding);
    assert_eq!(
        serde_json::to_value(&encoding).unwrap(),
        json!({ "channel": "y", "field": 2, "measure": "quantitative", "aggregate": "sum", "stack": true })
    );
    encoding.stack = false;
    assert_eq!(
        serde_json::to_value(&encoding).unwrap(),
        json!({ "channel": "y", "field": 2, "measure": "quantitative", "aggregate": "sum" })
    );
    let without: Encoding =
        serde_json::from_value(json!({ "channel": "y", "field": 2, "measure": "quantitative" }))
            .unwrap();
    assert!(!without.stack);
}

#[test]
fn not_additive_reason_has_a_column_only() {
    assert_eq!(
        serde_json::to_value(Unrepresentable::NotAdditive { column: 2 }).unwrap(),
        json!({ "reason": "not_additive", "column": 2 })
    );
}

#[test]
fn chart_spec_round_trips() {
    round_trip(&sample_spec());
}

#[test]
fn schema_round_trips_with_snake_case_enums() {
    let schema = sample_schema();
    round_trip(&schema);
    let value = serde_json::to_value(&schema).unwrap();
    assert_eq!(value["columns"][0]["data_type"], "string");
    assert_eq!(value["columns"][0]["measure"], "nominal");
}

#[test]
fn binding_serializes_channels_as_object_keys() {
    let binding = Binding {
        channels: BTreeMap::from([(Channel::X, 0), (Channel::Y, 2)]),
        aggregate: None,
    };
    round_trip(&binding);
    assert_eq!(
        serde_json::to_value(&binding).unwrap(),
        json!({ "channels": { "x": 0, "y": 2 } })
    );
    let chosen = Binding {
        aggregate: Some(Aggregate::Max),
        ..binding
    };
    round_trip(&chosen);
    assert_eq!(
        serde_json::to_value(&chosen).unwrap(),
        json!({ "channels": { "x": 0, "y": 2 }, "aggregate": "max" })
    );
}

#[test]
fn unrepresentable_is_tagged_and_has_no_user_data() {
    let reason = Unrepresentable::TooManyCategories {
        column: 3,
        limit: 50,
        actual: 1200,
    };
    round_trip(&reason);
    assert_eq!(
        serde_json::to_value(&reason).unwrap(),
        json!({ "reason": "too_many_categories", "column": 3, "limit": 50, "actual": 1200 })
    );
    assert_eq!(
        reason.to_string(),
        "column 3 has 1200 distinct values (limit 50)"
    );
}

#[test]
fn spec_without_version_fails_to_deserialize() {
    let mut value = serde_json::to_value(sample_spec()).unwrap();
    value.as_object_mut().unwrap().remove("spec_version");
    assert!(serde_json::from_value::<ChartSpec>(value).is_err());
}

#[test]
fn validate_accepts_a_consistent_spec() {
    assert_eq!(sample_spec().validate(), Ok(()));
}

#[test]
fn validate_rejects_unknown_version() {
    let mut spec = sample_spec();
    spec.spec_version = SPEC_VERSION + 1;
    assert_eq!(
        spec.validate(),
        Err(Error::UnsupportedSpecVersion {
            version: SPEC_VERSION + 1
        })
    );
}

#[test]
fn validate_rejects_inconsistent_data() {
    let mut fewer_columns = sample_spec();
    fewer_columns.data.columns.pop();
    assert!(matches!(
        fewer_columns.validate(),
        Err(Error::InvalidSpec { .. })
    ));

    let mut ragged = sample_spec();
    ragged.data.columns[1].pop();
    assert!(matches!(ragged.validate(), Err(Error::InvalidSpec { .. })));

    let mut nan = sample_spec();
    nan.data.columns[1][0] = Value::Number(f64::NAN);
    assert!(matches!(nan.validate(), Err(Error::InvalidSpec { .. })));

    let mut bad_field = sample_spec();
    bad_field.encodings[0].field = 99;
    assert!(matches!(
        bad_field.validate(),
        Err(Error::InvalidSpec { .. })
    ));
}

#[test]
fn validate_rejects_bad_specs_coming_from_json() {
    let text = r#"{"spec_version":1,"kind":"bar","encodings":[{"channel":"x","field":5,"measure":"nominal"}],"data":{"fields":["a"],"columns":[[1]]}}"#;
    let spec: ChartSpec = serde_json::from_str(text).unwrap();
    assert!(spec.validate().is_err());
}

#[test]
fn value_number_turns_non_finite_into_null() {
    assert_eq!(Value::number(1.5), Value::Number(1.5));
    assert_eq!(Value::number(f64::NAN), Value::Null);
    assert_eq!(Value::number(f64::INFINITY), Value::Null);
    assert_eq!(Value::number(f64::NEG_INFINITY), Value::Null);
    round_trip(&Value::number(f64::NAN));
}

#[test]
fn debug_output_never_contains_user_data() {
    let secret = "s3cret-person@example.com";
    let profile = ColumnProfile {
        name: secret.into(),
        data_type: DataType::String,
        measure: MeasureType::Nominal,
        cardinality: 1,
        missing_ratio: 0.0,
    };
    let table = Table {
        schema: Schema {
            row_count: 1,
            columns: vec![profile.clone()],
        },
        columns: vec![Column::Text(TextColumn::from_iter([Some(secret)]))],
    };
    let mut spec = sample_spec();
    spec.data.fields[0] = secret.into();
    spec.data.columns[0][0] = Value::Text(secret.into());

    let columns = [
        Column::Integer(vec![Some(42_125)]),
        Column::Float(vec![Some(42.125)]),
        Column::Boolean(vec![Some(true)]),
        Column::Text(TextColumn::from_iter([Some(secret)])),
    ];
    let values = [
        Value::Number(42.125),
        Value::Bool(true),
        Value::Text(secret.into()),
    ];

    let bins = Bins {
        edges: vec![42.125, 43.0],
        counts: vec![42_125],
        values: 42_125,
    };

    let stats = kaleidata_core::box_stats(&[42.125, 43.0], 10).expect("values");
    let grouped = kaleidata_core::Distributions {
        keys: vec![Value::Text(secret.into())],
        values: vec![42.125],
        ends: vec![1],
    };

    let mut outputs = vec![
        format!("{stats:?}"),
        format!("{grouped:?}"),
        format!("{bins:?}"),
        format!("{profile:?}"),
        format!("{table:?}"),
        format!("{spec:?}"),
    ];
    outputs.extend(columns.iter().map(|c| format!("{c:?}")));
    outputs.extend(values.iter().map(|v| format!("{v:?}")));
    for text in outputs {
        for needle in [secret, "42.125", "42125", "true"] {
            assert!(!text.contains(needle), "leaked {needle}: {text}");
        }
    }
}

/// A rule can be implemented against the trait as designed in ADR-0004.
struct TableRule;

impl ChartRule for TableRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Table
    }

    fn conditions(&self) -> &'static Conditions {
        &Conditions {
            channels: &[],
            min_rows: 1,
            aggregates: &[],
            symmetric: false,
        }
    }

    fn candidates(&self, schema: &Schema) -> Candidates {
        let bindings = if schema.columns.is_empty() {
            Vec::new()
        } else {
            vec![Binding::default()]
        };
        Candidates {
            bindings,
            omitted: 0,
            at_least: false,
        }
    }

    fn build(&self, table: &Table, _binding: &Binding) -> Result<ChartSpec, Unrepresentable> {
        if table.schema.row_count == 0 {
            return Err(Unrepresentable::NotEnoughRows { min: 1, actual: 0 });
        }
        Ok(ChartSpec {
            spec_version: SPEC_VERSION,
            kind: self.kind(),
            encodings: Vec::new(),
            data: ChartData {
                fields: Vec::new(),
                columns: Vec::new(),
            },
        })
    }
}

#[test]
fn chart_rule_trait_is_implementable() {
    let rule = TableRule;
    let schema = sample_schema();
    assert_eq!(rule.candidates(&schema).bindings.len(), 1);

    let empty = Table {
        schema: Schema {
            row_count: 0,
            columns: Vec::new(),
        },
        columns: Vec::new(),
    };
    assert_eq!(rule.candidates(&empty.schema), Candidates::default());
    assert_eq!(
        rule.build(&empty, &Binding::default()),
        Err(Unrepresentable::NotEnoughRows { min: 1, actual: 0 })
    );
}

#[test]
fn treemap_kind_and_detail_channel_are_snake_case_strings() {
    assert_eq!(
        serde_json::to_value(ChartKind::Treemap).unwrap(),
        json!("treemap")
    );
    assert_eq!(
        serde_json::to_value(Channel::Detail).unwrap(),
        json!("detail")
    );
    round_trip(&ChartKind::Treemap);
    round_trip(&Channel::Detail);
}
