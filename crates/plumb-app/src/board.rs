//! The Board view: a column for each stage, and a card for each feature and waiting idea that
//! says what happens now (BOARD-1..3).
//!
//! `plumb-run` works the board out from the same files as `plumb show`. This looks again twice a
//! second, so a card moves by itself; nothing a person does here moves one.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::Graph;
use plumb_core::model::Stage;
use plumb_run::Store;
use plumb_run::board::{self, Column};
use plumb_ui::{board as ui, theme};

use crate::app::{Plumb, View};

/// How often it looks at the runs while it's on screen. A card has to move within a second.
const LOOK: Duration = Duration::from_millis(500);
/// A column with more cards than this ends in "… more".
const LONG: usize = 6;

#[derive(Default)]
pub struct Board {
    store: Option<Arc<Store>>,
    /// The project's graph, copied once for each change of its files.
    graph: Option<(u64, Arc<Graph>)>,
    columns: Option<Vec<Column>>,
    /// Goes up each time the columns change.
    version: u64,
    /// Why the last look failed.
    unread: Option<String>,
    /// The long columns that show every card.
    whole: BTreeSet<Stage>,
    task: Option<Task<()>>,
}

impl Board {
    /// The columns as last seen, with a number that tells them from the ones before.
    pub fn known(&self) -> Option<(u64, &[Column])> {
        Some((self.version, self.columns.as_deref()?))
    }

    /// The repo's runs. None in a folder that has none.
    pub fn store(&self) -> Option<Arc<Store>> {
        self.store.clone()
    }

    pub fn unread(&self) -> Option<String> {
        self.unread.clone()
    }
}

type Seen = (Option<Arc<Store>>, Result<Vec<Column>, String>);

fn look(root: &Path, store: Option<Arc<Store>>, g: &Graph) -> Seen {
    // A folder that isn't the top of a git repo has no runs, as in `plumb show`.
    let store = store.or_else(|| crate::agents::open(root).ok().map(Arc::new));
    let s = store.as_deref();
    let live = |r: &plumb_run::Run| {
        // Only a run that says it's going can have a worker, and asking costs a process. A
        // test's runs have none, so there the clock says it.
        r.is_going()
            && if cfg!(test) {
                r.since.is_some()
            } else {
                s.is_some_and(|s| s.is_live(r))
            }
    };
    let columns = board::board(g.clone(), s, live);
    (store, columns)
}

impl Plumb {
    /// Looks now, and again twice a second while the view is open.
    pub fn watch_board(&mut self, cx: &mut Context<Self>) {
        self.board.task = Some(cx.spawn(async move |this, cx| {
            loop {
                let asked = this.update(cx, |this, cx| {
                    let p = this.project.as_ref()?.read(cx);
                    let b = &mut this.board;
                    let graph = match &b.graph {
                        Some((generation, g)) if *generation == p.generation => g.clone(),
                        _ => {
                            let g = Arc::new(p.ws.graph().clone());
                            b.graph = Some((p.generation, g.clone()));
                            g
                        }
                    };
                    Some((p.root.clone(), b.store.clone(), graph))
                });
                let Ok(Some((root, store, graph))) = asked else {
                    return;
                };
                let seen = cx
                    .background_executor()
                    .spawn(async move { look(&root, store, &graph) })
                    .await;
                let open = this.update(cx, |this, cx| {
                    this.board_seen(seen, cx);
                    matches!(this.view, View::Project | View::Board)
                });
                if !open.unwrap_or(false) {
                    return;
                }
                cx.background_executor().timer(LOOK).await;
            }
        }));
    }

    fn board_seen(&mut self, (store, columns): Seen, cx: &mut Context<Self>) {
        let b = &mut self.board;
        b.store = store;
        let (columns, unread) = match columns {
            Ok(c) => (Some(c), None),
            // What was last known stays, under the reason it isn't newer.
            Err(e) => (b.columns.clone(), Some(e)),
        };
        if b.columns != columns || b.unread != unread {
            b.version += 1;
            b.columns = columns;
            b.unread = unread;
            cx.notify();
        }
    }

    pub fn render_board(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let b = &self.board;
        let Some(columns) = &b.columns else {
            let why = b.unread.clone();
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(t.text_muted)
                .child(why.unwrap_or_else(|| "Reading the board…".into()))
                .into_any_element();
        };
        let columns = columns.iter().map(|c| {
            let stage = c.stage;
            let long = c.cards.len() > LONG;
            let whole = b.whole.contains(&stage);
            let shown = if long && !whole { LONG } else { c.cards.len() };
            ui::Column::new(
                stage.as_str(),
                crate::present::stage_tone(stage),
                c.cards.len(),
            )
            .children(c.cards.iter().take(shown).map(|c| {
                ui::Card::new(c.id.to_string(), c.title.clone(), c.says.clone()).warn(c.asks)
            }))
            .when(long, |col| {
                let label = if whole { "Show fewer" } else { "… more" };
                col.more(
                    label,
                    cx.listener(move |this, _, _, cx| {
                        if !this.board.whole.remove(&stage) {
                            this.board.whole.insert(stage);
                        }
                        cx.notify();
                    }),
                )
            })
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(b.unread.clone().map(|e| {
                div()
                    .flex_none()
                    .px(px(12.))
                    .pt(px(10.))
                    .text_color(t.warn)
                    .child(e)
            }))
            .child(
                div()
                    .id("board")
                    .flex_1()
                    .min_h_0()
                    .overflow_x_scroll()
                    .flex()
                    .gap(px(8.))
                    .p(px(12.))
                    .children(columns),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
