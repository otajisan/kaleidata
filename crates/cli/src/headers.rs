//! Reads the `_headers` file that the web build writes (ADR-0024).
//!
//! Only the part of Cloudflare's format that `apps/web/headers.ts` uses: a path
//! that may end in `*`, then indented `Name: value` and `! Name` lines.

use axum::http::{HeaderMap, HeaderName, HeaderValue};

/// The headers to add to responses, by path.
pub struct HeaderRules(Vec<Rule>);

struct Rule {
    path: String,
    changes: Vec<Change>,
}

enum Change {
    Set(HeaderName, HeaderValue),
    Unset(HeaderName),
}

impl HeaderRules {
    /// Parses the file. On failure, returns the number of the offending line.
    pub fn parse(text: &str) -> Result<Self, usize> {
        let mut rules: Vec<Rule> = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let number = index + 1;
            let content = line.trim();
            if content.is_empty() || content.starts_with('#') {
                continue;
            }
            if !line.starts_with([' ', '\t']) {
                // A `*` elsewhere is valid for Cloudflare, but not supported here.
                let prefix = content.strip_suffix('*').unwrap_or(content);
                if !content.starts_with('/') || prefix.contains(['*', ':']) {
                    return Err(number);
                }
                rules.push(Rule {
                    path: content.to_owned(),
                    changes: Vec::new(),
                });
                continue;
            }
            let rule = rules.last_mut().ok_or(number)?;
            rule.changes.push(parse_change(content).ok_or(number)?);
        }
        Ok(Self(rules))
    }

    /// Applies every rule that matches the path, in the order of the file.
    /// Like Cloudflare, joins the values when two rules set the same header.
    pub fn apply(&self, path: &str, headers: &mut HeaderMap) {
        for rule in self.0.iter().filter(|rule| rule.matches(path)) {
            for change in &rule.changes {
                match change {
                    Change::Unset(name) => {
                        headers.remove(name);
                    }
                    Change::Set(name, value) => {
                        let joined = headers.get(name).and_then(|earlier| {
                            let bytes = [earlier.as_bytes(), b", ", value.as_bytes()].concat();
                            HeaderValue::from_bytes(&bytes).ok()
                        });
                        headers.insert(name.clone(), joined.unwrap_or_else(|| value.clone()));
                    }
                }
            }
        }
    }
}

impl Rule {
    fn matches(&self, path: &str) -> bool {
        match self.path.strip_suffix('*') {
            Some(prefix) => path.starts_with(prefix),
            None => path == self.path,
        }
    }
}

fn parse_change(line: &str) -> Option<Change> {
    if let Some(name) = line.strip_prefix("! ") {
        return Some(Change::Unset(name.trim().parse().ok()?));
    }
    let (name, value) = line.split_once(':')?;
    Some(Change::Set(
        name.trim().parse().ok()?,
        value.trim().parse().ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn applied(text: &str, path: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        HeaderRules::parse(text).unwrap().apply(path, &mut headers);
        headers
    }

    #[test]
    fn applies_matching_rules_only() {
        let text = "/*\n  X-All: 1\n\n/a/*\n  X-A: 2\n/b\n  X-B: 3\n";
        let headers = applied(text, "/a/file.js");
        assert_eq!(headers["x-all"], "1");
        assert_eq!(headers["x-a"], "2");
        assert!(!headers.contains_key("x-b"));
        assert_eq!(applied(text, "/b")["x-b"], "3");
        assert!(!applied(text, "/b/c").contains_key("x-b"));
    }

    #[test]
    fn joins_values_unless_the_earlier_one_is_dropped() {
        let text = "/*\n  X: 1\n  Y: 1\n/a/*\n  X: 2\n  ! Y\n  Y: 2\n";
        let headers = applied(text, "/a/");
        assert_eq!(headers["x"], "1, 2");
        assert_eq!(headers["y"], "2");
    }

    #[test]
    fn keeps_colons_in_values() {
        let headers = applied("/*\n  Content-Security-Policy: img-src data:\n", "/");
        assert_eq!(headers["content-security-policy"], "img-src data:");
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        for (text, line) in [
            ("  X: 1\n", 1),
            ("/*\n  no colon\n", 2),
            ("/*\n  !X\n", 2),
            ("/*\n  Bad Name: 1\n", 2),
            ("/a/*/b\n  X: 1\n", 1),
            ("https://example.com/*\n  X: 1\n", 1),
        ] {
            assert_eq!(HeaderRules::parse(text).err(), Some(line), "{text}");
        }
    }
}
