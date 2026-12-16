//! The Board view: a column for each stage, and a card for each feature and waiting idea that
//! says what happens now (BOARD-1..3).
//!
//! `plumb-run` works the board out from the same files as `plumb show`. This looks again twice a
//! second, so a card moves by itself; nothing a person does here moves one. A click on a card
//! opens its page beside the board (PAGE-1).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::Graph;
use plumb_core::model::{Id, Stage};
use plumb_run::board::{self, Card, Column};
use plumb_run::{Run, Store};
use plumb_ui::{board as ui, theme};

use crate::app::Plumb;
use crate::page;
use crate::present::{FEATURE, Turn, turn, turn_tone, who};
use crate::spot::spot;

/// How often it looks at the runs while it's on screen. A card has to move within a second.
const LOOK: Duration = Duration::from_millis(500);
/// A column with more cards than this ends in "… more".
const LONG: usize = 5;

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

    /// A feature's card.
    pub fn card(&self, id: &str) -> Option<&Card> {
        let mut all = self.columns.iter().flatten().flat_map(|c| &c.cards);
        all.find(|c| &*c.id == id)
    }

    pub fn unread(&self) -> Option<String> {
        self.unread.clone()
    }
}

/// The cards of one stage.
pub fn cards(columns: &[Column], stage: Stage) -> &[Card] {
    let c = columns.iter().find(|c| c.stage == stage);
    c.map_or(&[], |c| &c.cards)
}

/// "A, B and 2 more".
pub fn few(all: &[String]) -> String {
    match all {
        [first, second, rest @ ..] if !rest.is_empty() => {
            format!("{first}, {second} and {} more", rest.len())
        }
        _ => all.join(", "),
    }
}

/// What may be built now and what is on hold, from the cards themselves.
fn master_says(columns: &[Column]) -> String {
    let ready: Vec<String> = cards(columns, Stage::Ready)
        .iter()
        .map(|c| c.id.to_string())
        .collect();
    let held: Vec<String> = cards(columns, Stage::Decided)
        .iter()
        .map(|c| format!("{} ({})", c.id, hold(c)))
        .collect();
    let now = match ready.len() {
        0 => "Nothing can run now.".to_owned(),
        1 => format!(
            "{} can run now; the Builder picks it when it is free.",
            few(&ready)
        ),
        _ => format!(
            "{} can run now; the Builder picks the first when it is free.",
            few(&ready)
        ),
    };
    if held.is_empty() {
        return now;
    }
    format!("{now} On hold: {}.", few(&held))
}

/// Why a card in Decided is there, as a part of a sentence.
pub fn hold(c: &Card) -> String {
    let says = c.says.strip_prefix("Held by the Master: ");
    let says = says.unwrap_or(&c.says).trim().trim_end_matches('.');
    let mut words = says.chars();
    let first = words.next().map(|c| c.to_lowercase().to_string());
    // A name in capitals, such as TRACK, stays as it is.
    if says.chars().nth(1).is_some_and(char::is_uppercase) {
        return says.to_owned();
    }
    first.unwrap_or_default() + words.as_str()
}

/// Whether a run's worker is there.
fn is_live(s: &Store, r: &Run) -> bool {
    // Only a run that says it's going can have a worker, and asking costs a process. A test's
    // runs have none, so there the clock says it.
    r.is_going()
        && if cfg!(test) {
            r.since.is_some()
        } else {
            s.is_live(r)
        }
}

/// The runs, the columns, and what the open page shows of its run.
type Seen = (
    Option<Arc<Store>>,
    Result<Vec<Column>, String>,
    Option<page::Seen>,
);

fn look(
    root: &Path,
    store: Option<Arc<Store>>,
    (g, files): (&Graph, u64),
    open: Option<&Id>,
    had: Option<&page::Seen>,
) -> Seen {
    // A folder that isn't the top of a git repo has no runs, as in `plumb show`.
    let store = store.or_else(|| crate::agents::open(root).ok().map(Arc::new));
    let s = store.as_deref();
    let live = |r: &Run| s.is_some_and(|s| is_live(s, r));
    let columns = board::board(g.clone(), s, live);
    let page = open
        .zip(s)
        .map(|(id, s)| page::look(s, id, (g, files), live, had));
    // A page that can't be read says why where the board does.
    let (columns, page) = match page.transpose() {
        Ok(page) => (columns, page),
        Err(e) => (Err(e), None),
    };
    (store, columns, page)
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
                    let page = (this.page.open.clone(), this.page.seen());
                    Some((p.root.clone(), b.store.clone(), (graph, p.generation), page))
                });
                let Ok(Some((root, store, (graph, files), (id, had)))) = asked else {
                    return;
                };
                let seen = cx
                    .background_executor()
                    .spawn(async move {
                        look(&root, store, (&graph, files), id.as_ref(), had.as_deref())
                    })
                    .await;
                let open = this.update(cx, |this, cx| {
                    this.board_seen(seen, cx);
                    this.view.is_whole()
                });
                if !open.unwrap_or(false) {
                    return;
                }
                cx.background_executor().timer(LOOK).await;
            }
        }));
    }

    fn board_seen(&mut self, (store, columns, page): Seen, cx: &mut Context<Self>) {
        self.page_seen(page, cx);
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

    pub fn render_board(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let page = self.render_page(window, cx);
        let board = self.render_change(cx);
        let board = board.unwrap_or_else(|| self.render_columns(cx));
        let beside = if self.dock_shows() {
            self.dock_w(window)
        } else {
            0.
        };
        let wide = f32::from(window.viewport_size().width) - beside;
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(board)
            .children(page.map(|p| page::panel(page::width(wide), p, cx)))
            .into_any_element()
    }

    fn render_columns(&mut self, cx: &mut Context<Self>) -> AnyElement {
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
        let master = master_says(columns);
        let columns = columns.iter().map(|c| {
            let stage = c.stage;
            let long = c.cards.len() > LONG;
            let whole = b.whole.contains(&stage);
            let shown = if long && !whole { LONG } else { c.cards.len() };
            ui::Column::new(
                stage.as_str(),
                who(stage),
                turn_tone(turn(stage, false)),
                c.cards.len(),
            )
            .children(c.cards.iter().take(shown).map(|c| {
                let card =
                    ui::Card::new(c.id.to_string(), FEATURE, c.title.clone(), c.says.clone())
                        .call(turn(stage, c.asks) == Turn::Yours)
                        .chosen(self.page.open.as_ref() == Some(&c.id))
                        .when(self.has_page(&c.id, cx), |card| {
                            let id = c.id.clone();
                            card.on_click(
                                cx.listener(move |this, _, w, cx| this.open_page(&id, w, cx)),
                            )
                        });
                let mark = spot(|| format!("card-{}", c.id));
                div().relative().flex_none().child(card).children(mark)
            }))
            .when(long, |col| {
                let label = if whole {
                    "Show fewer".to_owned()
                } else {
                    format!("… {} more", c.cards.len() - shown)
                };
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
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(16.))
            .pt(px(16.))
            .children(
                b.unread
                    .clone()
                    .map(|e| div().flex_none().px(px(20.)).text_color(t.warn).child(e)),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(20.))
                    .child(ui::says("Master agent", master, cx)),
            )
            .child(
                div()
                    .id("board")
                    .flex_1()
                    .min_h_0()
                    .overflow_x_scroll()
                    .flex()
                    .gap(px(8.))
                    .px(px(20.))
                    .pb(px(16.))
                    .children(columns),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
