//! Markdown (format-spec §3): frontmatter, then one pass over the offset iterator that
//! collects what the intent files need: headings, list items with nesting, prose text runs
//! (for hashtags), Markdown links, and tables. Content is read from the source text by
//! offset, so every position is exact.

pub mod frontmatter;

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

pub use frontmatter::{Front, FrontValue};

#[derive(Debug, Clone)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub range: Range<usize>,
}

#[derive(Debug, Clone)]
pub struct Item {
    /// 1 for a top-level list item.
    pub depth: u32,
    /// From the list marker to the end of the item, nested items included.
    pub range: Range<usize>,
}

/// A table cell: trimmed text, and the range of that text.
pub type Cell = (String, Range<usize>);
/// A table row: its start offset and its cells.
pub type Row = (usize, Vec<Cell>);

#[derive(Debug, Clone, Default)]
pub struct Table {
    /// Each row: its start offset and its cells (trimmed text, range of the trimmed text).
    pub rows: Vec<Row>,
}

#[derive(Debug, Default)]
pub struct Md {
    pub front: Option<Front>,
    /// Where the Markdown body starts (after the frontmatter).
    pub body_start: usize,
    pub headings: Vec<Heading>,
    pub items: Vec<Item>,
    /// Prose text runs outside code, for hashtags.
    pub texts: Vec<Range<usize>>,
    /// Markdown links: destination and the link's range.
    pub links: Vec<(String, Range<usize>)>,
    pub tables: Vec<Table>,
    /// The first paragraph after the title, lines joined with spaces.
    pub summary: Option<String>,
}

impl Md {
    pub fn parse(text: &str) -> Md {
        let (front, body_start) = frontmatter::split(text);
        let body = text.get(body_start..).unwrap_or("");
        let mut md = Md {
            front,
            body_start,
            ..Md::default()
        };

        let mut opts = Options::empty();
        opts.insert(Options::ENABLE_TABLES);
        let mut list_depth: u32 = 0;
        let mut in_code = 0u32;
        let mut heading: Option<(u8, usize, String)> = None;
        let mut table: Option<Table> = None;
        let mut row: Option<Row> = None;
        let mut para_start: Option<usize> = None;
        let mut seen_title = false;

        for (ev, r) in Parser::new_ext(body, opts).into_offset_iter() {
            let r = (r.start + body_start)..(r.end + body_start);
            match ev {
                Event::Start(Tag::Heading { level, .. }) => {
                    heading = Some((level as u8, r.start, String::new()));
                }
                Event::End(TagEnd::Heading(_)) => {
                    if let Some((level, start, text)) = heading.take() {
                        if level == 1 {
                            seen_title = true;
                        }
                        md.headings.push(Heading {
                            level,
                            text: text.trim().to_owned(),
                            range: start..r.end,
                        });
                    }
                }
                Event::Start(Tag::List(_)) => list_depth += 1,
                Event::End(TagEnd::List(_)) => list_depth = list_depth.saturating_sub(1),
                Event::Start(Tag::Item) => md.items.push(Item {
                    depth: list_depth,
                    range: r,
                }),
                Event::Start(Tag::CodeBlock(_)) => in_code += 1,
                Event::End(TagEnd::CodeBlock) => in_code = in_code.saturating_sub(1),
                Event::Start(Tag::Paragraph) if list_depth == 0 => {
                    para_start = Some(r.start);
                }
                Event::End(TagEnd::Paragraph) => {
                    if let Some(start) = para_start.take()
                        && seen_title
                        && md.summary.is_none()
                        && md.headings.len() == 1
                    {
                        let raw = text.get(start..r.end).unwrap_or("");
                        let joined = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                        md.summary = Some(joined);
                    }
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    md.links.push((dest_url.to_string(), r));
                }
                Event::Start(Tag::Table(_)) => table = Some(Table::default()),
                Event::End(TagEnd::Table) => {
                    if let Some(t) = table.take() {
                        md.tables.push(t);
                    }
                }
                Event::Start(Tag::TableHead | Tag::TableRow) => row = Some((r.start, Vec::new())),
                Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                    if let (Some(row), Some(t)) = (row.take(), table.as_mut()) {
                        t.rows.push(row);
                    }
                }
                Event::Start(Tag::TableCell) => {
                    if let Some((_, cells)) = row.as_mut() {
                        let raw = text.get(r.clone()).unwrap_or("");
                        let lead = raw.len() - raw.trim_start().len();
                        let trimmed = raw.trim();
                        let start = r.start + lead;
                        cells.push((trimmed.to_owned(), start..start + trimmed.len()));
                    }
                }
                Event::Text(t) => {
                    if let Some((_, _, h)) = heading.as_mut() {
                        h.push_str(&t);
                    }
                    if in_code == 0 {
                        md.texts.push(r);
                    }
                }
                Event::Code(t) => {
                    if let Some((_, _, h)) = heading.as_mut() {
                        h.push_str(&t);
                    }
                }
                _ => {}
            }
        }
        md
    }

    /// The first `# Heading`.
    pub fn title(&self) -> Option<&Heading> {
        self.headings.iter().find(|h| h.level == 1)
    }

    /// The `##` section an offset is in, if any.
    pub fn section_at(&self, offset: usize) -> Option<&str> {
        self.headings
            .iter()
            .rfind(|h| h.level == 2 && h.range.start <= offset)
            .map(|h| h.text.as_str())
    }

    /// The `##` section named `name` (case-insensitive): its heading and the trimmed text
    /// below it, up to the next `#` or `##` heading.
    pub fn section<'a>(&self, text: &'a str, name: &str) -> Option<(&Heading, &'a str)> {
        let k = self
            .headings
            .iter()
            .position(|h| h.level == 2 && h.text.eq_ignore_ascii_case(name))?;
        let h = self.headings.get(k)?;
        let end = self
            .headings
            .iter()
            .skip(k + 1)
            .find(|n| n.level <= 2)
            .map_or(text.len(), |n| n.range.start);
        Some((h, text.get(h.range.end..end)?.trim()))
    }

    /// Top-level list items in the `##` section named `name` (case-insensitive).
    pub fn items_in<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Item> + 'a {
        self.items.iter().filter(move |i| {
            i.depth == 1
                && self
                    .section_at(i.range.start)
                    .is_some_and(|s| s.eq_ignore_ascii_case(name))
        })
    }

    /// Items nested one level inside `parent`.
    pub fn children<'a>(&'a self, parent: &'a Item) -> impl Iterator<Item = &'a Item> + 'a {
        self.items.iter().filter(move |i| {
            i.depth == parent.depth + 1
                && i.range.start > parent.range.start
                && i.range.start < parent.range.end
        })
    }
}

/// The text of an item's first line, after the list marker: `(content, offset of content)`.
pub fn item_line(text: &str, item: &Item) -> (String, usize) {
    let start = item.range.start;
    let rest = text.get(start..).unwrap_or("");
    let line = rest.split('\n').next().unwrap_or("").trim_end_matches('\r');
    let after_marker = strip_marker(line);
    let skipped = line.len() - after_marker.len();
    let content = after_marker.trim_start();
    let lead = after_marker.len() - content.len();
    (content.trim_end().to_owned(), start + skipped + lead)
}

fn strip_marker(line: &str) -> &str {
    let t = line.trim_start();
    for m in ["- ", "* ", "+ "] {
        if let Some(r) = t.strip_prefix(m) {
            return r;
        }
    }
    if matches!(t, "-" | "*" | "+") {
        return "";
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0
        && let Some(r) = t.get(digits..)
        && let Some(r) = r.strip_prefix(". ").or_else(|| r.strip_prefix(") "))
    {
        return r;
    }
    t
}

/// A bold label at the start of an item line: `**X** rest` → `(X, offset of X, rest, offset of rest)`.
pub fn bold_label(line: &str, at: usize) -> Option<(String, usize, String, usize)> {
    let inner = line.strip_prefix("**")?;
    let end = inner.find("**")?;
    let label = inner.get(..end)?;
    let after = inner.get(end + 2..)?;
    let rest = after.trim_start();
    let rest_at = at + 2 + end + 2 + (after.len() - rest.len());
    Some((label.trim().to_owned(), at + 2, rest.to_owned(), rest_at))
}

/// `Key: value` → `(key, value, offset of value)`. Keys are letters and spaces.
pub fn field(line: &str, at: usize) -> Option<(String, String, usize)> {
    let colon = line.find(':')?;
    let key = line.get(..colon)?;
    if key.is_empty() || !key.chars().all(|c| c.is_alphabetic() || c == ' ') {
        return None;
    }
    let after = line.get(colon + 1..)?;
    let value = after.trim_start();
    let value_at = at + colon + 1 + (after.len() - value.len());
    Some((key.trim().to_owned(), value.trim_end().to_owned(), value_at))
}

/// Splits `a, b ,c` into trimmed parts with their offsets.
pub fn split_list(value: &str, at: usize, sep: char) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut offset = 0;
    for part in value.split(sep) {
        let lead = part.len() - part.trim_start().len();
        let p = part.trim();
        if !p.is_empty() {
            out.push((p.to_owned(), at + offset + lead));
        }
        offset += part.len() + sep.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "---\nid: X\n---\n\n# Title\n\nFirst para\nline two.\n\n## Specs\n\n- **A-1** Text here.\n  - Done when: it works.\n  - Clashes: B-1, C-2\n- plain item\n\n## Notes\n\nSee `#NOT-A-TAG` and #REAL-TAG.\n\n```\n#IN-CODE\n```\n\n| Spec | Status |\n|---|---|\n| A-1 | live |\n";

    #[test]
    fn structure() {
        let md = Md::parse(DOC);
        assert!(md.front.is_some());
        assert_eq!(md.title().map(|h| h.text.as_str()), Some("Title"));
        assert_eq!(md.summary.as_deref(), Some("First para line two."));
        let whats: Vec<_> = md.items_in("specs").collect();
        assert_eq!(whats.len(), 2);
        let kids: Vec<_> = md.children(whats[0]).collect();
        assert_eq!(kids.len(), 2);
        let (line, at) = item_line(DOC, kids[1]);
        assert_eq!(line, "Clashes: B-1, C-2");
        let (k, v, vat) = field(&line, at).unwrap();
        assert_eq!((k.as_str(), v.as_str()), ("Clashes", "B-1, C-2"));
        assert_eq!(&DOC[vat..vat + 3], "B-1");
        let parts = split_list(&v, vat, ',');
        assert_eq!(&DOC[parts[1].1..parts[1].1 + 3], "C-2");
    }

    #[test]
    fn bold_labels() {
        let md = Md::parse(DOC);
        let first = md.items_in("specs").next().unwrap();
        let (line, at) = item_line(DOC, first);
        let (label, lat, rest, rat) = bold_label(&line, at).unwrap();
        assert_eq!(label, "A-1");
        assert_eq!(&DOC[lat..lat + 3], "A-1");
        assert_eq!(rest, "Text here.");
        assert_eq!(&DOC[rat..rat + 4], "Text");
    }

    #[test]
    fn code_is_not_prose() {
        let md = Md::parse(DOC);
        let prose: String = md.texts.iter().map(|r| &DOC[r.clone()]).collect();
        assert!(prose.contains("#REAL-TAG"));
        assert!(!prose.contains("#IN-CODE"));
        assert!(!prose.contains("#NOT-A-TAG"));
    }

    #[test]
    fn tables() {
        let md = Md::parse(DOC);
        let t = &md.tables[0];
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[1].1[0].0, "A-1");
        assert_eq!(&DOC[t.rows[1].0..t.rows[1].0 + 1], "|");
    }
}
