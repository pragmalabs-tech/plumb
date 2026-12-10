//! Edit-by-position: replace a byte range with text. Re-parsing the result must give the
//! expected node (format-spec §10, PARSE-7). Returns `None` when the range is not valid for
//! the text, so a stale span can never corrupt a file.

use std::ops::Range;

pub fn replace(text: &str, range: Range<usize>, with: &str) -> Option<String> {
    let head = text.get(..range.start)?;
    let tail = text.get(range.end..)?;
    if range.start > range.end {
        return None;
    }
    Some(format!("{head}{with}{tail}"))
}

/// Why an ignore comment can't be added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IgnoreError {
    /// The line is not in the text.
    NoLine,
    /// The line is in frontmatter, where a comment would break the YAML.
    Frontmatter,
}

/// Adds `<!-- intent: ignore <code> -->` on its own line above 1-based `line`, with that
/// line's indentation (format-spec §11.12: matched by the line directly above).
pub fn ignore_above(text: &str, line: u32, code: &str) -> Result<String, IgnoreError> {
    let ix = usize::try_from(line)
        .ok()
        .and_then(|l| l.checked_sub(1))
        .ok_or(IgnoreError::NoLine)?;
    if in_frontmatter(text, ix) {
        return Err(IgnoreError::Frontmatter);
    }
    let mut start = 0;
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if i == ix {
            let indent: String = l.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            let comment = format!("{indent}<!-- intent: ignore {code} -->\n");
            return replace(text, start..start, &comment).ok_or(IgnoreError::NoLine);
        }
        start += l.len();
    }
    Err(IgnoreError::NoLine)
}

/// Whether 0-based line `ix` is inside a leading `---` frontmatter block, fences included.
fn in_frontmatter(text: &str, ix: usize) -> bool {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return false;
    }
    if ix == 0 {
        return true;
    }
    for (i, l) in lines.enumerate() {
        if i + 1 >= ix {
            return true;
        }
        if l.trim_end() == "---" {
            return false;
        }
    }
    false
}

/// A new design that shows one spec (DESIGNS-7): the smallest file that passes lint, with the
/// design header, a title, and one `default` state linked to the spec. `name` is the file
/// name to use, the spec ID in lowercase (`REFERRAL-2` → `referral-2.html`).
pub fn new_design(spec: &str, text: &str) -> (String, String) {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let name = format!("{}.html", spec.to_lowercase());
    let html = format!(
        "<!doctype html>\n<!-- intent: design -->\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{spec}</title>\n</head>\n<body>\n<h1>{spec}</h1>\n<p>{}</p>\n\n<section data-state=\"default\" data-spec=\"{spec}\">\n  <!-- Draw the default state here. Add a section per state. -->\n</section>\n</body>\n</html>\n",
        esc(text),
        spec = esc(spec),
    );
    (name, html)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::file::parse_file;
    use crate::model::NodeData;

    const F: &str = "---\nid: F\ngoals: [W]\n---\n\n# F\n\n## Specs\n\n- **F-1** Old text.\n  - Done when: x.\n- **F-2** Keep €.\n  - Done when: y.\n";

    #[test]
    fn replacing_a_what_round_trips() {
        let c = Config::default();
        let f = parse_file("intent/features/f.md", F, &c);
        let span = f
            .nodes
            .iter()
            .find(|n| &*n.id == "F-1")
            .unwrap()
            .span
            .unwrap();
        let new = replace(F, span.range(), "- **F-1** New text.\n  - Done when: z.\n").unwrap();
        let g = parse_file("intent/features/f.md", &new, &c);
        let NodeData::Spec(w) = &g.nodes.iter().find(|n| &*n.id == "F-1").unwrap().data else {
            panic!()
        };
        assert_eq!(w.text, "New text.");
        assert_eq!(w.done_when.as_deref(), Some("z."));
        assert!(g.nodes.iter().any(|n| &*n.id == "F-2"));
    }

    #[test]
    fn bad_ranges_are_refused() {
        assert!(replace("a€b", 2..3, "x").is_none()); // inside "€"
        assert!(replace("abc", 2..9, "x").is_none());
        assert_eq!(replace("abc", 1..2, "X").as_deref(), Some("aXc"));
    }

    #[test]
    fn ignore_goes_above_the_line_with_its_indent() {
        let text = "---\nid: F\n---\n\n- **F-1** x\n  - Clashes: G-1\n";
        let out = ignore_above(text, 6, "clash");
        assert_eq!(
            out.as_deref(),
            Ok(
                "---\nid: F\n---\n\n- **F-1** x\n  <!-- intent: ignore clash -->\n  - Clashes: G-1\n"
            )
        );
        let c = crate::config::Config::default();
        let f = crate::file::parse_file("intent/features/f.md", out.as_deref().unwrap_or(""), &c);
        assert!(
            f.ignores
                .iter()
                .any(|(line, code)| *line == 7 && code.as_str() == "clash"),
            "{:?}",
            f.ignores
        );
    }

    #[test]
    fn ignore_refuses_frontmatter_and_missing_lines() {
        let text = "---\nid: F\ngoals: [X]\n---\nbody\n";
        assert_eq!(ignore_above(text, 1, "x"), Err(IgnoreError::Frontmatter));
        assert_eq!(ignore_above(text, 3, "x"), Err(IgnoreError::Frontmatter));
        assert_eq!(ignore_above(text, 4, "x"), Err(IgnoreError::Frontmatter));
        assert!(ignore_above(text, 5, "x").is_ok());
        assert_eq!(ignore_above(text, 9, "x"), Err(IgnoreError::NoLine));
        assert_eq!(ignore_above(text, 0, "x"), Err(IgnoreError::NoLine));
    }
}
