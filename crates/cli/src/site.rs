//! Answers requests from the files of the web app embedded in the binary.

use axum::body::Body;
use axum::http::header::{ALLOW, CACHE_CONTROL, CONTENT_TYPE, ETAG, LOCATION};
use axum::http::{HeaderValue, Method, Response, StatusCode};

use crate::headers::HeaderRules;

/// A file of the web app.
pub struct File {
    /// URL path without the first `/`.
    path: &'static str,
    /// Quoted hash of the body.
    etag: &'static str,
    body: &'static [u8],
}

/// What `build.rs` found in `apps/web/build`; empty without a web build.
static EMBEDDED: &[File] = include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// Holds the header rules. It is not served, as on Cloudflare.
const HEADERS_FILE: &str = "_headers";

/// The template of saved HTML files that the web build writes for the CLI
/// (`VIEWER_FILE` in `apps/web/src/viewer/template.ts`, ADR-0028).
const VIEWER_FILE: &str = "_viewer.json";

fn embedded_file(path: &str) -> Result<&'static [u8], SiteError> {
    EMBEDDED
        .iter()
        .find(|file| file.path == path)
        .map(|file| file.body)
        .ok_or(SiteError::NotEmbedded)
}

/// The licenses of everything in this binary, as the web build collected them.
pub fn licenses() -> Result<&'static [u8], SiteError> {
    embedded_file("licenses.txt")
}

/// The viewer file of the web build, for `analyze --format html`.
pub fn viewer() -> Result<&'static [u8], SiteError> {
    embedded_file(VIEWER_FILE)
}

/// The web app and the headers it has to be served with.
pub struct Site {
    files: &'static [File],
    rules: HeaderRules,
}

/// Why there is no site to serve.
#[derive(Debug, PartialEq)]
pub enum SiteError {
    /// The binary was built without the web app.
    NotEmbedded,
    /// Without its headers the worker would run without a CSP (ADR-0024).
    BadHeaders,
}

impl std::fmt::Display for SiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotEmbedded => {
                "this binary was built without the web app. \
                 Run `pnpm build`, then build kaleidata-cli again."
            }
            Self::BadHeaders => "the _headers file of the embedded web app is missing or invalid.",
        })
    }
}

impl std::error::Error for SiteError {}

impl Site {
    /// The site embedded in this binary.
    pub fn embedded() -> Result<Self, SiteError> {
        Self::new(EMBEDDED)
    }

    fn new(files: &'static [File]) -> Result<Self, SiteError> {
        if files.is_empty() {
            return Err(SiteError::NotEmbedded);
        }
        let rules = files
            .iter()
            .find(|file| file.path == HEADERS_FILE)
            .and_then(|file| std::str::from_utf8(file.body).ok())
            .and_then(|text| HeaderRules::parse(text).ok())
            .ok_or(SiteError::BadHeaders)?;
        Ok(Self { files, rules })
    }

    fn find(&self, path: &str) -> Option<&'static File> {
        self.files
            .iter()
            .find(|file| file.path == path && path != HEADERS_FILE)
    }

    /// Answers a request. Paths are only looked up in the embedded list, never
    /// on disk, so they need no decoding or cleaning.
    pub fn respond(
        &self,
        method: &Method,
        path: &str,
        if_none_match: Option<&HeaderValue>,
    ) -> Response<Body> {
        if method != Method::GET && method != Method::HEAD {
            let mut response = plain(StatusCode::METHOD_NOT_ALLOWED);
            response
                .headers_mut()
                .insert(ALLOW, HeaderValue::from_static("GET, HEAD"));
            return response;
        }
        let name = path.strip_prefix('/').unwrap_or(path);
        let file = if name.is_empty() || name.ends_with('/') {
            self.find(&format!("{name}index.html"))
        } else {
            self.find(name)
        };
        let Some(file) = file else {
            // Links in a page are relative to its directory, so the slash matters.
            if self.find(&format!("{name}/index.html")).is_some()
                && let Ok(location) = HeaderValue::from_str(&format!("/{name}/"))
            {
                let mut response = plain(StatusCode::PERMANENT_REDIRECT);
                response.headers_mut().insert(LOCATION, location);
                return response;
            }
            return plain(StatusCode::NOT_FOUND);
        };

        let unchanged = if_none_match.is_some_and(|value| matches_etag(value, file.etag));
        // The server drops the body of a response to HEAD, keeping its length.
        let mut response = if unchanged {
            let mut response = Response::new(Body::empty());
            *response.status_mut() = StatusCode::NOT_MODIFIED;
            response
        } else {
            Response::new(Body::from(file.body))
        };
        let headers = response.headers_mut();
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static(content_type(file.path)),
        );
        headers.insert(ETAG, HeaderValue::from_static(file.etag));
        // Ask again each time, unless a rule says otherwise.
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
        self.rules.apply(path, headers);
        response
    }
}

/// A response with the status as its text. It gets no header rules: they would
/// let browsers keep an error under `/_app/immutable/` for a year.
fn plain(status: StatusCode) -> Response<Body> {
    let mut response = Response::new(Body::from(status.canonical_reason().unwrap_or_default()));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
}

fn matches_etag(if_none_match: &HeaderValue, etag: &str) -> bool {
    if_none_match.to_str().is_ok_and(|value| {
        value
            .split(',')
            .map(str::trim)
            .any(|tag| tag == "*" || tag.strip_prefix("W/").unwrap_or(tag) == etag)
    })
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("txt") => "text/plain; charset=utf-8",
        Some("json") => "application/json",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn file(path: &'static str, body: &'static [u8]) -> File {
        File {
            path,
            etag: "\"abc\"",
            body,
        }
    }

    static FILES: &[File] = &[
        file(
            "_headers",
            b"/*\n  X-Page: 1\n/w/*\n  ! X-Page\n  X-Worker: 1\n  ! Cache-Control\n  Cache-Control: immutable\n",
        ),
        file("index.html", b"home"),
        file("privacy/index.html", b"privacy"),
        file("w/core.wasm", b"wasm"),
    ];

    fn get(path: &str) -> Response<Body> {
        let site = Site::new(FILES).unwrap();
        site.respond(&Method::GET, path, None)
    }

    #[test]
    fn serves_files_with_their_type_and_headers() {
        let page = get("/");
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()[CONTENT_TYPE], "text/html; charset=utf-8");
        assert_eq!(page.headers()[CACHE_CONTROL], "no-cache");
        assert_eq!(page.headers()["x-page"], "1");

        let wasm = get("/w/core.wasm");
        assert_eq!(wasm.headers()[CONTENT_TYPE], "application/wasm");
        assert_eq!(wasm.headers()[CACHE_CONTROL], "immutable");
        assert_eq!(wasm.headers()["x-worker"], "1");
        assert!(!wasm.headers().contains_key("x-page"));
    }

    #[test]
    fn serves_directories_with_a_slash_only() {
        assert_eq!(get("/privacy/").status(), StatusCode::OK);
        let redirect = get("/privacy");
        assert_eq!(redirect.status(), StatusCode::PERMANENT_REDIRECT);
        assert_eq!(redirect.headers()[LOCATION], "/privacy/");
    }

    #[test]
    fn finds_nothing_outside_the_list() {
        for path in [
            "/_headers",
            "/w/missing.js",
            "/w",
            "/../Cargo.toml",
            "/%2e%2e/Cargo.toml",
            "//example.com",
            "//privacy",
            "//",
            "*",
        ] {
            let response = get(path);
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
            assert_eq!(response.headers()[CACHE_CONTROL], "no-cache", "{path}");
        }
    }

    #[test]
    fn refuses_other_methods() {
        let site = Site::new(FILES).unwrap();
        let response = site.respond(&Method::POST, "/", None);
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers()[ALLOW], "GET, HEAD");
        let head = site.respond(&Method::HEAD, "/", None);
        assert_eq!(head.status(), StatusCode::OK);
    }

    #[test]
    fn an_unchanged_file_is_not_sent_again() {
        let site = Site::new(FILES).unwrap();
        for (value, status) in [
            ("\"abc\"", StatusCode::NOT_MODIFIED),
            ("\"x\", W/\"abc\"", StatusCode::NOT_MODIFIED),
            ("\"x\"", StatusCode::OK),
        ] {
            let value = HeaderValue::from_static(value);
            let response = site.respond(&Method::GET, "/", Some(&value));
            assert_eq!(response.status(), status);
            assert_eq!(response.headers()["x-page"], "1");
        }
    }

    #[test]
    fn needs_the_web_app_and_its_headers() {
        static NO_HEADERS: &[File] = &[file("index.html", b"")];
        static BAD_HEADERS: &[File] = &[file("_headers", b"?"), file("index.html", b"")];
        assert_eq!(Site::new(&[]).err(), Some(SiteError::NotEmbedded));
        assert_eq!(Site::new(NO_HEADERS).err(), Some(SiteError::BadHeaders));
        assert_eq!(Site::new(BAD_HEADERS).err(), Some(SiteError::BadHeaders));
    }

    /// Only checks something after `pnpm build`, as in the release workflow.
    #[test]
    fn the_embedded_viewer_can_be_filled() {
        match viewer() {
            Ok(bytes) => assert!(crate::viewer::Viewer::parse(bytes).is_some()),
            Err(_) => assert!(EMBEDDED.is_empty(), "the web build has no viewer file"),
        }
    }

    /// Only checks something after `pnpm build`, as in the release workflow.
    #[test]
    fn the_embedded_worker_script_has_its_own_csp() {
        let Ok(site) = Site::embedded() else {
            assert!(EMBEDDED.is_empty(), "the embedded _headers is invalid");
            return;
        };
        let worker = EMBEDDED
            .iter()
            .find(|file| {
                file.path.starts_with("_app/immutable/workers/") && file.path.ends_with(".js")
            })
            .unwrap();
        let response = site.respond(&Method::GET, &format!("/{}", worker.path), None);
        let csp = response.headers()["content-security-policy"]
            .to_str()
            .unwrap();
        assert!(csp.starts_with("default-src 'none'"));
        assert!(!csp.contains("frame-ancestors"));
    }
}
