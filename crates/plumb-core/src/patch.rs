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

/// Puts two items of a list in each other's place (PROJECT-6). Each place keeps its own marker, so
/// a numbered list stays numbered in order, and nothing else in the text changes.
pub fn swap_items(text: &str, a: Range<usize>, b: Range<usize>) -> Option<String> {
    let (a, b) = if a.start <= b.start { (a, b) } else { (b, a) };
    if a.end > b.start {
        return None;
    }
    // The item itself, without its marker or the space after it.
    let body = |r: &Range<usize>| -> Option<Range<usize>> {
        let item = text.get(r.clone())?;
        let digits = item.len() - item.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let rest = item
            .get(digits..)?
            .strip_prefix(['.', ')', '-', '*', '+'])?;
        let start = item.len() - rest.trim_start_matches([' ', '\t']).len();
        Some(r.start + start..r.start + item.trim_end().len())
    };
    let (a, b) = (body(&a)?, body(&b)?);
    let first = text.get(a.clone())?;
    let second = text.get(b.clone())?;
    let swapped = replace(text, b, first)?;
    replace(&swapped, a, second)
}

/// Sets one key of the frontmatter, and changes only that key's line (AGENTS-2). `None` takes the
/// key out. A comment after the value stays. Returns `None` when the text has no closed
/// frontmatter.
pub fn set_key(text: &str, key: &str, value: Option<&str>) -> Option<String> {
    let (lines, close) = front_lines(text)?;
    let eol = eol(text);
    let Some(at) = key_line(text, &lines, key) else {
        return match value {
            Some(v) => replace(text, close..close, &format!("{key}: {v}{eol}")),
            None => Some(text.to_owned()),
        };
    };
    let first = lines.get(at)?.clone();
    // A value can go on for more lines: they are all part of it until the next key.
    let end = lines
        .iter()
        .skip(at + 1)
        .take_while(|l| goes_on(text, l))
        .last()
        .map_or(first.end, |l| l.end);
    let Some(v) = value else {
        return replace(text, first.start..end, "");
    };
    let line = text.get(first)?;
    let after = line.split_once(':').map_or("", |(_, v)| v);
    let after = after
        .rfind(']')
        .and_then(|i| after.get(i..))
        .unwrap_or(after);
    let note = after
        .find(" #")
        .and_then(|i| after.get(i..))
        .map_or("", str::trim_end);
    let head = line.split_once(':').map_or(key, |(k, _)| k);
    replace(
        text,
        lines.get(at)?.start..end,
        &format!("{head}: {v}{note}{eol}"),
    )
}

/// Puts `item` in a list in the frontmatter, or takes it out, and changes one line. `now` is the
/// list as it is, for a file that doesn't write the key yet.
pub fn set_in_list(text: &str, key: &str, now: &[String], item: &str, on: bool) -> Option<String> {
    if now.iter().any(|i| i == item) == on {
        return Some(text.to_owned());
    }
    let (lines, _) = front_lines(text)?;
    let bullet = |l: &Range<usize>| -> Option<(usize, String)> {
        let line = text.get(l.clone())?;
        let rest = line.trim_start().strip_prefix("- ")?;
        let value = rest.split(" #").next().unwrap_or(rest).trim();
        Some((
            line.len() - line.trim_start().len(),
            value.trim_matches(['"', '\'']).to_owned(),
        ))
    };
    // One item on each line: only that item's line comes or goes.
    if let Some(at) = key_line(text, &lines, key) {
        let items: Vec<_> = lines
            .iter()
            .skip(at + 1)
            .take_while(|l| goes_on(text, l))
            .filter_map(|l| bullet(l).map(|(indent, v)| (l.clone(), indent, v)))
            .collect();
        if let Some((last, indent, _)) = items.last() {
            if on {
                let line = format!("{}- {}{}", " ".repeat(*indent), quoted(item), eol(text));
                return replace(text, last.end..last.end, &line);
            }
            // The last one out leaves `[]`, because a key with nothing after it says nothing.
            if items.len() > 1 {
                let (l, ..) = items.iter().find(|(_, _, v)| v == item)?;
                return replace(text, l.clone(), "");
            }
        }
    }
    let mut list: Vec<&str> = now
        .iter()
        .map(String::as_str)
        .filter(|i| *i != item)
        .collect();
    if on {
        list.push(item);
    }
    let list: Vec<String> = list.into_iter().map(quoted).collect();
    set_key(text, key, Some(&format!("[{}]", list.join(", "))))
}

/// A value for the frontmatter: as it is when it reads the same in YAML, else in quotes.
pub fn quoted(s: &str) -> String {
    let plain = s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
        && !["true", "false", "null"].contains(&s.to_lowercase().as_str());
    if plain {
        s.to_owned()
    } else {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Each line between the `---` fences, and where the closing one starts.
fn front_lines(text: &str) -> Option<(Vec<Range<usize>>, usize)> {
    let mut at = 0;
    let mut lines = Vec::new();
    for (i, l) in text.split_inclusive('\n').enumerate() {
        let fence = l.trim_end() == "---";
        match (i, fence) {
            (0, false) => return None,
            (0, true) => {}
            (_, true) => return Some((lines, at)),
            (_, false) => lines.push(at..at + l.len()),
        }
        at += l.len();
    }
    None
}

fn key_line(text: &str, lines: &[Range<usize>], key: &str) -> Option<usize> {
    lines.iter().position(|l| {
        text.get(l.clone())
            .and_then(|l| l.strip_prefix(key))
            .is_some_and(|rest| rest.trim_start().starts_with(':'))
    })
}

/// Whether a line belongs to the key above it: it's indented, or an item of its list.
fn goes_on(text: &str, line: &Range<usize>) -> bool {
    text.get(line.clone())
        .is_some_and(|l| l.starts_with([' ', '\t', '-', ']']) && !l.trim().is_empty())
}

fn eol(text: &str) -> &'static str {
    if text
        .split_inclusive('\n')
        .next()
        .is_some_and(|l| l.ends_with("\r\n"))
    {
        "\r\n"
    } else {
        "\n"
    }
}

/// An idea's file: what the parser needs, then the words as they were said (DESK-1). The file's
/// name is the ID in lowercase.
pub fn new_idea(id: &str, date: &str, words: &str) -> (String, String) {
    let name = format!("{}.md", id.to_lowercase());
    let words = words.trim();
    (
        name,
        format!("---\nid: {id}\ndate: {date}\n---\n\n{words}\n"),
    )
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

    /// AGENTS-2: however the file is written, one line changes and it reads back as meant.
    #[test]
    fn a_setting_changes_one_line() {
        let list = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let now = list(&["Read", "Bash"]);
        let file = |tools: &str| {
            format!("---\nid: B\njob: builder\n{tools}time: 2h # a while\n---\n\n# B\n")
        };
        let off = |tools: &str| set_in_list(&file(tools), "tools", &now, "Bash", false);
        for (was, is) in [
            ("tools: [Read, Bash]\n", "tools: [Read]\n"),
            ("tools: [Read, Bash] # few\n", "tools: [Read] # few\n"),
            ("tools:\n  - Read\n  - Bash # risky\n", "tools:\n  - Read\n"),
            ("tools:\n- Bash\n- Read\n", "tools:\n- Read\n"),
            ("tools: [\n  Read,\n  Bash,\n]\n", "tools: [Read]\n"),
        ] {
            assert_eq!(off(was), Some(file(is)), "{was}");
        }
        assert_eq!(
            off("").as_deref(),
            Some("---\nid: B\njob: builder\ntime: 2h # a while\ntools: [Read]\n---\n\n# B\n")
        );
        let on = |tools: &str, now: &[&str], item: &str| {
            set_in_list(&file(tools), "tools", &list(now), item, true)
        };
        assert_eq!(
            on("tools: []\n", &[], "Read"),
            Some(file("tools: [Read]\n"))
        );
        assert_eq!(
            on("tools:\n  - Read\n", &["Read"], "my tool"),
            Some(file("tools:\n  - Read\n  - \"my tool\"\n"))
        );
        assert_eq!(
            set_in_list(
                &file("tools:\n  - Read\n"),
                "tools",
                &list(&["Read"]),
                "Read",
                false
            ),
            Some(file("tools: []\n"))
        );

        let text = file("model: opus\n");
        assert_eq!(
            set_key(&text, "time", Some("45m")),
            Some(text.replace("2h", "45m"))
        );
        assert_eq!(set_key(&text, "model", None), Some(file("")));
        let dos = text.replace('\n', "\r\n");
        assert_eq!(
            set_key(&dos, "model", Some("haiku")),
            Some(dos.replace("opus", "haiku"))
        );
        assert_eq!(set_key("# No frontmatter\n", "time", Some("1h")), None);
    }

    #[test]
    fn items_change_places_and_keep_the_markers() {
        let at = |t: &str, s: &str| t.find(s).unwrap();
        let t = "# V\n\n1. **A** One,\n   and more.\n\n2. **B** Two.\n3. **C** Three.";
        let (a, b, c) = (at(t, "1."), at(t, "2."), at(t, "3."));
        assert_eq!(
            swap_items(t, a..b, b..c).as_deref(),
            Some("# V\n\n1. **B** Two.\n\n2. **A** One,\n   and more.\n3. **C** Three.")
        );
        // The order they're given in doesn't matter, and the last line has no end.
        assert_eq!(
            swap_items(t, c..t.len(), b..c).as_deref(),
            Some("# V\n\n1. **A** One,\n   and more.\n\n2. **C** Three.\n3. **B** Two.")
        );
        let dashes = "- **A** One.\r\n- **B** Two.\r\n";
        assert_eq!(
            swap_items(dashes, 0..14, 14..28).as_deref(),
            Some("- **B** Two.\r\n- **A** One.\r\n")
        );
        assert_eq!(swap_items(t, a..b, a..c), None);
        assert_eq!(swap_items(t, 0..3, a..b), None);
        assert_eq!(swap_items(t, a..b, b..900), None);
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
