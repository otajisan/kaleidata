//! Runs `kaleidata analyze` as a user would.

use std::fs;
use std::io::Write;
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
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin)
        .expect("write stdin");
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
