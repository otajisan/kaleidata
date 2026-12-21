//! The HTML page of `kaleidata analyze --format html`: the template that the
//! web build makes, filled in as the web app fills it (ADR-0022, ADR-0028).
//! The page works offline, and its CSP lets it load and send nothing.

use std::collections::BTreeMap;

use kaleidata_core::ChartSpec;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where the title goes, escaped as HTML text (`apps/web/src/viewer/template.ts`).
const TITLE_MARK: &str = "<!--kaleidata:title-->";

/// Where the payload goes, as JSON without a `<`.
const PAYLOAD_MARK: &str = "<!--kaleidata:payload-->";

/// The shape of the viewer file that this code reads (`VIEWER_FORMAT`).
const FORMAT: u32 = 1;

/// Names of the themes, as the web app calls them.
pub const THEMES: [&str; 3] = ["light", "dark", "color-safe"];

/// The viewer file of the web build (`VIEWER_FILE`). Holds no user data.
#[derive(Deserialize)]
pub struct Viewer {
    format: u32,
    template: String,
    /// Colours of each theme, passed on to the page as they are.
    themes: BTreeMap<String, Value>,
    /// The look of a chart that nobody edited.
    look: Value,
}

/// A chart as the page takes it (`SavedChart`).
#[derive(Serialize)]
struct SavedChart<'a> {
    spec: &'a ChartSpec,
    look: &'a Value,
}

/// What the page shows (`Payload`). No `Debug`: the specs hold user data.
#[derive(Serialize)]
struct Payload<'a> {
    theme: &'a Value,
    charts: Vec<SavedChart<'a>>,
}

impl Viewer {
    /// Reads the viewer file. `None` if it is not one this code can fill: an
    /// unknown format, a mark missing or repeated, or a theme missing.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let viewer: Self = serde_json::from_slice(bytes).ok()?;
        let unique = |mark| viewer.template.matches(mark).count() == 1;
        let valid = viewer.format == FORMAT
            && unique(TITLE_MARK)
            && unique(PAYLOAD_MARK)
            && THEMES.iter().all(|name| viewer.themes.contains_key(*name));
        valid.then_some(viewer)
    }

    /// The page with `specs` in order, in `theme` (one of `THEMES`), named
    /// `title`. Values can neither end the payload's `<script>` nor become
    /// markup: the payload has no `<`, and the title is escaped.
    pub fn page(
        &self,
        specs: &[ChartSpec],
        theme: &str,
        title: &str,
    ) -> Result<String, serde_json::Error> {
        let payload = Payload {
            theme: self.themes.get(theme).unwrap_or(&Value::Null),
            charts: specs
                .iter()
                .map(|spec| SavedChart {
                    spec,
                    look: &self.look,
                })
                .collect(),
        };
        let json = serde_json::to_string(&payload)?.replace('<', "\\u003c");
        // Once escaped, neither value can hold a mark.
        Ok(self
            .template
            .replacen(TITLE_MARK, &escape_html(title), 1)
            .replacen(PAYLOAD_MARK, &json, 1))
    }
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewer_file(template: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "format": FORMAT,
            "template": template,
            "themes": { "light": { "dark": false }, "dark": { "dark": true }, "color-safe": {} },
            "look": { "title": "" },
        }))
        .expect("json")
    }

    const TEMPLATE: &str = "<title><!--kaleidata:title--></title>\
        <script type=\"application/json\" id=\"kaleidata\"><!--kaleidata:payload--></script>";

    fn specs() -> Vec<ChartSpec> {
        let text = "name,n\n</script><!-- $& <x>,1\nb,2\n";
        kaleidata_core::analyze(text, 0).expect("analyze").specs
    }

    #[test]
    fn fills_the_template_so_that_no_value_breaks_out() {
        let viewer = Viewer::parse(&viewer_file(TEMPLATE)).expect("viewer");
        let specs = specs();
        let page = viewer
            .page(&specs, "dark", "</title> & <!--kaleidata:payload-->")
            .expect("page");
        assert_eq!(page.matches("<script").count(), 1);
        assert_eq!(page.matches("</script").count(), 1);
        assert!(!page.contains("<!--"));
        assert!(
            page.starts_with("<title>&lt;/title&gt; &amp; &lt;!--kaleidata:payload--&gt;</title>")
        );

        let json = page
            .split("id=\"kaleidata\">")
            .nth(1)
            .and_then(|rest| rest.strip_suffix("</script>"))
            .expect("payload");
        let payload: Value = serde_json::from_str(json).expect("json");
        assert_eq!(payload["theme"], serde_json::json!({ "dark": true }));
        let charts = payload["charts"].as_array().expect("charts");
        assert_eq!(charts.len(), specs.len());
        assert_eq!(charts[0]["look"], serde_json::json!({ "title": "" }));
        assert_eq!(
            charts[0]["spec"],
            serde_json::to_value(&specs[0]).expect("spec")
        );
    }

    #[test]
    fn refuses_a_file_it_cannot_fill() {
        assert!(Viewer::parse(b"not json").is_none());
        // A mark missing, then repeated.
        assert!(Viewer::parse(&viewer_file("<!--kaleidata:payload-->")).is_none());
        assert!(Viewer::parse(&viewer_file(&format!("{TEMPLATE}{TEMPLATE}"))).is_none());
        let mut file: Value = serde_json::from_slice(&viewer_file(TEMPLATE)).expect("json");
        file["format"] = (FORMAT + 1).into();
        assert!(Viewer::parse(&serde_json::to_vec(&file).expect("json")).is_none());
        let mut file: Value = serde_json::from_slice(&viewer_file(TEMPLATE)).expect("json");
        file["themes"]
            .as_object_mut()
            .expect("themes")
            .remove("color-safe");
        assert!(Viewer::parse(&serde_json::to_vec(&file).expect("json")).is_none());
    }
}
