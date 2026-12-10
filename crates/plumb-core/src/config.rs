//! `intent.toml` at the repo root (format-spec §8). Every value has a default,
//! so a repo without the file behaves like `examples/shopfront`.
//!
//! M1 step 6 adds reading the file (with the `toml` crate). Until then, defaults only.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The intent folder, relative to the repo root.
    pub root: String,
    /// Tags with this prefix in designs are components.
    pub component_prefix: String,
    /// Evidence pattern per status. `N` stands for one or more digits (format-spec §11.8).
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
