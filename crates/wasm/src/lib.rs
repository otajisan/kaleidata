//! WebAssembly bindings of `kaleidata-core`.
//!
//! Keep this boundary small: every exported function takes and returns plain
//! values and delegates to the core. Structured results cross the boundary as
//! JSON text, which the worker parses (no extra serializer in the bundle).

use kaleidata_core::Analysis;
use serde::Serialize;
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
    let outcome = match kaleidata_core::analyze(text, u64::from(seed)) {
        Ok(analysis) => Outcome::Ok { analysis },
        Err(error) => Outcome::Error { kind: error.kind() },
    };
    to_json(&outcome)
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
}
