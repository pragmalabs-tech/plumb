//! `intent.toml` at the repo root (format-spec §8). Every value has a default,
//! so a repo without the file behaves like `examples/shopfront`.

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The intent folder, relative to the repo root.
    pub root: String,
    /// Tags with this prefix in designs are components.
    pub component_prefix: String,
    /// Evidence pattern per status, as written in `intent.toml`. Statuses not listed here
    /// use `statuses.md` (format-spec §11.8).
    pub evidence: BTreeMap<String, String>,
    /// Severity per lint code, as written in `[lint]`: `error`, `warning` or `off`
    /// (format-spec §11.20).
    pub lint: BTreeMap<String, String>,
    /// Folders of docs to list and read, repo-relative (DOCS-1, format-spec §8).
    pub docs: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            root: "intent".into(),
            component_prefix: "sf-".into(),
            evidence: BTreeMap::new(),
            lint: BTreeMap::new(),
            docs: vec!["docs".into()],
        }
    }
}

#[derive(Deserialize)]
struct Raw {
    root: Option<String>,
    component_prefix: Option<String>,
    evidence: Option<BTreeMap<String, String>>,
    lint: Option<BTreeMap<String, String>>,
    docs: Option<Vec<String>>,
}

impl Config {
    /// Reads `intent.toml`. Keys that are missing keep their defaults.
    pub fn from_toml(text: &str) -> Result<Config, String> {
        let raw: Raw = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        let mut c = Config::default();
        if let Some(r) = raw.root {
            c.root = r.trim_matches('/').to_owned();
        }
        if let Some(p) = raw.component_prefix {
            c.component_prefix = p;
        }
        if let Some(e) = raw.evidence {
            c.evidence.extend(e);
        }
        if let Some(d) = raw.docs {
            c.docs = d
                .iter()
                .map(|f| f.trim_matches('/').to_owned())
                .filter(|f| !f.is_empty())
                .collect();
        }
        for (code, level) in raw.lint.unwrap_or_default() {
            if crate::model::Code::parse(&code).is_none() {
                return Err(format!("[lint] has an unknown code \"{code}\""));
            }
            if !matches!(level.as_str(), "error" | "warning" | "off") {
                return Err(format!(
                    "[lint] {code} is \"{level}\"; use error, warning or off"
                ));
            }
            c.lint.insert(code, level);
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_keeps_defaults() {
        let c = Config::from_toml("component_prefix = \"x-\"\n[evidence]\nlive = \"release #N\"\n")
            .unwrap();
        assert_eq!(c.root, "intent");
        assert_eq!(c.component_prefix, "x-");
        assert_eq!(c.evidence["live"], "release #N");
        assert!(!c.evidence.contains_key("built"));
    }

    #[test]
    fn lint_levels() {
        let c = Config::from_toml("[lint]\nunfollowed-rule = \"warning\"\nsays-how = \"off\"\n")
            .unwrap();
        assert_eq!(c.lint["unfollowed-rule"], "warning");
        assert!(Config::from_toml("[lint]\nnope = \"off\"\n").is_err());
        assert!(Config::from_toml("[lint]\nsays-how = \"loud\"\n").is_err());
    }

    #[test]
    fn docs_folders() {
        assert_eq!(Config::default().docs, ["docs"]);
        let c = Config::from_toml("docs = [\"handbook/\", \"notes\"]\n").unwrap();
        assert_eq!(c.docs, ["handbook", "notes"]);
        assert!(Config::from_toml("docs = []\n").unwrap().docs.is_empty());
        assert!(Config::from_toml("docs = \"handbook\"\n").is_err());
    }

    #[test]
    fn bad_toml_is_an_error() {
        assert!(Config::from_toml("root = ").is_err());
    }
}
