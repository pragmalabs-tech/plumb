//! YAML between `---` lines at the very top (format-spec §3.1), split by hand and parsed
//! with saphyr, keeping a position for every value.

use saphyr::{LoadableYamlNode, MarkedYaml, Scalar, YamlData};

use crate::text::Pos;

#[derive(Debug, Clone, PartialEq)]
pub enum FrontValue {
    Scalar(String),
    List(Vec<(String, Pos)>),
    /// Nested maps and other shapes: kept as a compact string.
    Other(String),
}

#[derive(Debug, Clone)]
pub struct Front {
    /// Keys in document order, each with its value and the value's position.
    pub entries: Vec<(String, FrontValue, Pos)>,
    /// Set when the YAML is invalid: message and position.
    pub error: Option<(String, Pos)>,
    /// Set when the closing `---` is missing.
    pub unclosed: bool,
}

impl Front {
    pub fn get(&self, key: &str) -> Option<(&FrontValue, Pos)> {
        self.entries
            .iter()
            .find(|(k, _, _)| k == key)
            .map(|(_, v, p)| (v, *p))
    }

    pub fn scalar(&self, key: &str) -> Option<(&str, Pos)> {
        match self.get(key)? {
            (FrontValue::Scalar(s), p) if !s.is_empty() => Some((s.as_str(), p)),
            _ => None,
        }
    }

    /// A list value; a single scalar counts as a list of one.
    pub fn list(&self, key: &str) -> Option<Vec<(String, Pos)>> {
        match self.get(key)? {
            (FrontValue::List(v), _) => Some(v.clone()),
            (FrontValue::Scalar(s), p) if !s.is_empty() => Some(vec![(s.clone(), p)]),
            _ => None,
        }
    }
}

/// Splits frontmatter off `text`. Returns it (if the file starts with `---`) and the
/// byte offset where the Markdown body starts.
pub fn split(text: &str) -> (Option<Front>, usize) {
    let Some(first_nl) = text.find('\n') else {
        return (None, 0);
    };
    if text.get(..first_nl).map(|l| l.trim_end_matches('\r')) != Some("---") {
        return (None, 0);
    }
    let yaml_start = first_nl + 1;
    let mut offset = yaml_start;
    for line in text.get(yaml_start..).unwrap_or("").split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            let yaml = text.get(yaml_start..offset).unwrap_or("");
            return (Some(parse_yaml(yaml)), offset + line.len());
        }
        offset += line.len();
    }
    let front = Front {
        entries: Vec::new(),
        error: None,
        unclosed: true,
    };
    (Some(front), 0)
}

/// Frontmatter YAML starts on line 2 of the file.
const FIRST_LINE: u32 = 2;

fn pos(m: &saphyr::Marker) -> Pos {
    Pos {
        line: u32::try_from(m.line()).unwrap_or(0) + FIRST_LINE - 1,
        col: u32::try_from(m.col()).unwrap_or(0) + 1,
    }
}

fn parse_yaml(yaml: &str) -> Front {
    let mut front = Front {
        entries: Vec::new(),
        error: None,
        unclosed: false,
    };
    let docs = match MarkedYaml::load_from_str(yaml) {
        Ok(d) => d,
        Err(e) => {
            front.error = Some((e.info().to_owned(), pos(e.marker())));
            return front;
        }
    };
    let Some(doc) = docs.into_iter().next() else {
        return front;
    };
    match &doc.data {
        YamlData::Mapping(map) => {
            for (k, v) in map {
                let key = scalar_string(k).unwrap_or_default();
                front.entries.push((key, value(v), pos(&v.span.start)));
            }
        }
        YamlData::Value(Scalar::Null) => {}
        _ => {
            front.error = Some((
                "frontmatter must be a map of keys".into(),
                pos(&doc.span.start),
            ))
        }
    }
    front
}

fn scalar_string(n: &MarkedYaml) -> Option<String> {
    match &n.data {
        YamlData::Value(s) => Some(match s {
            Scalar::Null => String::new(),
            Scalar::Boolean(b) => b.to_string(),
            Scalar::Integer(i) => i.to_string(),
            Scalar::FloatingPoint(f) => f.to_string(),
            Scalar::String(s) => s.to_string(),
        }),
        YamlData::Representation(s, _, _) => Some(s.to_string()),
        _ => None,
    }
}

fn value(n: &MarkedYaml) -> FrontValue {
    if let Some(s) = scalar_string(n) {
        return FrontValue::Scalar(s);
    }
    match &n.data {
        YamlData::Sequence(items) => FrontValue::List(
            items
                .iter()
                .map(|i| (scalar_string(i).unwrap_or_default(), pos(&i.span.start)))
                .collect(),
        ),
        _ => FrontValue::Other(format!("{:?}", n.data)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_match_the_file() {
        let text = "---\nid: CHECKOUT\ngoals: [GROW-ORDERS, B]\njourney: checkout\n---\n# T\n";
        let (front, body) = split(text);
        let front = front.unwrap();
        assert_eq!(&text[body..], "# T\n");
        assert_eq!(
            front.scalar("id"),
            Some(("CHECKOUT", Pos { line: 2, col: 5 }))
        );
        let goals = front.list("goals").unwrap();
        assert_eq!(goals[0], ("GROW-ORDERS".into(), Pos { line: 3, col: 9 }));
        assert_eq!(goals[1], ("B".into(), Pos { line: 3, col: 22 }));
    }

    #[test]
    fn block_lists_and_numbers() {
        let text = "---\ngoals:\n  - A\n  - B\nnow: 12\n---\n";
        let front = split(text).0.unwrap();
        let goals = front.list("goals").unwrap();
        assert_eq!(goals[1], ("B".into(), Pos { line: 4, col: 5 }));
        assert_eq!(front.scalar("now").map(|s| s.0), Some("12"));
    }

    #[test]
    fn invalid_yaml_is_reported_not_panicked() {
        let front = split("---\nid: [unclosed\n---\n").0.unwrap();
        assert!(front.error.is_some());
    }

    #[test]
    fn unclosed_frontmatter() {
        let (front, body) = split("---\nid: X\n# no end\n");
        assert!(front.unwrap().unclosed);
        assert_eq!(body, 0);
    }

    #[test]
    fn no_frontmatter() {
        assert!(split("# Title\n").0.is_none());
    }
}
