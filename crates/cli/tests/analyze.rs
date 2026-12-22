//! Runs `kaleidata analyze` as a user would.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(path)
}

fn kaleidata(args: &[&str], stdin: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kaleidata"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    // The command may exit without reading standard input, as when its
    // arguments are refused, and then the pipe is closed under the write.
    if let Err(error) = child.stdin.take().expect("stdin").write_all(stdin) {
        assert_eq!(error.kind(), ErrorKind::BrokenPipe, "write stdin: {error}");
    }
    child.wait_with_output().expect("wait")
}

fn json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).expect("json")
}

/// A directory of its own for each test, removed first.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create dir");
    dir
}

#[test]
fn prints_the_analysis_of_a_file() {
    let path = fixture("csv/sales.csv");
    let output = kaleidata(&["analyze", path.to_str().expect("path")], b"");
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let result = json(&output.stdout);
    assert_eq!(result["status"], "ok");
    assert!(
        !result["analysis"]["specs"]
            .as_array()
            .expect("specs")
            .is_empty()
    );
}

#[test]
fn reads_standard_input() {
    let bytes = fs::read(fixture("json/objects.json")).expect("read");
    let from_stdin = kaleidata(&["analyze", "-"], &bytes);
    let path = fixture("json/objects.json");
    let from_file = kaleidata(&["analyze", path.to_str().expect("path")], b"");
    assert!(from_stdin.status.success());
    assert_eq!(from_stdin.stdout, from_file.stdout);
}

#[test]
fn writes_the_output_file() {
    let dir = scratch("writes_the_output_file");
    let out = dir.join("charts.json");
    let output = kaleidata(
        &[
            "analyze",
            "-",
            "--pretty",
            "-o",
            out.to_str().expect("path"),
        ],
        b"k,n\na,1\nb,2\n",
    );
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(json(&fs::read(&out).expect("read"))["status"], "ok");
}

#[test]
fn errors_show_no_data_and_write_nothing() {
    let dir = scratch("errors_show_no_data_and_write_nothing");
    let out = dir.join("charts.json");
    let output = kaleidata(
        &["analyze", "-", "-o", out.to_str().expect("path")],
        b"[{\"secret-name\": \"secret-value\"",
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("utf-8");
    assert_eq!(stderr, "error: cannot analyze the input: invalid_json\n");
    assert!(!out.exists());
}

#[test]
fn a_missing_output_directory_fails() {
    let dir = scratch("a_missing_output_directory_fails");
    let out = dir.join("missing/charts.json");
    let output = kaleidata(
        &["analyze", "-", "-o", out.to_str().expect("path")],
        b"k,n\na,1\n",
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("utf-8");
    assert!(stderr.starts_with("error: cannot write the output: "));
    assert!(!stderr.contains("missing"));
    assert_eq!(fs::read_dir(&dir).expect("read_dir").count(), 0);
}

#[test]
fn a_missing_file_is_not_named() {
    let dir = scratch("a_missing_file_is_not_named");
    let missing = dir.join("secret-file-name.csv");
    let output = kaleidata(&["analyze", missing.to_str().expect("path")], b"");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("utf-8");
    assert!(stderr.starts_with("error: cannot read the input: "));
    assert!(!stderr.contains("secret-file-name"));
}

#[test]
fn the_input_limit_is_inclusive_and_names_no_data() {
    const MB: usize = 1024 * 1024;
    let dir = scratch("the_input_limit_is_inclusive_and_names_no_data");
    // Blank lines are empty input: past the limit, but no data to analyze.
    let blank = vec![b'\n'; MB];
    let at_limit = dir.join("at-limit.csv");
    fs::write(&at_limit, &blank).expect("write");
    let at_limit = at_limit.to_str().expect("path");
    for output in [
        kaleidata(&["analyze", at_limit, "--max-input-mb", "1"], b""),
        kaleidata(&["analyze", "-", "--max-input-mb", "1"], &blank),
    ] {
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8(output.stderr).expect("utf-8");
        assert_eq!(stderr, "error: cannot analyze the input: empty_input\n");
    }

    // One byte more is refused, from a file or from standard input.
    let mut over = b"secret-column\nsecret-value\n".to_vec();
    over.resize(MB + 1, b'\n');
    let path = dir.join("secret-file-name.csv");
    fs::write(&path, &over).expect("write");
    let path = path.to_str().expect("path");
    for output in [
        kaleidata(&["analyze", path, "--max-input-mb", "1"], b""),
        kaleidata(&["analyze", "-", "--max-input-mb", "1"], &over),
    ] {
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).expect("utf-8");
        assert_eq!(
            stderr,
            "error: cannot read the input: larger than the limit of 1 MB \
             (raise it with --max-input-mb)\n"
        );
    }
}

#[test]
fn the_default_input_limit_is_128_mb() {
    let dir = scratch("the_default_input_limit_is_128_mb");
    let path = dir.join("large.csv");
    // A sparse file: no disk space, refused from its size before reading.
    let file = fs::File::create(&path).expect("create");
    file.set_len(128 * 1024 * 1024 + 1).expect("set_len");
    drop(file);
    let output = kaleidata(&["analyze", path.to_str().expect("path")], b"");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).expect("utf-8");
    assert!(stderr.contains("the limit of 128 MB"), "{stderr}");
}

#[test]
fn the_input_limit_must_be_positive() {
    let output = kaleidata(&["analyze", "-", "--max-input-mb", "0"], b"k,n\na,1\n");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn writes_an_html_page_with_the_web_app() {
    let dir = scratch("writes_an_html_page_with_the_web_app");
    let out = dir.join("charts.html");
    let path = fixture("csv/sales.csv");
    let output = kaleidata(
        &[
            "analyze",
            path.to_str().expect("path"),
            "--format",
            "html",
            "--theme",
            "dark",
            "-o",
            out.to_str().expect("path"),
        ],
        b"",
    );
    // `licenses` works if and only if the web app is in the binary.
    if !kaleidata(&["licenses"], b"").status.success() {
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8(output.stderr).expect("utf-8");
        assert!(stderr.starts_with("error: this binary was built without the web app"));
        assert!(!out.exists());
        return;
    }
    assert!(output.status.success());
    let html = fs::read_to_string(&out).expect("read");
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("content=\"default-src 'none'; script-src 'sha256-"));
    assert!(!html.contains("<!--"));
    // The page draws every chart of the JSON output, in the dark theme.
    let payload = html
        .split("<script type=\"application/json\" id=\"kaleidata\">")
        .nth(1)
        .and_then(|rest| rest.split("</script>").next())
        .expect("payload");
    let payload = json(payload.as_bytes());
    assert_eq!(payload["theme"]["dark"], true);
    let analysis = json(&kaleidata(&["analyze", path.to_str().expect("path")], b"").stdout);
    let specs = payload["charts"]
        .as_array()
        .expect("charts")
        .iter()
        .map(|chart| chart["spec"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        specs,
        *analysis["analysis"]["specs"].as_array().expect("specs")
    );
}

#[test]
fn options_of_the_other_format_are_refused() {
    for args in [
        &["analyze", "-", "--theme", "dark"][..],
        &["analyze", "-", "--format", "html", "--pretty"],
    ] {
        let output = kaleidata(args, b"k,n\na,1\n");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).expect("utf-8");
        assert!(stderr.starts_with("error: --"), "{stderr}");
    }
}
