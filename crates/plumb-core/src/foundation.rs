//! Foundation files (format-spec §5) and source-section hashing (§11.4, §11.5).

use sha2::{Digest, Sha256};

use crate::file::{FileModel, LedgerRow, RuleSource, StatusDef};
use crate::ids;
use crate::md::{self, Md};
use crate::model::{Code, Node, NodeData, NodeKind, RuleData};
use crate::text::LineIndex;

/// GitHub-style heading slug: lowercase, keep letters, digits, spaces, `-` and `_`,
/// then spaces → `-`.
pub fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The section of `text` under the heading whose slug is `fragment`: from the heading line to
/// the line before the next heading of the same or a higher level, trimmed.
pub fn source_section<'a>(text: &'a str, fragment: &str) -> Option<&'a str> {
    let mut heads: Vec<(usize, usize, usize)> = Vec::new(); // (line start, level, line index)
    let mut in_fence = false;
    let mut offset = 0;
    for (n, line) in text.split('\n').enumerate() {
        if line.starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence {
            let level = line.bytes().take_while(|&b| b == b'#').count();
            let rest = line.get(level..).unwrap_or("");
            if (1..=6).contains(&level) && rest.starts_with([' ', '\t']) {
                heads.push((offset, level, n));
            }
        }
        offset += line.len() + 1;
    }
    let (k, &(start, level, _)) = heads.iter().enumerate().find(|(_, (start, level, _))| {
        let line = text
            .get(*start..)
            .unwrap_or("")
            .split('\n')
            .next()
            .unwrap_or("");
        slug(line.get(*level..).unwrap_or("")) == fragment
    })?;
    let end = heads
        .iter()
        .skip(k + 1)
        .find(|(_, l, _)| *l <= level)
        .map_or(text.len(), |(s, _, _)| s.saturating_sub(1));
    Some(text.get(start..end.max(start))?.trim())
}

/// The 1-based line of the heading whose slug is `fragment` (DOCS-3).
pub fn section_line(text: &str, fragment: &str) -> Option<u32> {
    let sec = source_section(text, fragment)?;
    let at = (sec.as_ptr() as usize).checked_sub(text.as_ptr() as usize)?;
    let before = text.get(..at)?;
    u32::try_from(before.matches('\n').count() + 1).ok()
}

/// First 7 lowercase hex characters of the SHA-256 of `s`.
pub fn short_hash(s: &str) -> String {
    let digest = Sha256::digest(s.as_bytes());
    digest
        .iter()
        .take(4)
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
        .chars()
        .take(7)
        .collect()
}

/// `statuses.md`: bold names under `## Statuses`, in order, with `Evidence:`.
pub fn statuses(text: &str, md: &Md, file: &mut FileModel) {
    for item in md.items_in("statuses") {
        let (line, at) = md::item_line(text, item);
        let Some((name, _, _, _)) = md::bold_label(&line, at) else {
            continue;
        };
        let evidence = md.children(item).find_map(|c| {
            let (l, a) = md::item_line(text, c);
            md::field(&l, a)
                .filter(|(k, _, _)| k.eq_ignore_ascii_case("evidence"))
                .map(|(_, v, _)| v)
        });
        file.facts.statuses.push(StatusDef {
            name: name.to_lowercase(),
            evidence,
        });
    }
}

/// `status.md`: the first table with the columns `What | Status | Since | Evidence`.
pub fn ledger(md: &Md, ix: &LineIndex, file: &mut FileModel) {
    let want = ["spec", "status", "since", "evidence"];
    let Some(table) = md.tables.iter().find(|t| {
        t.rows.first().is_some_and(|(_, cells)| {
            cells.len() >= 4
                && cells
                    .iter()
                    .zip(want)
                    .all(|((c, _), w)| c.eq_ignore_ascii_case(w))
        })
    }) else {
        return;
    };
    file.facts.has_ledger = true;
    for (start, cells) in table.rows.iter().skip(1) {
        let cell = |i: usize| cells.get(i).map(|(c, _)| c.clone()).unwrap_or_default();
        let id = cell(0);
        if id.is_empty() {
            continue;
        }
        let evidence = cell(3)
            .split(',')
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .map(str::to_owned)
            .collect();
        file.facts.ledger.push(LedgerRow {
            id: id.as_str().into(),
            status: cell(1).to_lowercase(),
            since: cell(2),
            evidence,
            pos: ix.pos(*start),
        });
    }
}

/// `rules.md`: bold `RULE-*` items under `## Rules`, with `Source:` and `Source hash:`.
pub fn rules(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    for item in md.items_in("rules") {
        let (line, at) = md::item_line(text, item);
        let Some((id, id_at, rest, _)) = md::bold_label(&line, at) else {
            continue;
        };
        if !ids::is_upper_kebab(&id) {
            file.issue(
                Code::Parse,
                ix.pos(id_at),
                format!("**{id}** isn't a valid rule ID. Use UPPER-KEBAB, like RULE-VAT."),
                vec![],
            );
            continue;
        }
        let id: crate::model::Id = id.as_str().into();
        let mut data = RuleData {
            text: rest,
            ..RuleData::default()
        };
        let mut source: Option<RuleSource> = None;
        for child in md.children(item) {
            let (l, a) = md::item_line(text, child);
            let Some((key, value, value_at)) = md::field(&l, a) else {
                continue;
            };
            if key.eq_ignore_ascii_case("source") {
                let (path, fragment) = value.split_once('#').unwrap_or((value.as_str(), ""));
                data.source = Some(value.clone());
                let line_end = text
                    .get(a..)
                    .and_then(|s| s.find('\n'))
                    .map_or(text.len(), |j| a + j);
                // "  - " before the key, reused when `rehash` adds a Source hash line.
                let line_start = text
                    .get(..a)
                    .and_then(|t| t.rfind('\n'))
                    .map_or(0, |j| j + 1);
                let indent = text.get(line_start..a).unwrap_or("").to_owned();
                source = Some(RuleSource {
                    rule: id.clone(),
                    path: path.to_owned(),
                    fragment: fragment.to_owned(),
                    key_pos: ix.pos(a),
                    value_pos: ix.pos(value_at),
                    line_end,
                    prefix: indent,
                    hash: None,
                    hash_key_pos: None,
                    hash_range: None,
                });
            } else if key.eq_ignore_ascii_case("source hash") {
                data.source_hash = Some(value.clone());
                if let Some(s) = source.as_mut() {
                    s.hash = Some(value.clone());
                    s.hash_key_pos = Some(ix.pos(a));
                    s.hash_range = Some(value_at..value_at + value.len());
                }
            }
        }
        if let Some(s) = source {
            file.refs_source(&s);
            file.facts.rule_sources.push(s);
        }
        file.nodes.push(Node {
            kind: NodeKind::Rule,
            id,
            title: None,
            summary: None,
            file: file.path.clone(),
            span: Some(ix.span(item.range.clone())),
            data: NodeData::Rule(data),
        });
    }
}

/// The how words `says-how` uses when no glossary has a `## How words` section
/// (format-spec §11.21). Specific names come first, so they win under list order.
pub const DEFAULT_HOW_WORDS: &[&str] = &[
    "Redis",
    "Postgres",
    "MySQL",
    "MongoDB",
    "Kafka",
    "SQL",
    "database",
    "cache",
    "queue",
    "endpoint",
    "schema",
    "JSON",
    "cron",
    "microservice",
];

/// `glossary.md`: comma-separated words in list items under `## How words`.
/// A `## How words` heading, even with no items, means the repo has its own list.
pub fn how_words(text: &str, md: &Md, file: &mut FileModel) {
    let has_section = md
        .headings
        .iter()
        .any(|h| h.level == 2 && h.text.eq_ignore_ascii_case("how words"));
    if !has_section {
        return;
    }
    let words = file.facts.how_words.get_or_insert_with(Vec::new);
    for item in md.items_in("how words") {
        let (line, _) = md::item_line(text, item);
        words.extend(
            line.split(',')
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(str::to_owned),
        );
    }
}

/// `journeys.md`: top-level bold lowercase names, anywhere in the file.
pub fn journeys(text: &str, md: &Md, ix: &LineIndex, file: &mut FileModel) {
    for item in md.items.iter().filter(|i| i.depth == 1) {
        let (line, at) = md::item_line(text, item);
        let Some((name, name_at, rest, _)) = md::bold_label(&line, at) else {
            continue;
        };
        if !ids::is_lower_kebab(&name) {
            file.issue(
                Code::Parse,
                ix.pos(name_at),
                format!("**{name}** isn't a valid journey name. Use lowercase, like checkout."),
                vec![],
            );
            continue;
        }
        file.nodes.push(Node {
            kind: NodeKind::Journey,
            id: name.as_str().into(),
            title: None,
            summary: (!rest.is_empty()).then_some(rest),
            file: file.path.clone(),
            span: Some(ix.span(item.range.clone())),
            data: NodeData::None(Default::default()),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_line_finds_the_heading() {
        let t = "# A\n\ntext\n\n## 5. Budgets\n\nfast\n";
        assert_eq!(section_line(t, "5-budgets"), Some(5));
        assert_eq!(section_line(t, "a"), Some(1));
        assert_eq!(section_line(t, "nope"), None);
    }

    #[test]
    fn slugs_follow_github() {
        assert_eq!(slug("Refunds"), "refunds");
        assert_eq!(
            slug("10. What the parser must guarantee"),
            "10-what-the-parser-must-guarantee"
        );
        assert_eq!(slug("Terminal (right dock)"), "terminal-right-dock");
        assert_eq!(
            slug("9. Writing rules, for people and agents"),
            "9-writing-rules-for-people-and-agents"
        );
    }

    const BILLING: &str = "# Billing\n\nWritten by the finance team. Linked from intent as a source; never edited by the intent tools.\n\n## Refunds\n\nCustomers can ask for a refund within 14 days of delivery. Refunds go back to the original payment method within 5 working days.\n\n## Invoices\n\nEvery paid order gets a VAT invoice by email.\n";

    #[test]
    fn shopfront_refunds_hash() {
        let section = source_section(BILLING, "refunds").unwrap();
        assert!(section.starts_with("## Refunds"));
        assert!(section.ends_with("working days."));
        assert_eq!(short_hash(section), "a879d11");
    }

    #[test]
    fn section_runs_to_next_heading_of_same_or_higher_level() {
        let t = "# A\n\n## B\n\nb\n\n### C\n\nc\n\n## D\n\nd\n";
        assert_eq!(source_section(t, "b").unwrap(), "## B\n\nb\n\n### C\n\nc");
        assert_eq!(source_section(t, "a").unwrap(), t.trim());
        assert_eq!(source_section(t, "d").unwrap(), "## D\n\nd");
        assert!(source_section(t, "nope").is_none());
    }

    #[test]
    fn headings_in_code_fences_dont_count() {
        let t = "## A\n\n```\n## B\n```\n\nx\n";
        assert!(source_section(t, "b").is_none());
        assert!(source_section(t, "a").unwrap().ends_with('x'));
    }
}
