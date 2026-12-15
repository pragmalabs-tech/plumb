//! Rendered Markdown for the Read view (architecture §7, `rich_text`). A file becomes blocks
//! of plain text with styled spans. Every link the parser found, every ID a what defines, and
//! every issue is a span, so the app draws them without parsing anything itself.

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use serde::Serialize;

use crate::file::{FileModel, Target, resolve_relative};
use crate::md::frontmatter;
use crate::model::{Code, EdgeKind, Graph, Id, NodeKind, RelPath};
use crate::text::LineIndex;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BlockKind {
    /// One `key: value` line of frontmatter, shown as written.
    Meta,
    Heading(u8),
    Para,
    /// A list item; `depth` 1 is top level.
    Item {
        depth: u32,
    },
    /// A fenced or indented code block. `lang` is the first word of the fence's info
    /// string, lowercased (`rust` for ```` ```Rust ignore ````), or `None`.
    Code {
        lang: Option<String>,
        /// For a `mermaid` block: the flowchart, or why it can't be drawn (READ-10, READ-11).
        mermaid: Option<Result<crate::mermaid::Flowchart, crate::mermaid::Problem>>,
    },
    Rule,
    /// A table row. `cells` are ranges in the block's text.
    Row {
        header: bool,
        cells: Vec<Range<usize>>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TextSpan {
    /// Byte range in the block's text.
    pub range: Range<usize>,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    /// An ID being defined here (a what's bold label).
    pub id: bool,
    /// Index into `Doc::links`.
    pub link: Option<usize>,
    /// Index into `Doc::problems`.
    pub problem: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Block {
    pub kind: BlockKind,
    /// Inside a block quote.
    pub quote: bool,
    pub text: String,
    pub spans: Vec<TextSpan>,
    /// 1-based line where the block starts in the file.
    pub line: u32,
    /// Byte range in the file.
    #[serde(skip)]
    pub source: Range<usize>,
    /// The what (or rule) this block defines, if any.
    pub defines: Option<Id>,
    /// Pieces of `text` copied as-is from the file: `(text offset, file offset, len)`.
    #[serde(skip)]
    segs: Vec<(usize, usize, usize)>,
}

impl Block {
    fn new(kind: BlockKind, quote: bool, at: usize) -> Self {
        Block {
            kind,
            quote,
            text: String::new(),
            spans: vec![],
            line: 0,
            source: at..at,
            defines: None,
            segs: vec![],
        }
    }

    /// The text range for a file range, if both ends fall in text copied from the file.
    pub fn map(&self, range: Range<usize>) -> Option<Range<usize>> {
        let start = self.segs.iter().find_map(|&(t, s, l)| {
            (s <= range.start && range.start < s + l).then(|| t + range.start - s)
        })?;
        let end = self.segs.iter().find_map(|&(t, s, l)| {
            (s < range.end && range.end <= s + l).then(|| t + range.end - s)
        })?;
        (start < end).then_some(start..end)
    }

    /// The file offset of a text offset, for "open in Source at the same place".
    pub fn source_offset(&self, at: usize) -> usize {
        self.segs
            .iter()
            .find(|&&(t, _, l)| t <= at && at <= t + l)
            .map_or(self.source.start, |&(t, s, _)| s + at - t)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum LinkTo {
    /// An ID: the file it is defined in and the line.
    Node {
        id: Id,
        file: RelPath,
        line: u32,
    },
    /// A file in the repo (Markdown, HTML design, any doc).
    File {
        path: String,
        line: u32,
    },
    Url {
        url: String,
    },
    /// A link that leads nowhere (see `Link::broken`).
    Nowhere,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub to: LinkTo,
    /// The ID or path as written.
    pub label: String,
    /// The `broken-link` message when it doesn't resolve.
    pub broken: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: Code,
    pub message: String,
    pub line: u32,
    pub col: u32,
    /// False when the issue isn't inside any block (such as line 1 of the frontmatter).
    pub shown: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub links: Vec<Link>,
    pub problems: Vec<Problem>,
}

impl Doc {
    /// The block that holds a file offset, or the last one before it.
    pub fn block_at(&self, offset: usize) -> Option<usize> {
        self.blocks.iter().rposition(|b| b.source.start <= offset)
    }

    /// The block that defines an ID.
    pub fn block_defining(&self, id: &str) -> Option<usize> {
        self.blocks
            .iter()
            .position(|b| b.defines.as_deref() == Some(id))
    }
}

struct Builder<'a> {
    text: &'a str,
    blocks: Vec<Block>,
    cur: Option<Block>,
    bold: u32,
    italic: u32,
    quote: u32,
    list: u32,
    /// Open Markdown links: text start, destination, file offset.
    open_links: Vec<(usize, String, usize)>,
    /// Finished Markdown links: block index, text range, destination, file offset.
    md_links: Vec<(usize, Range<usize>, String, usize)>,
    cell_start: usize,
}

impl Builder<'_> {
    fn flush(&mut self) {
        if let Some(mut b) = self.cur.take() {
            while b.text.ends_with('\n') {
                b.text.pop();
            }
            if let BlockKind::Code { lang, mermaid } = &mut b.kind
                && lang.as_deref() == Some("mermaid")
            {
                *mermaid = Some(crate::mermaid::parse(&b.text));
            }
            if !b.text.trim().is_empty() || b.kind == BlockKind::Rule {
                self.blocks.push(b);
            }
        }
    }

    fn start(&mut self, kind: BlockKind, at: usize) {
        self.flush();
        self.cur = Some(Block::new(kind, self.quote > 0, at));
    }

    fn push(&mut self, s: &str, src: Option<usize>, code: bool) {
        if self.cur.is_none() {
            let at = src.unwrap_or(0);
            self.start(BlockKind::Para, at);
        }
        let (bold, italic) = (self.bold > 0, self.italic > 0);
        if let Some(b) = self.cur.as_mut() {
            let start = b.text.len();
            b.text.push_str(s);
            if let Some(src) = src {
                b.segs.push((start, src, s.len()));
                b.source.end = b.source.end.max(src + s.len());
            }
            if bold || italic || code {
                b.spans.push(TextSpan {
                    range: start..b.text.len(),
                    bold,
                    italic,
                    code,
                    ..TextSpan::default()
                });
            }
        }
    }

    fn src_of(&self, r: &Range<usize>, s: &str) -> Option<usize> {
        let raw = self.text.get(r.clone())?;
        if raw == s {
            return Some(r.start);
        }
        raw.find(s).map(|i| r.start + i)
    }
}

/// A token at a file offset: an ID, a name, or a path (`a-z0-9`, `-_./#`).
fn token_len(text: &str, at: usize) -> usize {
    let rest = text.get(at..).unwrap_or("");
    let n: usize = rest
        .char_indices()
        .take_while(|&(i, c)| {
            c.is_alphanumeric()
                || "-_./".contains(c)
                || (c == '#' && (i == 0 || rest.get(..i).is_some_and(|p| p.contains('.'))))
        })
        .map(|(_, c)| c.len_utf8())
        .sum();
    // A trailing `.` ends a sentence, not a name.
    let trimmed = rest.get(..n).unwrap_or("").trim_end_matches('.');
    trimmed
        .len()
        .max(rest.chars().next().map_or(0, char::len_utf8))
}

fn node_link(graph: &Graph, id: &str) -> Option<LinkTo> {
    let n = graph.nodes.iter().find(|n| &*n.id == id)?;
    Some(match n.kind {
        NodeKind::Design | NodeKind::Component | NodeKind::Doc => LinkTo::File {
            path: n.file.to_string(),
            line: 1,
        },
        _ => LinkTo::Node {
            id: n.id.clone(),
            file: n.file.clone(),
            line: n.span.map_or(1, |s| s.line),
        },
    })
}

fn url_or_file(from: &str, dest: &str) -> LinkTo {
    if dest.contains("://") || dest.starts_with("mailto:") {
        return LinkTo::Url {
            url: dest.to_owned(),
        };
    }
    match resolve_relative(from, dest) {
        Ok(path) if !path.is_empty() => LinkTo::File { path, line: 1 },
        _ => LinkTo::Nowhere,
    }
}

/// Renders one Markdown file. `file` is its parsed model (none for docs outside `intent/`).
/// `section` gives the line of a doc's section, `(path, fragment)`, so a rule's Source link
/// opens the doc there (DOCS-3).
pub fn render(
    text: &str,
    path: &str,
    file: Option<&FileModel>,
    graph: &Graph,
    section: &dyn Fn(&str, &str) -> Option<u32>,
) -> Doc {
    let ix = LineIndex::new(text);
    let (_, body_start) = frontmatter::split(text);
    let mut b = Builder {
        text,
        blocks: vec![],
        cur: None,
        bold: 0,
        italic: 0,
        quote: 0,
        list: 0,
        open_links: vec![],
        md_links: vec![],
        cell_start: 0,
    };

    // Frontmatter: one Meta block per line, as written.
    if body_start > 0 {
        let mut at = 0;
        for line in text.get(..body_start).unwrap_or("").split_inclusive('\n') {
            let l = line.trim_end_matches(['\n', '\r']);
            if !l.trim().is_empty() && l.trim() != "---" {
                b.start(BlockKind::Meta, at);
                b.push(l, Some(at), false);
                b.flush();
            }
            at += line.len();
        }
    }

    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    let body = text.get(body_start..).unwrap_or("");
    for (ev, r) in Parser::new_ext(body, opts).into_offset_iter() {
        let r = (r.start + body_start)..(r.end + body_start);
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                b.start(BlockKind::Heading(level as u8), r.start)
            }
            Event::End(
                TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::CodeBlock
                | TagEnd::TableHead
                | TagEnd::TableRow,
            ) => b.flush(),
            Event::Start(Tag::Paragraph) => {
                let in_item = matches!(
                    b.cur.as_ref().map(|c| &c.kind),
                    Some(BlockKind::Item { .. })
                );
                if in_item {
                    if b.cur.as_ref().is_some_and(|c| !c.text.is_empty()) {
                        b.push("\n", None, false);
                    }
                } else if b.list > 0 {
                    let depth = b.list;
                    b.start(BlockKind::Item { depth }, r.start);
                } else {
                    b.start(BlockKind::Para, r.start);
                }
            }
            Event::End(TagEnd::Paragraph) => {
                if b.list == 0 {
                    b.flush();
                }
            }
            Event::Start(Tag::List(_)) => {
                b.flush();
                b.list += 1;
            }
            Event::End(TagEnd::List(_)) => {
                b.flush();
                b.list = b.list.saturating_sub(1);
            }
            Event::Start(Tag::Item) => {
                let depth = b.list;
                b.start(BlockKind::Item { depth }, r.start);
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split(|c: char| c.is_whitespace() || c == ',' || c == '{')
                        .next()
                        .filter(|w| !w.is_empty())
                        .map(str::to_lowercase),
                    CodeBlockKind::Indented => None,
                };
                b.start(
                    BlockKind::Code {
                        lang,
                        mermaid: None,
                    },
                    r.start,
                )
            }
            Event::Start(Tag::BlockQuote(_)) => b.quote += 1,
            Event::End(TagEnd::BlockQuote(_)) => {
                b.flush();
                b.quote = b.quote.saturating_sub(1);
            }
            Event::Rule => {
                b.start(BlockKind::Rule, r.start);
                b.flush();
            }
            Event::Start(Tag::TableHead) => b.start(
                BlockKind::Row {
                    header: true,
                    cells: vec![],
                },
                r.start,
            ),
            Event::Start(Tag::TableRow) => b.start(
                BlockKind::Row {
                    header: false,
                    cells: vec![],
                },
                r.start,
            ),
            Event::Start(Tag::TableCell) => {
                if b.cur.is_none() {
                    b.start(
                        BlockKind::Row {
                            header: false,
                            cells: vec![],
                        },
                        r.start,
                    );
                }
                b.cell_start = b.cur.as_ref().map_or(0, |c| c.text.len());
            }
            Event::End(TagEnd::TableCell) => {
                let start = b.cell_start;
                if let Some(c) = b.cur.as_mut() {
                    let end = c.text.len();
                    if let BlockKind::Row { cells, .. } = &mut c.kind {
                        cells.push(start..end);
                    }
                    // A separator, so cells never touch in the text.
                    c.text.push('\t');
                }
            }
            Event::Start(Tag::Strong) => b.bold += 1,
            Event::End(TagEnd::Strong) => b.bold = b.bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => b.italic += 1,
            Event::End(TagEnd::Emphasis) => b.italic = b.italic.saturating_sub(1),
            Event::Start(Tag::Link { dest_url, .. }) => {
                let at = b.cur.as_ref().map_or(0, |c| c.text.len());
                b.open_links.push((at, dest_url.to_string(), r.start));
            }
            Event::End(TagEnd::Link) => {
                if let Some((start, dest, src)) = b.open_links.pop() {
                    let end = b.cur.as_ref().map_or(0, |c| c.text.len());
                    let block = b.blocks.len();
                    if end > start {
                        b.md_links.push((block, start..end, dest, src));
                    }
                }
            }
            Event::Text(s) => {
                let src = b.src_of(&r, &s);
                b.push(&s, src, false);
            }
            Event::Code(s) => {
                let src = b.src_of(&r, &s);
                b.push(&s, src, true);
            }
            Event::SoftBreak => b.push(" ", None, false),
            Event::HardBreak => b.push("\n", None, false),
            _ => {}
        }
    }
    b.flush();

    let mut doc = Doc {
        blocks: b.blocks,
        links: vec![],
        problems: vec![],
    };
    for blk in &mut doc.blocks {
        blk.line = ix.pos(blk.source.start).line;
    }

    // Markdown links.
    let issues: Vec<_> = graph
        .issues
        .iter()
        .filter(|i| &*i.file == path && !i.ignored)
        .collect();
    let broken_at = |line: u32, col: u32| {
        issues
            .iter()
            .find(|i| i.code == Code::BrokenLink && i.pos.line == line && i.pos.col == col)
            .map(|i| i.message.clone())
    };
    let mut covered: Vec<usize> = vec![];
    for (block, range, dest, src) in b.md_links {
        let p = ix.pos(src);
        let broken = broken_at(p.line, p.col);
        let to = if broken.is_some() {
            LinkTo::Nowhere
        } else {
            url_or_file(path, &dest)
        };
        let link = doc.links.len();
        let label = match &to {
            LinkTo::File { path, .. } => path.clone(),
            _ => dest,
        };
        doc.links.push(Link { to, label, broken });
        covered.push(src);
        if let Some(blk) = doc.blocks.get_mut(block) {
            blk.spans.push(TextSpan {
                range,
                link: Some(link),
                ..TextSpan::default()
            });
        }
    }

    // IDs that whats and rules define here.
    for n in graph
        .nodes
        .iter()
        .filter(|n| &*n.file == path && matches!(n.kind, NodeKind::Spec | NodeKind::Rule))
    {
        let Some(span) = n.span else { continue };
        let at = span.start as usize;
        if let Some(bi) = doc.block_at(at)
            && let Some(blk) = doc.blocks.get_mut(bi)
            && blk.source.contains(&at)
        {
            blk.defines = Some(n.id.clone());
            if let Some(i) = blk.text.find(&*n.id) {
                blk.spans.push(TextSpan {
                    range: i..i + n.id.len(),
                    id: true,
                    ..TextSpan::default()
                });
            }
        }
    }

    // Links the parser found: IDs, hashtags, field values, designs, sources.
    for r in file.map_or(&[][..], |f| f.refs.as_slice()) {
        let at = ix.offset(r.pos);
        if covered.contains(&at) {
            continue;
        }
        let (to, label) = match &r.target {
            Target::Id(id)
            | Target::Journey(id)
            | Target::Design(id)
            | Target::Component(id)
            | Target::Feature(id)
            | Target::Goal(id)
            | Target::Mission(id) => (node_link(graph, id), id.to_string()),
            Target::SoftId(id) => match node_link(graph, id) {
                Some(to) => (Some(to), id.to_string()),
                None => continue,
            },
            Target::Doc(Ok(p)) => {
                let line = (r.kind == EdgeKind::Source)
                    .then(|| {
                        file?
                            .facts
                            .rule_sources
                            .iter()
                            .find(|s| s.rule == r.from && s.path == *p)
                            .and_then(|s| section(p, &s.fragment))
                    })
                    .flatten()
                    .unwrap_or(1);
                (
                    Some(LinkTo::File {
                        path: p.clone(),
                        line,
                    }),
                    p.clone(),
                )
            }
            Target::Doc(Err(u)) => (Some(url_or_file(path, u)), u.clone()),
        };
        let broken = broken_at(r.pos.line, r.pos.col);
        let to = if broken.is_some() {
            LinkTo::Nowhere
        } else {
            to.unwrap_or(LinkTo::Nowhere)
        };
        let len = token_len(text, at);
        let Some(bi) = doc.block_at(at) else { continue };
        let Some(range) = doc.blocks.get(bi).and_then(|blk| blk.map(at..at + len)) else {
            continue;
        };
        let link = doc.links.len();
        doc.links.push(Link { to, label, broken });
        if let Some(blk) = doc.blocks.get_mut(bi) {
            blk.spans.push(TextSpan {
                range,
                link: Some(link),
                ..TextSpan::default()
            });
        }
    }

    // Issues that aren't broken links already shown as links.
    for i in issues {
        if i.code == Code::BrokenLink
            && doc
                .links
                .iter()
                .any(|l| l.broken.as_deref() == Some(&*i.message))
        {
            continue;
        }
        let at = ix.offset(i.pos);
        let len = token_len(text, at);
        let target = doc
            .block_at(at)
            .and_then(|bi| Some((bi, doc.blocks.get(bi)?.map(at..at + len)?)));
        let problem = doc.problems.len();
        doc.problems.push(Problem {
            code: i.code,
            message: i.message.clone(),
            line: i.pos.line,
            col: i.pos.col,
            shown: target.is_some(),
        });
        if let Some((bi, range)) = target
            && let Some(blk) = doc.blocks.get_mut(bi)
        {
            blk.spans.push(TextSpan {
                range,
                problem: Some(problem),
                ..TextSpan::default()
            });
        }
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Workspace;

    fn shopfront(path: &str) -> Doc {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        let ws = Workspace::open(&root).expect("open shopfront");
        ws.render(path).expect("render")
    }

    fn link_text<'a>(d: &'a Doc, label: &str) -> Option<(&'a Block, &'a TextSpan, &'a Link)> {
        d.blocks.iter().find_map(|b| {
            b.spans.iter().find_map(|s| {
                let l = d.links.get(s.link?)?;
                (l.label == label).then_some((b, s, l))
            })
        })
    }

    #[test]
    fn code_block_language() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        let ws = Workspace::open(&root).expect("open shopfront");
        let text = "```Rust ignore\nfn a() {}\n```\n\n```\nplain\n```\n\n    indented\n\n```html,no_run\n<p>\n```\n";
        let d = ws.render_text("docs/x.md", text);
        let langs: Vec<Option<&str>> = d
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKind::Code { lang, .. } => Some(lang.as_deref()),
                _ => None,
            })
            .collect();
        assert_eq!(langs, [Some("rust"), None, None, Some("html")]);
    }

    #[test]
    fn checkout_links_and_ids() {
        let d = shopfront("intent/features/checkout.md");
        let (b, s, l) = link_text(&d, "REFERRAL-2").expect("REFERRAL-2 link");
        assert_eq!(b.text.get(s.range.clone()), Some("REFERRAL-2"));
        assert_eq!(
            l.to,
            LinkTo::Node {
                id: "REFERRAL-2".into(),
                file: "intent/features/referral-credit.md".into(),
                line: 17
            }
        );
        assert!(d.block_defining("CHECKOUT-5").is_some());
        let (b, s, _) = link_text(&d, "docs/billing.md").expect("billing link");
        assert_eq!(b.text.get(s.range.clone()), Some("Billing"));
        let (_, _, l) = link_text(&d, "coupon-field").expect("design link");
        assert_eq!(
            l.to,
            LinkTo::File {
                path: "intent/designs/coupon-field.html".into(),
                line: 1
            }
        );
    }

    #[test]
    fn a_rule_source_opens_the_doc_at_its_section() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ws = Workspace::open(&root).expect("open plumb");
        let d = ws.render("intent/_foundation/rules.md").expect("render");
        let want = ws
            .doc_text("docs/architecture.md")
            .and_then(|t| crate::foundation::section_line(t, "5-budgets-tested-not-hoped-for"))
            .expect("section");
        assert!(want > 1);
        assert!(d.links.iter().any(|l| l.to
            == LinkTo::File {
                path: "docs/architecture.md".into(),
                line: want
            }));
    }

    #[test]
    fn a_doc_gets_its_hashtags_as_links() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        let ws = Workspace::open(&root).expect("open shopfront");
        let d = ws.render_text(
            "docs/notes.md",
            "# Notes\n\nSee #CHECKOUT-5 and #checkout.\n",
        );
        let (_, _, l) = link_text(&d, "CHECKOUT-5").expect("CHECKOUT-5 link");
        assert!(matches!(&l.to, LinkTo::Node { id, .. } if &**id == "CHECKOUT-5"));
        assert!(link_text(&d, "checkout").is_some());
    }

    #[test]
    fn says_how_is_a_problem_on_the_word() {
        let d = shopfront("intent/features/checkout.md");
        let b = d
            .blocks
            .iter()
            .find(|b| b.defines.as_deref() == Some("CHECKOUT-6"))
            .expect("CHECKOUT-6");
        let s = b
            .spans
            .iter()
            .find(|s| s.problem.is_some())
            .expect("problem span");
        assert_eq!(b.text.get(s.range.clone()), Some("Redis"));
    }

    #[test]
    fn broken_design_link_is_marked() {
        let d = shopfront("intent/features/referral-credit.md");
        assert!(
            d.links
                .iter()
                .any(|l| l.broken.is_some() && l.to == LinkTo::Nowhere)
        );
    }

    #[test]
    fn every_shopfront_file_renders_and_spans_fit() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shopfront");
        let ws = Workspace::open(&root).expect("open");
        let paths: Vec<String> = ws
            .files()
            .map(|f| f.path.to_string())
            .filter(|p| p.ends_with(".md"))
            .collect();
        assert!(paths.len() > 8);
        for p in paths {
            let d = ws.render(&p).expect("render");
            for b in &d.blocks {
                for s in &b.spans {
                    assert!(
                        b.text.get(s.range.clone()).is_some(),
                        "{p}: span {:?} outside {:?}",
                        s.range,
                        b.text
                    );
                }
            }
        }
    }

    #[test]
    fn never_panics_on_odd_markdown() {
        let g = Graph::empty("intent");
        for t in [
            "",
            "---",
            "---\na: [",
            "| a |\n|---|\n| `x` |",
            "- [x](",
            "> - **A-1** *b*\n\n```\ncode",
            "é**é**é",
        ] {
            let _ = render(t, "intent/features/x.md", None, &g, &|_, _| None);
        }
    }
}
