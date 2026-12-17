//! Embeds the built web app (`apps/web/build`) for `kaleidata serve`.
//!
//! Without a build the crate still compiles, so that `cargo test` and
//! `cargo clippy` need no Node.js; `serve` then explains what is missing.

use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-env-changed=KALEIDATA_REQUIRE_WEB");
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let web = manifest_dir.join("../../apps/web/build");
    println!("cargo:rerun-if-changed={}", web.display());

    let mut files = Vec::new();
    if web.join("index.html").is_file() {
        collect(&web, "", &mut files)?;
        files.sort();
    } else if env::var_os("KALEIDATA_REQUIRE_WEB").is_some_and(|value| !value.is_empty()) {
        return Err(io::Error::other(
            "apps/web/build is missing. Run `pnpm build` first.",
        ));
    }

    let mut code = String::from("&[\n");
    for (name, path) in files {
        let mut hasher = DefaultHasher::new();
        fs::read(&path)?.hash(&mut hasher);
        let etag = format!("\"{:016x}\"", hasher.finish());
        let path = path.canonicalize()?;
        writeln!(
            code,
            "File {{ path: {name:?}, etag: {etag:?}, body: include_bytes!({path:?}) }},"
        )
        .map_err(io::Error::other)?;
    }
    code.push_str("]\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default());
    fs::write(out.join("files.rs"), code)
}

/// Lists the files below `dir`, named by their URL path without the first `/`.
fn collect(dir: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::Error::other("A file name in apps/web/build is not UTF-8."))?;
        let name = format!("{prefix}{name}");
        if entry.file_type()?.is_dir() {
            collect(&entry.path(), &format!("{name}/"), files)?;
        } else {
            files.push((name, entry.path()));
        }
    }
    Ok(())
}
