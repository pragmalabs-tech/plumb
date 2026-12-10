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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::file::parse_file;
    use crate::model::NodeData;

    const F: &str = "---\nid: F\nwhy: [W]\n---\n\n# F\n\n## What\n\n- **F-1** Old text.\n  - Done when: x.\n- **F-2** Keep €.\n  - Done when: y.\n";

    #[test]
    fn replacing_a_what_round_trips() {
        let c = Config::default();
        let f = parse_file("intent/what/f.md", F, &c);
        let span = f
            .nodes
            .iter()
            .find(|n| &*n.id == "F-1")
            .unwrap()
            .span
            .unwrap();
        let new = replace(F, span.range(), "- **F-1** New text.\n  - Done when: z.\n").unwrap();
        let g = parse_file("intent/what/f.md", &new, &c);
        let NodeData::What(w) = &g.nodes.iter().find(|n| &*n.id == "F-1").unwrap().data else {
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
}
