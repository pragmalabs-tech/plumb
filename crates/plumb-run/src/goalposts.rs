//! RUN-3: the Builder can't change what it is measured by.

use plumb_core::Workspace;
use plumb_core::model::NodeData;

/// The first line that changed in each agreed spec, and in the ledger. `base` is what the
/// owner agreed, `branch` is what was handed over.
pub fn moved(base: &Workspace, branch: &Workspace) -> Vec<String> {
    let order = base.status_order();
    let at = |s: &str| order.iter().position(|o| o == s);
    let agreed = at("agreed").unwrap_or(1);
    let mut out = Vec::new();
    for n in &base.graph().nodes {
        let NodeData::Spec(s) = &n.data else {
            continue;
        };
        if at(&s.status).unwrap_or(0) < agreed {
            continue;
        }
        let was = block(base, &n.id).map(|(_, _, t)| t).unwrap_or_default();
        match block(branch, &n.id) {
            None => out.push(format!("{} is gone from {}", n.id, n.file)),
            Some((file, line, is)) => {
                out.extend(first_change(was, is, &file, line).map(|c| format!("{} {c}", n.id)));
            }
        }
    }
    let ledger = format!("{}/_foundation/status.md", base.config().root);
    let text = |ws: &Workspace| ws.text(&ledger).unwrap_or("").to_owned();
    out.extend(
        first_change(&text(base), &text(branch), &ledger, 1).map(|c| format!("The ledger {c}")),
    );
    out
}

/// A spec's own lines, from its bullet to the last of its fields, and where they start.
pub(crate) fn block<'a>(ws: &'a Workspace, id: &str) -> Option<(String, u32, &'a str)> {
    let n = ws.graph().node(id)?;
    let span = n.span?;
    let text = ws.text(&n.file)?.get(span.range())?;
    Some((n.file.to_string(), span.line, text.trim_end()))
}

fn first_change(was: &str, is: &str, file: &str, from: u32) -> Option<String> {
    if was == is {
        return None;
    }
    let (mut a, mut b, mut line) = (was.lines(), is.lines(), from);
    loop {
        let (x, y) = (a.next(), b.next());
        if x.is_none() && y.is_none() {
            return None;
        }
        if x != y {
            let show =
                |l: Option<&str>| l.map_or("nothing".to_owned(), |l| format!("“{}”", l.trim()));
            return Some(format!(
                "changed at {file}:{line}\n    was: {}\n    now: {}",
                show(x),
                show(y)
            ));
        }
        line += 1;
    }
}
