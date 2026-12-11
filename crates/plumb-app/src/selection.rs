//! Selecting text in Read (READ-12..16): what ⌘C and the selection's menu copy, and the
//! place Send to terminal types. The selection itself is gpui-base's window selection, drawn
//! by `plumb_ui::select_text`; each run of text reports what it has selected under its place
//! in reading order, `block * RUNS + cell`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::TextSelectionHandle;
use gpui_kit::{App, FocusHandle, Hsla, Subscription, WeakEntity};
use plumb_core::render::{BlockKind, Doc};
use plumb_ui::{Picked, Selectable};

/// Places in reading order per block: one per table cell, else one.
pub const RUNS: u64 = 1024;

/// A Read tab's selection: the handle of each run, what each has selected, and the
/// focus that takes ⌘A.
pub struct ReadSel {
    pub focus: FocusHandle,
    pub picked: Picked,
    /// The file the runs show, for ⌘C.
    pub doc: Rc<RefCell<Option<Rc<Doc>>>>,
    handles: RefCell<HashMap<u64, (TextSelectionHandle, Subscription)>>,
}

impl ReadSel {
    pub fn new(cx: &mut App) -> Self {
        ReadSel {
            focus: cx.focus_handle(),
            picked: Rc::default(),
            doc: Rc::default(),
            handles: RefCell::default(),
        }
    }

    /// The run at `order` joins the selection. Its handle lives as long as the tab; a change
    /// of selection redraws `view`, and ⌘C on the first selected run copies the whole
    /// selection in Read's format.
    pub fn run<V: 'static>(
        &self,
        order: u64,
        color: Hsla,
        view: WeakEntity<V>,
        cx: &mut App,
    ) -> Selectable {
        let mut handles = self.handles.borrow_mut();
        let handle = handles
            .entry(order)
            .or_insert_with(|| {
                let handle = TextSelectionHandle::new("", cx);
                let sub = handle.subscribe(
                    move |_, cx| {
                        let _ = view.update(cx, |_, cx| cx.notify());
                    },
                    cx,
                );
                let (picked, doc) = (self.picked.clone(), self.doc.clone());
                handle.copy_with(
                    move |_| {
                        let picked = picked.borrow();
                        if picked.keys().next() != Some(&order) {
                            return String::new();
                        }
                        doc.borrow()
                            .as_ref()
                            .map(|d| copy_text(d, &picked))
                            .unwrap_or_default()
                    },
                    cx,
                );
                (handle, sub)
            })
            .0
            .clone();
        Selectable {
            handle,
            order,
            picked: self.picked.clone(),
            color,
        }
    }

    /// ⌘A: every run on the page is selected as a whole.
    pub fn select_all(&self, cx: &mut App) {
        for (handle, _) in self.handles.borrow().values() {
            handle.set_local_selection(true, cx);
        }
    }

    /// Forgets what the runs selected, when the file is shown anew.
    pub fn reset(&self) {
        self.picked.borrow_mut().clear();
    }
}

/// The text of one block's selected runs: a cell's range is within the cell, joined by
/// ` | `; otherwise the block's own text.
fn block_part(doc: &Doc, bi: usize, runs: &[(u64, &Range<usize>)]) -> Option<String> {
    let b = doc.blocks.get(bi)?;
    let text = |r: Range<usize>| b.text.get(r).unwrap_or("").to_owned();
    match &b.kind {
        BlockKind::Row { cells, .. } => {
            let parts: Vec<String> = runs
                .iter()
                .filter_map(|(order, r)| {
                    let c = cells.get((order % RUNS) as usize)?;
                    Some(text(c.start + r.start..(c.start + r.end).min(c.end)))
                })
                .collect();
            Some(parts.join(" | "))
        }
        _ => runs.first().map(|(_, r)| text((*r).clone())),
    }
}

/// READ-13: the selection as the text on screen. A link is its text; blocks are split by a
/// blank line, except list items, table rows and frontmatter lines, which follow one another
/// line by line; a list item keeps a `- ` marker indented by its depth; code keeps its line
/// breaks and indentation.
pub fn copy_text(doc: &Doc, picked: &BTreeMap<u64, Range<usize>>) -> String {
    let mut by_block: BTreeMap<usize, Vec<(u64, &Range<usize>)>> = BTreeMap::new();
    for (order, r) in picked {
        by_block
            .entry((order / RUNS) as usize)
            .or_default()
            .push((*order, r));
    }
    let mut out = String::new();
    let mut last: Option<&BlockKind> = None;
    for (bi, runs) in &by_block {
        let Some(b) = doc.blocks.get(*bi) else {
            continue;
        };
        let Some(part) = block_part(doc, *bi, runs) else {
            continue;
        };
        let part = match &b.kind {
            BlockKind::Item { depth } => {
                format!("{}- {part}", "  ".repeat(depth.saturating_sub(1) as usize))
            }
            BlockKind::Code { .. } => part.trim_end_matches('\n').to_owned(),
            _ => part,
        };
        if let Some(prev) = last {
            let tight = matches!(
                (prev, &b.kind),
                (BlockKind::Item { .. }, BlockKind::Item { .. })
                    | (BlockKind::Row { .. }, BlockKind::Row { .. })
                    | (BlockKind::Meta, BlockKind::Meta)
            );
            out.push_str(if tight { "\n" } else { "\n\n" });
        }
        out.push_str(&part);
        last = Some(&b.kind);
    }
    out
}

/// The 1-based lines of the file that the selected blocks cover: from the line the first
/// starts on to the line the last ends on.
pub fn lines(
    doc: &Doc,
    picked: &BTreeMap<u64, Range<usize>>,
    file: &str,
) -> Option<(usize, usize)> {
    let first = (*picked.keys().next()? / RUNS) as usize;
    let last = (*picked.keys().next_back()? / RUNS) as usize;
    let start = doc.blocks.get(first)?.source.start;
    let end = doc.blocks.get(last)?.source.end;
    let line_of = |at: usize| {
        file.get(..at)
            .map(|s| s.matches('\n').count() + 1)
            .unwrap_or(1)
    };
    let a = line_of(start);
    // The block's range may end just after its newline: that is still its last line.
    let b = line_of(end).max(a);
    let b = if end > start && file.get(end - 1..end) == Some("\n") {
        (b - 1).max(a)
    } else {
        b
    };
    Some((a, b))
}

/// READ-16: Copy as Markdown, the whole source lines the selection covers.
pub fn markdown(file: &str, (a, b): (usize, usize)) -> String {
    file.lines()
        .skip(a.saturating_sub(1))
        .take(b + 1 - a)
        .collect::<Vec<_>>()
        .join("\n")
}

/// READ-16: Send to terminal, the selection's place.
pub fn place(path: &str, (a, b): (usize, usize)) -> String {
    if a == b {
        format!("{path}:{a}")
    } else {
        format!("{path}:{a}-{b}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plumb_core::workspace::Workspace;
    use std::path::PathBuf;

    fn fixture(rel: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel)
    }

    fn golden(name: &str, got: &str) {
        let path = fixture("crates/plumb-app/tests/golden").join(name);
        if std::env::var_os("PLUMB_BLESS").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, got).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            got, want,
            "{name} differs; run with PLUMB_BLESS=1 to accept"
        );
    }

    fn doc(text: &str) -> Doc {
        let ws = Workspace::in_memory(&[("intent/features/x.md", text)]);
        ws.render("intent/features/x.md").unwrap()
    }

    const PAGE: &str = "---\nid: X\ngoals: [G]\n---\n\n# Title\n\nSee CHECKOUT-5 and #RULE-A11Y for more.\n\n- first item\n- second item\n  - nested\n\n```rust\nfn main() {\n    let x = 1;\n}\n```\n\n| a | b |\n|---|---|\n| one | two |\n\nAfter.\n";

    fn find(d: &Doc, f: impl Fn(&BlockKind, &str) -> bool) -> usize {
        d.blocks.iter().position(|b| f(&b.kind, &b.text)).unwrap()
    }

    #[test]
    fn copy_matches_the_golden_file() {
        let d = doc(PAGE);
        let para = find(&d, |k, t| *k == BlockKind::Para && t.starts_with("See"));
        let i1 = find(&d, |_, t| t == "first item");
        let i2 = find(&d, |_, t| t == "second item");
        let nested = find(&d, |_, t| t == "nested");
        let code = find(&d, |k, _| matches!(k, BlockKind::Code { .. }));
        let row = find(&d, |k, t| {
            matches!(k, BlockKind::Row { header: false, .. }) && t.contains("one")
        });
        let mut picked = BTreeMap::new();
        let p = &d.blocks[para].text;
        picked.insert(para as u64 * RUNS, p.find("CHECKOUT").unwrap()..p.len());
        picked.insert(i1 as u64 * RUNS, 0..d.blocks[i1].text.len());
        picked.insert(i2 as u64 * RUNS, 0..d.blocks[i2].text.len());
        picked.insert(nested as u64 * RUNS, 0..d.blocks[nested].text.len());
        let c = &d.blocks[code].text;
        picked.insert(
            code as u64 * RUNS,
            0..c.find("    let").unwrap() + "    let x = 1;\n".len(),
        );
        picked.insert(row as u64 * RUNS, 0..3);
        picked.insert(row as u64 * RUNS + 1, 0..3);
        golden("read-copy.txt", &copy_text(&d, &picked));
    }

    #[test]
    fn copy_as_markdown_takes_whole_source_lines_and_place_names_them() {
        let path = "intent/features/checkout.md";
        let file = std::fs::read_to_string(fixture("examples/shopfront").join(path)).unwrap();
        let ws = Workspace::in_memory(&[(path, file.as_str())]);
        let d = ws.render(path).unwrap();
        let spec = find(&d, |_, t| t.starts_with("CHECKOUT-5 "));
        let done = spec + 1;
        assert!(d.blocks[done].text.starts_with("Done when"));
        let mut picked = BTreeMap::new();
        picked.insert(spec as u64 * RUNS, 3..9);
        picked.insert(done as u64 * RUNS, 0..4);
        let at = lines(&d, &picked, &file).unwrap();
        assert_eq!(at, (25, 26));
        assert_eq!(place(path, at), "intent/features/checkout.md:25-26");
        let md = markdown(&file, at);
        assert!(md.starts_with("- **CHECKOUT-5** Only one coupon"), "{md}");
        assert!(
            md.ends_with("  - Done when: a second code swaps in and the total updates."),
            "{md}"
        );
        assert_eq!(place(path, (7, 7)), "intent/features/checkout.md:7");
    }
}
