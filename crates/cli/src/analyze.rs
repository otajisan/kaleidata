//! `kaleidata analyze`: lists the charts of a file as JSON (ADR-0027), or
//! draws them in an HTML page that works offline (ADR-0028).
//!
//! The JSON has the shape of the web worker's result, with the keys of the
//! core. Errors name their kind only: never print values, column names or the
//! path, which can end up in logs.

use std::borrow::Cow;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process;

use clap::ValueEnum;
use kaleidata_core::{Analysis, DetectedEncoding, TextEncoding};
use serde::Serialize;

use crate::site;
use crate::viewer::{self, Viewer};

/// The web app's seed (`DEFAULT_SEED`), so that both give the same charts.
pub const DEFAULT_SEED: u32 = 0x6b61_6c65;

/// Title of the HTML page, as the web app names a page of many charts.
const TITLE: &str = "kaleidata";

/// Largest input read by default, in MB (ADR-0029). Data takes about 5 times
/// its size in memory, and up to about 30 times when most cells are empty.
pub const DEFAULT_MAX_INPUT_MB: u64 = 128;

/// Bytes in an MB, as in the web app's limit.
const MB: u64 = 1024 * 1024;

/// What to write.
#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    /// The analysis, with the specs of the charts.
    Json,
    /// A page that draws every chart, offline.
    Html,
}

/// Colours of an HTML page (ADR-0019).
#[derive(Clone, Copy, ValueEnum)]
pub enum Theme {
    /// Dark on white.
    Light,
    /// Light on dark.
    Dark,
    /// Light, with colours told apart with colour vision deficiencies.
    ColorSafe,
}

impl Theme {
    /// The name of the theme in the web app.
    fn name(self) -> &'static str {
        let [light, dark, color_safe] = viewer::THEMES;
        match self {
            Theme::Light => light,
            Theme::Dark => dark,
            Theme::ColorSafe => color_safe,
        }
    }
}

/// What to read and where to write.
pub struct Options {
    /// File to read; `-` reads standard input.
    pub input: PathBuf,
    /// File to write; standard output if `None`.
    pub output: Option<PathBuf>,
    pub format: Format,
    /// Theme of the HTML page.
    pub theme: Theme,
    /// Seed for sampling; 32 bits, as in the web app, so that both give the
    /// same charts for the same seed.
    pub seed: u32,
    /// Indent the JSON.
    pub pretty: bool,
    /// Largest input to read, in MB; larger inputs are refused.
    pub max_input_mb: u64,
}

/// Why `analyze` failed. Holds no user data.
#[derive(Debug)]
pub enum AnalyzeError {
    /// The input could not be read from the disk or standard input.
    Read(io::Error),
    /// The input is larger than the limit, in MB.
    TooLarge { limit_mb: u64 },
    /// The input was read but is not data the core can read; holds
    /// `kaleidata_core::Error::kind`.
    Data(&'static str),
    /// The output could not be written.
    Write(io::Error),
    /// The result could not be serialized.
    Serialize,
    /// HTML needs the viewer of the web build, which is not in this binary.
    NoViewer,
    /// The viewer in this binary is not one this code can fill.
    BadViewer,
}

impl fmt::Display for AnalyzeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalyzeError::Read(error) => write!(f, "cannot read the input: {error}"),
            AnalyzeError::TooLarge { limit_mb } => write!(
                f,
                "cannot read the input: larger than the limit of {limit_mb} MB \
                 (raise it with --max-input-mb)"
            ),
            AnalyzeError::Data(kind) => write!(f, "cannot analyze the input: {kind}"),
            AnalyzeError::Write(error) => write!(f, "cannot write the output: {error}"),
            AnalyzeError::Serialize => f.write_str("cannot serialize the result"),
            AnalyzeError::NoViewer => f.write_str(
                "this binary was built without the web app, which HTML needs. \
                 Run `pnpm build`, then build kaleidata-cli again.",
            ),
            AnalyzeError::BadViewer => f.write_str(
                "the web app in this binary cannot make HTML. \
                 Run `pnpm build`, then build kaleidata-cli again.",
            ),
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

/// Runs `kaleidata analyze`. Leaves no output file when it fails.
pub fn run(options: &Options) -> Result<(), AnalyzeError> {
    // Checked first: without a viewer, the input need not be read.
    let viewer = match options.format {
        Format::Json => None,
        Format::Html => Some(embedded_viewer()?),
    };
    let bytes = read_input(&options.input, options.max_input_mb)?;
    let report = report(bytes, options.seed)?;
    let text = match viewer {
        None => json(&report, options.pretty)? + "\n",
        Some(viewer) => viewer
            .page(&report.analysis.specs, options.theme.name(), TITLE)
            .map_err(|_| AnalyzeError::Serialize)?,
    };
    drop(report);
    match &options.output {
        Some(path) => write_file(path, text.as_bytes()).map_err(AnalyzeError::Write),
        None => match io::stdout().lock().write_all(text.as_bytes()) {
            // Closed early, as by `kaleidata analyze data.csv | head`.
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
            result => result.map_err(AnalyzeError::Write),
        },
    }
}

/// Writes the whole file or nothing: a temporary file next to it is renamed
/// over it. The file holds user data, so on Unix only the owner can read it;
/// and a link planted at the path is replaced, not followed.
fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "the output is not a file name")
    })?;
    let mut temporary_name = std::ffi::OsString::from(".");
    temporary_name.push(name);
    temporary_name.push(format!(".{}.tmp", process::id()));
    let temporary = path.with_file_name(temporary_name);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&temporary)?;
    let written = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            drop(file);
            fs::rename(&temporary, path)
        });
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

fn embedded_viewer() -> Result<Viewer, AnalyzeError> {
    let bytes = site::viewer().map_err(|_| AnalyzeError::NoViewer)?;
    Viewer::parse(bytes).ok_or(AnalyzeError::BadViewer)
}

/// Reads the whole input, or fails if it has more than `limit_mb` MB.
fn read_input(path: &Path, limit_mb: u64) -> Result<Vec<u8>, AnalyzeError> {
    let limit = limit_mb.saturating_mul(MB);
    let read = if path.as_os_str() == "-" {
        read_at_most(io::stdin().lock(), limit, 0)
    } else {
        let file = File::open(path).map_err(AnalyzeError::Read)?;
        // The size of a regular file is known: refuse it before reading.
        let size = file.metadata().map_or(0, |metadata| metadata.len());
        if size > limit {
            return Err(AnalyzeError::TooLarge { limit_mb });
        }
        read_at_most(file, limit, size)
    };
    read.map_err(AnalyzeError::Read)?
        .ok_or(AnalyzeError::TooLarge { limit_mb })
}

/// Reads to the end, or returns `None` as soon as there are more than
/// `limit` bytes, so that a large input is never read whole. `size` is the
/// expected length, to allocate once (one byte more, for the read that finds
/// the end).
fn read_at_most(reader: impl Read, limit: u64, size: u64) -> io::Result<Option<Vec<u8>>> {
    let capacity = size.min(limit).saturating_add(1);
    let mut bytes = Vec::with_capacity(usize::try_from(capacity).unwrap_or(0));
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

/// Decodes the bytes and lists their charts.
fn report(bytes: Vec<u8>, seed: u32) -> Result<Report, AnalyzeError> {
    let (detected, read) = {
        let (detected, text) = decode(&bytes);
        (detected, kaleidata_core::read_raw(&text))
    };
    // The raw table owns its cells: free the input before typing them.
    drop(bytes);
    let (raw, format) = read.map_err(|error| AnalyzeError::Data(error.kind()))?;
    let table = kaleidata_core::infer(raw);
    let analysis = kaleidata_core::analyze_table(&table, format, u64::from(seed));
    Ok(Report {
        status: "ok",
        encoding: detected.encoding,
        has_invalid_bytes: detected.has_invalid_bytes,
        analysis,
    })
}

fn json(report: &Report, pretty: bool) -> Result<String, AnalyzeError> {
    let json = if pretty {
        serde_json::to_string_pretty(report)
    } else {
        serde_json::to_string(report)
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

    fn analyzed_with_seed(bytes: &[u8], seed: u32) -> serde_json::Value {
        serde_json::from_str(&json_text(bytes, seed, false)).expect("json")
    }

    fn json_text(bytes: &[u8], seed: u32, pretty: bool) -> String {
        json(&report(bytes.to_vec(), seed).expect("report"), pretty).expect("json")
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
    fn reports_invalid_bytes_and_utf16be() {
        // Valid neither as UTF-8 nor as Shift_JIS: decoded as UTF-8 with U+FFFD.
        let json = analyzed(b"k,n\n\xff\xfe\xfd,1\nb,2\n");
        assert_eq!(json["encoding"], "utf-8");
        assert_eq!(json["has_invalid_bytes"], true);
        assert_eq!(json["analysis"]["schema"]["row_count"], 2);

        let mut utf16be = vec![0xfe, 0xff];
        for unit in "地域,数量\n東,1\n西,2\n".encode_utf16() {
            utf16be.extend(unit.to_be_bytes());
        }
        let json = analyzed(&utf16be);
        assert_eq!(json["encoding"], "utf-16be");
        assert_eq!(json["has_invalid_bytes"], false);
        assert_eq!(json["analysis"]["schema"]["columns"][0]["name"], "地域");
    }

    #[test]
    fn writes_the_whole_file_or_nothing() {
        let dir = std::env::temp_dir().join(format!("kaleidata-write-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        let path = dir.join("out.json");
        fs::write(&path, "old").expect("write");
        write_file(&path, b"new").expect("write_file");
        assert_eq!(fs::read(&path).expect("read"), b"new");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("metadata").permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(write_file(&dir.join("missing/out.json"), b"new").is_err());
        assert!(write_file(&dir, b"new").is_err());
        // Only the written file is left: no temporary ones.
        let names = fs::read_dir(&dir)
            .expect("read_dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect::<Vec<_>>();
        assert_eq!(names, ["out.json"]);
        fs::remove_dir_all(&dir).expect("remove dir");
    }

    #[test]
    fn the_same_seed_gives_the_same_output() {
        let bytes = fixture!("csv/many_numbers.csv");
        assert_eq!(json_text(bytes, 7, false), json_text(bytes, 7, false));
        let pretty = json_text(bytes, 7, true);
        assert!(pretty.contains('\n'));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&pretty).expect("json"),
            analyzed_with_seed(bytes, 7)
        );
    }

    #[test]
    fn the_default_seed_is_the_web_apps() {
        // Sampled data gives the same charts in both only with the same seed.
        let client = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/web/src/lib/worker/client.ts"
        ));
        assert!(client.contains(&format!("export const DEFAULT_SEED = {DEFAULT_SEED:#x};")));
    }

    #[test]
    fn reads_up_to_the_limit_and_no_further() {
        let bytes = [7u8; 10];
        let read = |reader: &[u8], limit, size| read_at_most(reader, limit, size).expect("read");
        assert_eq!(read(&bytes, 10, 10), Some(bytes.to_vec()));
        assert_eq!(read(&bytes, 10, 0), Some(bytes.to_vec()));
        assert_eq!(read(&bytes, 9, 10), None);
        assert_eq!(read(b"", 0, 0), Some(Vec::new()));
        assert_eq!(read(b"x", 0, 0), None);
        // Stops after one byte past the limit, even when the input never ends.
        assert_eq!(read_at_most(io::repeat(0), 5, 0).expect("read"), None);
    }

    #[test]
    fn the_default_input_limit_is_documented() {
        // ADR-0029, docs/self-hosting.md and `--help`.
        assert_eq!(DEFAULT_MAX_INPUT_MB * MB, 128 * 1024 * 1024);
        assert_eq!(
            AnalyzeError::TooLarge { limit_mb: 128 }.to_string(),
            "cannot read the input: larger than the limit of 128 MB \
             (raise it with --max-input-mb)"
        );
    }

    #[test]
    fn errors_name_the_kind_only() {
        for (bytes, kind) in [
            (&b""[..], "empty_input"),
            (b" \n\t\n", "empty_input"),
            (b"[{\"secret\": 1", "invalid_json"),
        ] {
            let Err(error) = report(bytes.to_vec(), 0) else {
                panic!("no error");
            };
            assert_eq!(
                error.to_string(),
                format!("cannot analyze the input: {kind}")
            );
        }
    }
}
