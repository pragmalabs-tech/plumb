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
    /// Evidence pattern per status. `N` after `#` stands for digits (format-spec §11.8).
    pub evidence: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        let evidence = [
            ("agreed", "review PR #N"),
            ("built", "PR #N"),
            ("live", "deploy #N"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        Config {
            root: "intent".into(),
            component_prefix: "sf-".into(),
            evidence,
        }
    }
}

#[derive(Deserialize)]
struct Raw {
    root: Option<String>,
    component_prefix: Option<String>,
    evidence: Option<BTreeMap<String, String>>,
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
        assert_eq!(c.evidence["built"], "PR #N");
    }

    #[test]
    fn bad_toml_is_an_error() {
        assert!(Config::from_toml("root = ").is_err());
    }
}
