//! WebAssembly bindings of `kaleidata-core`.
//!
//! Keep this boundary small: every exported function takes and returns plain
//! values and delegates to the core. Structured results cross the boundary as
//! JSON text, which the worker parses (no extra serializer in the bundle).

use std::cell::RefCell;

use kaleidata_core::{Analysis, Binding, Channel, ChartKind, ChartSpec, Table, Unrepresentable};
use serde::de::IntoDeserializer;
use serde::de::value::StrDeserializer;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::wasm_bindgen;

/// Returns the version of the bundled `kaleidata-core`.
#[wasm_bindgen]
pub fn version() -> String {
    kaleidata_core::version().to_owned()
}

/// Detects the character encoding of a whole file.
///
/// Returns the JSON of `kaleidata_core::DetectedEncoding`, for example
/// `{"encoding":"shift_jis","bom_len":0,"has_invalid_bytes":false}`.
#[wasm_bindgen]
pub fn detect_encoding(bytes: &[u8]) -> String {
    to_json(&kaleidata_core::detect_encoding(bytes))
}

thread_local! {
    /// Table of the last file read, kept for [`rebuild`] (ADR-0020). It stays
    /// in the memory of the worker and is dropped before the next file.
    static TABLE: RefCell<Option<Table>> = const { RefCell::new(None) };
}

/// Result of [`analyze`], as sent to the worker.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Outcome {
    /// The input was read; `analysis` lists the charts.
    Ok { analysis: Analysis },
    /// The input could not be read. `kind` names the error and holds no user
    /// data.
    Error { kind: &'static str },
}

/// Reads decoded text and lists the charts it supports.
///
/// Returns JSON: `{"status":"ok","analysis":{...}}` with the fields of
/// `kaleidata_core::Analysis`, or `{"status":"error","kind":"..."}` where
/// `kind` is `kaleidata_core::Error::kind`.
#[wasm_bindgen]
pub fn analyze(text: &str, seed: u32) -> String {
    // Free the memory of the previous file first.
    TABLE.set(None);
    let outcome = match kaleidata_core::read_table(text) {
        Ok((table, format)) => {
            let analysis = kaleidata_core::analyze_table(&table, format, u64::from(seed));
            TABLE.set(Some(table));
            Outcome::Ok { analysis }
        }
        Err(error) => Outcome::Error { kind: error.kind() },
    };
    to_json(&outcome)
}

/// Result of [`rebuild`], as sent to the worker.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Rebuilt {
    Ok {
        spec: ChartSpec,
    },
    /// The chart cannot be drawn; the reason holds column indexes only.
    Rejected {
        reason: Unrepresentable,
    },
    Error {
        kind: &'static str,
    },
}

/// Builds one chart of the last file passed to [`analyze`] from an edited
/// binding (ADR-0020).
///
/// `channels` holds comma-separated channel names and `columns` the column
/// index of each, for example `"x,y"` and `[0, 1]`; `aggregate` is empty for
/// the automatic one. (Plain arguments: parsing a JSON request would add about
/// 2 KB to the bundle.)
///
/// Returns JSON: `{"status":"ok","spec":{...}}`,
/// `{"status":"rejected","reason":{...}}`, or `{"status":"error","kind":...}`
/// with `no_table` (no file was read) or `invalid_request`.
#[wasm_bindgen]
pub fn rebuild(kind: &str, channels: &str, columns: &[u32], aggregate: &str, seed: u32) -> String {
    let outcome = match request(kind, channels, columns, aggregate) {
        None => Rebuilt::Error {
            kind: "invalid_request",
        },
        Some((kind, binding)) => TABLE.with_borrow(|table| match table {
            None => Rebuilt::Error { kind: "no_table" },
            Some(table) => match kaleidata_core::rebuild(table, kind, &binding, u64::from(seed)) {
                Ok(spec) => Rebuilt::Ok { spec },
                Err(reason) => Rebuilt::Rejected { reason },
            },
        }),
    };
    to_json(&outcome)
}

/// Reads the arguments of [`rebuild`]; `None` if a name is unknown or the
/// channels and columns do not pair up.
fn request(
    kind: &str,
    channels: &str,
    columns: &[u32],
    aggregate: &str,
) -> Option<(ChartKind, Binding)> {
    let mut binding = Binding::default();
    let mut names = channels.split(',').filter(|name| !name.is_empty());
    for &column in columns {
        let channel = named::<Channel>(names.next()?)?;
        binding.channels.insert(channel, column as usize);
    }
    if names.next().is_some() {
        return None;
    }
    if !aggregate.is_empty() {
        binding.aggregate = Some(named(aggregate)?);
    }
    Some((named(kind)?, binding))
}

/// The plain enum value with this name in the JSON form.
fn named<'de, T: Deserialize<'de>>(name: &'de str) -> Option<T> {
    let name: StrDeserializer<'de, serde::de::value::Error> = name.into_deserializer();
    T::deserialize(name).ok()
}

/// Serializes a value made only of strings, finite numbers and plain enums,
/// which cannot fail. Falls back to an error outcome just in case.
fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| r#"{"status":"error","kind":"internal"}"#.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_delegates_to_core() {
        assert_eq!(version(), kaleidata_core::version());
    }

    #[test]
    fn detect_encoding_returns_core_json() {
        let json: serde_json::Value =
            serde_json::from_str(&detect_encoding(b"a,b\n1,2\n")).expect("json");
        assert_eq!(json["encoding"], "utf-8");
        assert_eq!(json["has_invalid_bytes"], false);
    }

    #[test]
    fn analyze_returns_specs() {
        let json: serde_json::Value =
            serde_json::from_str(&analyze("k,n\na,1\nb,2\na,3\n", 0)).expect("json");
        assert_eq!(json["status"], "ok");
        assert_eq!(json["analysis"]["format"]["type"], "delimited");
        assert!(
            !json["analysis"]["specs"]
                .as_array()
                .expect("array")
                .is_empty()
        );
    }

    #[test]
    fn analyze_errors_carry_the_kind_only() {
        assert_eq!(
            analyze("  \n", 0),
            r#"{"status":"error","kind":"empty_input"}"#
        );
    }

    #[test]
    fn rebuild_uses_the_table_of_the_last_file() {
        let json = |text: &str| -> serde_json::Value { serde_json::from_str(text).expect("json") };
        let no_table = r#"{"status":"error","kind":"no_table"}"#;
        let max = || rebuild("bar", "x,y", &[0, 1], "max", 0);
        // Tests run on their own threads, so no file was read yet.
        assert_eq!(max(), no_table);
        analyze("k,n\na,1\nb,2\na,3\n", 0);
        let outcome = json(&max());
        assert_eq!(outcome["status"], "ok");
        assert_eq!(
            outcome["spec"]["data"]["columns"][1],
            serde_json::json!([3.0, 2.0])
        );
        let outcome = json(&rebuild("bar", "x", &[9], "", 0));
        assert_eq!(outcome["status"], "rejected");
        assert_eq!(outcome["reason"]["reason"], "missing_column");
        for (kind, channels, columns, aggregate) in [
            ("nope", "x", &[0][..], ""),
            ("bar", "nope", &[0], ""),
            ("bar", "x", &[0], "nope"),
            ("bar", "x", &[0, 1], ""),
            ("bar", "x,y", &[0], ""),
        ] {
            assert_eq!(
                rebuild(kind, channels, columns, aggregate, 0),
                r#"{"status":"error","kind":"invalid_request"}"#
            );
        }
        // A file that cannot be read leaves no table of the one before.
        analyze(" ", 0);
        assert_eq!(max(), no_table);
    }
}
