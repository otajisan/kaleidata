//! The JSON shape of ChartSpec and related types is a contract with the front
//! end (ADR-0004). These tests pin it down.

use std::collections::BTreeMap;

use kaleidata_core::spec::{Aggregate, ChartData};
use kaleidata_core::table::Value;
use kaleidata_core::{
    Binding, Channel, ChartKind, ChartRule, ChartSpec, ColumnProfile, DataType, Encoding,
    MeasureType, SPEC_VERSION, Schema, Table, Unrepresentable,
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
            },
            Encoding {
                channel: Channel::Y,
                field: 1,
                measure: MeasureType::Quantitative,
                aggregate: Some(Aggregate::Sum),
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
            index: 0,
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
    };
    round_trip(&binding);
    assert_eq!(
        serde_json::to_value(&binding).unwrap(),
        json!({ "channels": { "x": 0, "y": 2 } })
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
fn spec_version_is_rejected_by_type_when_missing() {
    let mut value = serde_json::to_value(sample_spec()).unwrap();
    value.as_object_mut().unwrap().remove("spec_version");
    assert!(serde_json::from_value::<ChartSpec>(value).is_err());
}

/// A rule can be implemented against the trait as designed in ADR-0004.
struct TableRule;

impl ChartRule for TableRule {
    fn kind(&self) -> ChartKind {
        ChartKind::Table
    }

    fn candidates(&self, schema: &Schema) -> Vec<Binding> {
        if schema.columns.is_empty() {
            Vec::new()
        } else {
            vec![Binding::default()]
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
    assert_eq!(rule.candidates(&schema).len(), 1);

    let empty = Table {
        schema: Schema {
            row_count: 0,
            columns: Vec::new(),
        },
        columns: Vec::new(),
    };
    assert_eq!(rule.candidates(&empty.schema), Vec::new());
    assert_eq!(
        rule.build(&empty, &Binding::default()),
        Err(Unrepresentable::NotEnoughRows { min: 1, actual: 0 })
    );
}
