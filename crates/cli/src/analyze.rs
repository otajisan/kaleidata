//! `kaleidata analyze`: lists the charts of a file as JSON (ADR-0027).
//!
//! The output has the shape of the web worker's result, with the keys of the
//! core. Errors name their kind only: never print values, column names or the
//! path, which can end up in logs.

use std::borrow::Cow;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use kaleidata_core::{Analysis, DetectedEncoding, TextEncoding};
use serde::Serialize;

/// What to read and where to write.
pub struct Options {
    /// File to read; `-` reads standard input.
    pub input: PathBuf,
    /// File to write; standard output if `None`.
    pub output: Option<PathBuf>,
    /// Seed for sampling.
    pub seed: u64,
    /// Indent the JSON.
    pub pretty: bool,
}

/// Why `analyze` failed. Holds no user data.
#[derive(Debug)]
pub enum AnalyzeError {
    /// The input could not be read from the disk or standard input.
    Read(io::Error),
    /// The input was read but is not data the core can read; holds
    /// `kaleidata_core::Error::kind`.
    Data(&'static str),
    /// The output could not be written.
    Write(io::Error),
    /// The result could not be serialized.
    Serialize,
}

impl fmt::Display for AnalyzeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalyzeError::Read(error) => write!(f, "cannot read the input: {error}"),
            AnalyzeError::Data(kind) => write!(f, "cannot analyze the input: {kind}"),
            AnalyzeError::Write(error) => write!(f, "cannot write the output: {error}"),
            AnalyzeError::Serialize => f.write_str("cannot serialize the result"),
        }
    }
}

impl std::error::Error for AnalyzeError {}

/// The result as printed; the same shape as the worker's, in snake case.
/// No `Debug`: the analysis holds user data.
#[derive(Serialize)]
struct Report {
    status: &'static str,
    encoding: TextEncoding,
    has_invalid_bytes: bool,
    analysis: Analysis,
}

/// Runs `kaleidata analyze`. Writes nothing when the input cannot be read.
pub fn run(options: &Options) -> Result<(), AnalyzeError> {
    let bytes = read_input(&options.input).map_err(AnalyzeError::Read)?;
    let mut json = report(&bytes, options.seed, options.pretty)?;
    drop(bytes);
    json.push('\n');
    match &options.output {
        Some(path) => fs::write(path, json).map_err(AnalyzeError::Write),
        None => match io::stdout().lock().write_all(json.as_bytes()) {
            // Closed early, as by `kaleidata analyze data.csv | head`.
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
            result => result.map_err(AnalyzeError::Write),
        },
    }
}

fn read_input(path: &Path) -> io::Result<Vec<u8>> {
    if path.as_os_str() == "-" {
        let mut bytes = Vec::new();
        io::stdin().lock().read_to_end(&mut bytes)?;
        Ok(bytes)
    } else {
        fs::read(path)
    }
}

/// Decodes the bytes, lists their charts, and serializes the report.
fn report(bytes: &[u8], seed: u64, pretty: bool) -> Result<String, AnalyzeError> {
    let (detected, text) = decode(bytes);
    let analysis =
        kaleidata_core::analyze(&text, seed).map_err(|error| AnalyzeError::Data(error.kind()))?;
    let report = Report {
        status: "ok",
        encoding: detected.encoding,
        has_invalid_bytes: detected.has_invalid_bytes,
        analysis,
    };
    let json = if pretty {
        serde_json::to_string_pretty(&report)
    } else {
        serde_json::to_string(&report)
    };
    json.map_err(|_| AnalyzeError::Serialize)
}

/// Converts the bytes to text with the encoding the core detects (ADR-0006).
/// The byte order mark is dropped; invalid bytes become U+FFFD.
fn decode(bytes: &[u8]) -> (DetectedEncoding, Cow<'_, str>) {
    let detected = kaleidata_core::detect_encoding(bytes);
    let encoding = encoding_rs::Encoding::for_label(detected.encoding.label().as_bytes())
        .unwrap_or(encoding_rs::UTF_8);
    let body = bytes.get(detected.bom_len..).unwrap_or_default();
    let (text, _) = encoding.decode_without_bom_handling(body);
    (detected, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($path:literal) => {
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fixtures/",
                $path
            ))
        };
    }

    fn analyzed(bytes: &[u8]) -> serde_json::Value {
        analyzed_with_seed(bytes, 0)
    }

    fn analyzed_with_seed(bytes: &[u8], seed: u64) -> serde_json::Value {
        serde_json::from_str(&report(bytes, seed, false).expect("report")).expect("json")
    }

    #[test]
    fn reports_the_charts_of_delimited_and_json_files() {
        for bytes in [
            &fixture!("csv/sales.csv")[..],
            fixture!("csv/sales.tsv"),
            fixture!("json/objects.json"),
            fixture!("json/events.ndjson"),
        ] {
            let json = analyzed(bytes);
            assert_eq!(json["status"], "ok");
            assert_eq!(json["encoding"], "utf-8");
            assert_eq!(json["has_invalid_bytes"], false);
            assert!(
                !json["analysis"]["specs"]
                    .as_array()
                    .expect("specs")
                    .is_empty()
            );
        }
    }

    #[test]
    fn decodes_other_encodings_and_drops_the_bom() {
        for (bytes, encoding, names, rows) in [
            (
                &fixture!("encoding/shift_jis.csv")[..],
                "shift_jis",
                &["地域", "商品", "数量", "備考"][..],
                3,
            ),
            (
                fixture!("encoding/utf16le.tsv"),
                "utf-16le",
                &["地域", "数量"],
                2,
            ),
            (
                fixture!("encoding/utf8_bom.csv"),
                "utf-8",
                &["地域", "数量"],
                1,
            ),
        ] {
            let json = analyzed(bytes);
            assert_eq!(json["encoding"], encoding);
            assert_eq!(json["has_invalid_bytes"], false);
            let schema = &json["analysis"]["schema"];
            let found = schema["columns"]
                .as_array()
                .expect("columns")
                .iter()
                .map(|column| column["name"].as_str().expect("name"))
                .collect::<Vec<_>>();
            assert_eq!(found, names);
            assert_eq!(schema["row_count"], rows);
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_output() {
        let bytes = fixture!("csv/many_numbers.csv");
        assert_eq!(
            report(bytes, 7, false).expect("report"),
            report(bytes, 7, false).expect("report")
        );
        let pretty = report(bytes, 7, true).expect("report");
        assert!(pretty.contains('\n'));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&pretty).expect("json"),
            analyzed_with_seed(bytes, 7)
        );
    }

    #[test]
    fn errors_name_the_kind_only() {
        for (bytes, kind) in [
            (&b""[..], "empty_input"),
            (b" \n\t\n", "empty_input"),
            (b"[{\"secret\": 1", "invalid_json"),
        ] {
            let error = report(bytes, 0, false).expect_err("error");
            assert_eq!(
                error.to_string(),
                format!("cannot analyze the input: {kind}")
            );
        }
    }
}
