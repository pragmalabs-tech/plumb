//! A feature's page: why it exists, its specs as written, what it needs and unlocks, and what its
//! run needs from the owner (PAGE-1..7). It opens beside Board and Project, from a card, a node or
//! ⌘P, and looks like `design/factory/page-*.png`.
//!
//! What a run says is read in the background with the board, twice a second. Every button does what
//! the command of the same name does, by calling the same function of `plumb-run`. What is said to
//! the Shaper is in `page/talk.rs`.

mod talk;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::Graph;
use plumb_core::model::{Id, NodeData, Stage};
use plumb_core::render::{Block, BlockKind, Doc, LinkTo};
use plumb_run::board::{Card, minutes};
use plumb_run::check::{Checked, Outcome, Proof};
use plumb_run::crew::Doing;
use plumb_run::shape::{self, Agreeing, Talk};
use plumb_run::{Hold, Phase, Proven, Question, Run, State, Store, git};
use plumb_ui::page::{ask_box, fact, outcome, part_head};
use plumb_ui::tokens::size;
use plumb_ui::{
    Button, ButtonKind, Check, Choice, Look, PanelHead, RichText, TextBase, Went, mono, theme,
};

use crate::app::{Goto, Mode, Plumb, View};
use crate::overview::Whole;
use crate::present::{FEATURE, turn, turn_tone, who};
use crate::spot::spot;

/// The page beside a view: this much of the room for both, in these limits.
const SHARE: f32 = 0.375;
const WIDTH: (f32, f32) = (380., 540.);
/// This many of the newest steps show before the rest is asked for.
const STEPS: usize = 6;
/// The words beside a step, and beside a result.
const STEP_W: f32 = 52.;
const RESULT_W: f32 = 70.;
const PICTURE_H: f32 = 180.;
/// A line in the field for your words: with 2 px above and below it and its border, it's as
/// high as a button.
const LINE_H: f32 = 18.;

pub fn width(wide: f32) -> f32 {
    (wide * SHARE).clamp(WIDTH.0, WIDTH.1)
}

/// The panel that a page is in.
pub fn panel(wide: f32, page: AnyElement, cx: &App) -> Div {
    let t = theme(cx);
    div()
        .flex_none()
        .w(px(wide))
        .h_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .pt(px(14.))
        .px(px(20.))
        .gap(px(14.))
        .bg(t.bg_panel)
        .border_l_1()
        .border_color(t.border)
        .text_size(px(13.))
        .relative()
        .children(spot(|| "panel".into()))
        .child(page)
}

/// What is known about the open feature's run.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    feature: Id,
    /// The run that is under way. None for one that is over, or that never began.
    run: Option<Run>,
    live: bool,
    steps: Vec<String>,
    /// How long it worked since its time limit last began.
    time: String,
    hold: Option<Hold>,
    proven: Option<Result<Proven, String>>,
    /// What `proven` or `agreeing` was read from.
    at: String,
    /// What is being discussed. Then `run` is the Shaper's.
    talk: Option<Talk>,
    /// What Agree would do, when that is the owner's to press.
    agreeing: Option<Result<Agreeing, String>>,
    /// Why nothing can be started now (PAGE-7).
    blocked: Option<String>,
}

/// Reads it. `had` is the last one, so that the proof isn't worked out again for nothing. `g` is
/// what the files say, and `files` another number each time they change.
pub fn look(
    store: &Store,
    id: &Id,
    (g, files): (&Graph, u64),
    live: impl Fn(&Run) -> bool,
    had: Option<&Seen>,
) -> Result<Seen, String> {
    let (run, talk) = match shape::talk(store, id) {
        Some((r, t)) => (Some(r), Some(t)),
        None => (store.last(id), None),
    };
    let is_live = run.as_ref().is_some_and(&live);
    let run = run.filter(|r| r.is_open() || is_live);
    let waits = run.as_ref().filter(|r| r.state == State::Waiting);
    let (mut at, mut proven, mut agreeing) = (String::new(), None, None);
    let stage = g.node(id).and_then(|n| match &n.data {
        NodeData::Feature(f) => Some(f.stage),
        _ => None,
    });
    let undecided = match &talk {
        Some(_) => stage.is_some() && waits.is_some(),
        None => stage == Some(Stage::Discussion),
    };
    if undecided {
        at = format!("{files} {}", git::sha(&store.repo, "HEAD")?);
        agreeing = match had {
            Some(h) if h.at == at && h.run == run => h.agreeing.clone(),
            _ => Some(shape::agreeing(store, id)),
        };
    } else if let Some(r) = waits.filter(|_| talk.is_none()) {
        let head = git::text(&store.repo, &["log", "-1", "--format=%H %D"])?;
        at = format!("{} {head}", r.name());
        proven = match had {
            Some(h) if h.at == at && h.run == run => h.proven.clone(),
            _ => Some(plumb_run::proven(store, id)),
        };
    }
    // Only a feature that is ready has the button that this is for.
    let blocked = match stage {
        Some(Stage::Ready) => blocked(store, live)?,
        _ => None,
    };
    Ok(Seen {
        feature: id.clone(),
        live: is_live,
        steps: run.as_ref().map(|r| store.steps(r)).unwrap_or_default(),
        time: run.as_ref().map_or_else(String::new, |r| {
            minutes(r.seconds().saturating_sub(r.limit_from))
        }),
        hold: store.holds()?.remove(&**id),
        run,
        proven,
        at,
        talk,
        agreeing,
        blocked,
    })
}

/// What `plumb run` refuses to start anything for, in the order it looks (PAGE-7).
fn blocked(store: &Store, live: impl Fn(&Run) -> bool) -> Result<Option<String>, String> {
    if store.desk()?.paused {
        return Ok(Some("The agents are paused. Resume them first.".into()));
    }
    let going = store.all().into_iter().find(|r| live(r));
    Ok(going.map(|r| format!("{} is being built. One at a time.", r.feature)))
}

/// What a button of the page does.
#[derive(Debug, Clone)]
enum Act {
    /// Starts a feature that is ready.
    Build,
    Stop,
    GoOn,
    Answer(String),
    Accept,
    SendBack(String),
    Lift,
    /// Says something to the Shaper, or answers it.
    Discuss(String),
    Agree,
    /// With the reason.
    Drop(String),
    /// Puts a feature back as it was before it was opened again.
    Leave,
}

/// What is typed on the page: an answer, or what should be different.
struct Words {
    /// What the empty field says. Another hint is another field.
    hint: &'static str,
    input: Entity<TextareaState>,
    _sub: Subscription,
}

#[derive(Default)]
pub struct Page {
    pub open: Option<Id>,
    seen: Option<Arc<Seen>>,
    /// The file as blocks, with the project's generation.
    doc: Option<(u64, Rc<Doc>)>,
    words: Option<Words>,
    /// The owner picked their own words over what the Builder suggests.
    own_words: bool,
    /// The choice that is picked in the Shaper's question. None is the one it recommends.
    picked: Option<usize>,
    /// What depends on the feature shows, before it's opened again.
    reopening: bool,
    /// The reason to drop it is asked.
    dropping: bool,
    /// What only a person can check and the owner has, for one version of the work.
    ticked: (String, BTreeSet<(String, String)>),
    /// Every step shows.
    all_steps: bool,
    /// An action is being done. Another press waits for it.
    busy: bool,
    /// Why the last one wasn't done.
    refused: Option<String>,
    /// The change itself, line by line, over the view beside the page.
    change: Option<Rc<Vec<SharedString>>>,
}

impl Page {
    pub fn seen(&self) -> Option<Arc<Seen>> {
        self.seen.clone()
    }

    fn run(&self) -> Option<&Run> {
        self.seen.as_ref()?.run.as_ref()
    }

    /// Everything that only a person can check, as the spec and the line that says so.
    fn hand(&self) -> Vec<(&str, &Proof)> {
        let Some(Ok(p)) = self.seen.as_ref().and_then(|s| s.proven.as_ref()) else {
            return vec![];
        };
        let all = p.specs.iter().flat_map(|(_, r)| {
            let hand = r.proofs.iter().filter(|p| p.outcome == Outcome::Person);
            hand.map(|p| (r.spec.as_str(), p))
        });
        all.collect()
    }

    fn is_ticked(&self, spec: &str, p: &Proof) -> bool {
        let is_now = self.run().is_some_and(|r| r.checked == self.ticked.0);
        is_now && self.ticked.1.contains(&(spec.to_owned(), p.check.clone()))
    }

    /// Proven, and all that only the owner can check is ticked (PAGE-4).
    fn may_accept(&self) -> bool {
        let proven = self.seen.as_ref().and_then(|s| s.proven.as_ref());
        proven.is_some_and(Result::is_ok) && self.hand().iter().all(|(s, p)| self.is_ticked(s, p))
    }

    fn typed(&self, cx: &App) -> String {
        let w = self.words.as_ref();
        w.map_or_else(String::new, |w| w.input.read(cx).value().to_string())
    }
}

/// What goes on with a session in a shell, in the copy it belongs to.
fn session_line(copy: &std::path::Path, session: &str) -> String {
    let quoted = crate::issues::sh_quote;
    let copy = quoted(&copy.display().to_string());
    format!("cd {copy} && claude --resume {}\r", quoted(session))
}

/// The program a worker runs with: this one, which knows `run-worker` (see `main`).
pub fn plumb(store: &Store) -> Result<PathBuf, String> {
    // A test's own program isn't Plumb. It puts another beside its repo.
    if cfg!(test) {
        return Ok(store.repo.with_extension("worker"));
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

fn act(store: &Store, id: &str, act: Act) -> Result<(), String> {
    let started = crate::desk::let_go;
    match act {
        Act::Stop => plumb_run::stop(store, Some(id)).map(drop),
        Act::Lift => plumb_run::lift(store, id).map(drop),
        Act::Accept => plumb_run::accept(store, id).map(drop),
        Act::GoOn if shape::talk(store, id).is_some() => {
            shape::go_on(store, id, &plumb(store)?).map(started)
        }
        Act::Discuss(w) => shape::discuss(store, id, &w, &plumb(store)?).map(started),
        Act::Agree => shape::agree(store, id).map(drop),
        Act::Drop(why) => shape::drop_it(store, id, &why),
        Act::Leave => shape::leave(store, id),
        Act::Build | Act::GoOn => plumb_run::start(store, Some(id), &plumb(store)?).map(started),
        Act::Answer(w) => plumb_run::answer(store, id, &w, &plumb(store)?).map(started),
        Act::SendBack(w) => plumb_run::send_back(store, id, &w, &plumb(store)?).map(started),
    }
}

impl Plumb {
    pub fn is_feature(&self, id: &str, cx: &App) -> bool {
        let node = self.project(cx).and_then(|p| p.ws.graph().node(id));
        node.is_some_and(|n| matches!(n.data, NodeData::Feature(_)))
    }

    /// What has a page: a feature, and an idea until it has become one.
    pub fn has_page(&self, id: &str, cx: &App) -> bool {
        self.is_feature(id, cx) || self.is_idea(id, cx)
    }

    /// Opens a feature's page, or an idea's, beside Board or Project; from any other view, in Project.
    pub fn open_page(&mut self, id: &Id, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_page(id, cx) {
            return;
        }
        if !self.beside() {
            self.set_view(View::Project, cx);
        }
        if self.page.open.as_ref() != Some(id) {
            self.looked_at_page(cx);
            self.page = Page {
                open: Some(id.clone()),
                busy: self.page.busy,
                ..Page::default()
            };
        }
        self.show_open_page(cx);
        if self.view == View::Board {
            self.focus.focus(window, cx);
        }
        // Its run is known at once, not with the next look.
        self.watch_board(cx);
        cx.notify();
    }

    pub fn close_page(&mut self, cx: &mut Context<Self>) {
        if self.page.open.is_some() {
            self.looked_at_page(cx);
            self.page = Page {
                busy: self.page.busy,
                ..Page::default()
            };
            cx.notify();
        }
    }

    pub fn page_seen(&mut self, seen: Option<Seen>, cx: &mut Context<Self>) {
        let seen = seen.filter(|s| self.page.open.as_ref() == Some(&s.feature));
        if seen.is_some() && self.page.seen.as_deref() != seen.as_ref() {
            self.page.seen = seen.map(Arc::new);
            if self.page.run().is_none_or(|r| r.state != State::Waiting) {
                self.page.change = None;
            }
            self.follow_talk(cx);
            cx.notify();
        }
    }

    fn act(&mut self, what: Act, cx: &mut Context<Self>) {
        let (Some(id), Some(store)) = (self.page.open.clone(), self.board.store()) else {
            return;
        };
        if self.page.busy
            || matches!(what, Act::Accept) && !self.page.may_accept()
            || matches!(what, Act::Agree) && !self.page.may_agree()
        {
            return;
        }
        let seen = self.page.seen.as_ref();
        let talk = seen.and_then(|s| s.talk.clone()).unwrap_or_default();
        let dropped = matches!(what, Act::Drop(_));
        self.page.busy = true;
        self.page.refused = None;
        cx.notify();
        let (feature, at) = (id.clone(), store.repo.clone());
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { act(&store, &feature, what) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.page.busy = false;
                this.reread_after(&id, &talk, &at, cx);
                if this.page.open.as_ref() == Some(&id) {
                    if done.is_ok() {
                        this.page.change = None;
                        // What was typed has been used.
                        this.page.words = None;
                        this.page.own_words = false;
                        this.page.picked = None;
                        this.page.reopening = false;
                        this.page.dropping = false;
                    }
                    if dropped && done.is_ok() {
                        // There is nothing left to decide about it.
                        this.close_page(cx);
                    }
                    this.page.refused = done.err();
                }
                this.watch_board(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The feature's file and the ledger are what an answer and a merge write: they're on screen
    /// at once, without waiting for the file watcher.
    fn reread_after(&mut self, id: &Id, talk: &Talk, at: &std::path::Path, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone().filter(|p| p.read(cx).root == at) else {
            return;
        };
        project.update(cx, |p, cx| {
            let files = [
                p.ws.graph().node(id).map(|n| n.file.to_string()),
                Some(format!("{}/_foundation/status.md", p.ws.config().root)),
            ];
            let talked = talk::talk_files(talk, &p.ws);
            for f in files.into_iter().flatten().chain(talked) {
                p.reread(&f, cx);
            }
        });
    }

    /// Where the owner types, made when there is none.
    fn field(
        &mut self,
        hint: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx).clone();
        let show = |input: &Entity<TextareaState>| {
            let name = || "words".to_owned();
            let field = div().debug_selector(name).relative().flex_1().min_w_0();
            field
                .children(spot(|| "words".into()))
                .child(
                    // As high as the buttons beside it while it has one line (LOOK-2).
                    // The small size has 2 px above and below the line, and 8 at its sides.
                    Textarea::new(input)
                        .with_size(Size::Small)
                        .text_size(px(12.))
                        .line_height(px(LINE_H))
                        .min_h(px(size::BUTTON_HEIGHT))
                        // With the 8 it has inside.
                        .px(px(6.))
                        .bg(t.bg_editor)
                        .border_color(t.border_field),
                )
                .into_any_element()
        };
        if let Some(w) = self.page.words.as_ref().filter(|w| w.hint == hint) {
            return show(&w.input);
        }
        let input = cx.new(|cx| {
            let state = TextareaState::new(window, cx).auto_grow(1, 6);
            state.placeholder(hint)
        });
        let sub = cx.subscribe(&input, |this: &mut Self, _, ev: &InputEvent, cx| {
            // Who clicks or types there means their own words.
            if matches!(ev, InputEvent::Focus | InputEvent::Change) {
                this.page.own_words = true;
            }
            cx.notify();
        });
        let field = show(&input);
        self.page.own_words = false;
        self.page.words = Some(Words {
            hint,
            input,
            _sub: sub,
        });
        field
    }

    /// The file itself, to read (DESK-6).
    fn page_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.page.open.clone() else {
            return;
        };
        self.open_node(&id, window, cx);
        if self.tabs.get(self.active).map(|t| t.mode) == Some(Mode::Source) {
            self.toggle_source(window, cx);
        }
    }

    /// The agent's own session, when there is one and nobody works in it now. Two can't.
    fn session(&self) -> Option<(PathBuf, String)> {
        let seen = self.page.seen.as_ref().filter(|s| !s.live)?;
        let run = seen.run.as_ref()?;
        let copy = self.board.store()?.copy_of(run);
        Some((copy, run.session.clone()?))
    }

    /// "Open session in terminal" (DESK-6): goes on with the agent's session by hand, in its copy.
    fn open_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((copy, session)) = self.session() else {
            return;
        };
        if let Some(term) = self.add_terminal(None, window, cx) {
            let line = session_line(&copy, &session);
            term.update(cx, |t, _| t.write(&line));
        }
    }

    /// Source is one click away (PAGE-1).
    pub fn page_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.page.open.clone() else {
            return;
        };
        self.open_node(&id, window, cx);
        if self.tabs.get(self.active).map(|t| t.mode) == Some(Mode::Rendered) {
            self.toggle_source(window, cx);
        }
    }

    /// Shows the change itself over the view beside the page (PAGE-4).
    fn show_change(&mut self, cx: &mut Context<Self>) {
        let (Some(run), Some(store)) = (self.page.run().cloned(), self.board.store()) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let of = run.feature.clone();
            let change = cx
                .background_executor()
                .spawn(async move { plumb_run::change(&store, &run) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.page.open.as_deref() != Some(&of) {
                    return;
                }
                match change {
                    // A tab has no width of its own here.
                    Ok(c) => {
                        let lines = c.lines().map(|l| l.replace('\t', "    ").into());
                        this.page.change = Some(Rc::new(lines.collect()));
                    }
                    Err(e) => this.page.refused = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// What shows over the view beside the page. None when it's the view itself.
    pub fn render_change(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx).clone();
        let lines = self.page.change.clone()?;
        let branch = self.page.run()?.branch();
        let n = lines.len();
        let longest = (0..n).max_by_key(|i| lines.get(*i).map(|l| l.len()));
        let list = uniform_list("change-lines", n, move |range, _, cx| {
            let t = theme(cx);
            let colour = |l: &str| match l.as_bytes().first() {
                _ if ["+++", "---", "diff ", "index "]
                    .iter()
                    .any(|s| l.starts_with(s)) =>
                {
                    t.text_strong
                }
                Some(b'+') => t.proven,
                Some(b'-') => t.warn_text,
                Some(b'@') => t.link,
                _ => t.text_soft,
            };
            let row = |i: usize| {
                let l = lines.get(i)?.clone();
                let says = format!("change: {l}");
                Some(
                    mono(l.clone(), cx)
                        // With its words, so a test can tell that they are shown.
                        .debug_selector(move || says)
                        .h(px(19.))
                        .px(px(20.))
                        .whitespace_nowrap()
                        .when(l.starts_with("diff "), |d| d.bg(t.bg_chrome))
                        .text_color(colour(&l)),
                )
            };
            range.filter_map(row).collect::<Vec<_>>()
        })
        .with_width_from_item(longest)
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .flex_1()
        .min_h_0();
        let says = format!("git diff main...{branch}");
        Some(
            div()
                .debug_selector(|| "change".into())
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(10.))
                .pt(px(16.))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(12.))
                        .px(px(20.))
                        .child(part_head("The change"))
                        .child(mono(says, cx).text_color(t.text_quiet))
                        .child(div().flex_1())
                        .child(self.button(
                            "close-change",
                            "Close",
                            ButtonKind::Outline,
                            true,
                            cx,
                            {
                                |this, _, cx| {
                                    this.page.change = None;
                                    cx.notify();
                                }
                            },
                        )),
                )
                .when(n == 0, |d| {
                    let none = div().px(px(20.)).text_color(t.text_quiet);
                    d.child(none.child("It changes nothing."))
                })
                .child(list)
                .into_any_element(),
        )
    }

    fn button(
        &self,
        id: &'static str,
        label: &'static str,
        kind: ButtonKind,
        can: bool,
        cx: &mut Context<Self>,
        f: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Div {
        let can = can && !self.page.busy;
        // Whether it can be pressed, so a test can tell that it's shown.
        let state = format!("{id} is {}", if can { "on" } else { "off" });
        let mark = spot(|| state.clone());
        let el = div().debug_selector(move || state).relative().flex_none();
        el.children(mark).child(
            div()
                .debug_selector(move || id.into())
                .relative()
                .children(spot(|| id.into()))
                .child(
                    Button::new(id, label)
                        .kind(kind)
                        .disabled(!can)
                        .on_click(cx.listener(move |this, _, w, cx| f(this, w, cx))),
                ),
        )
    }

    /// The page, when one is open.
    pub fn render_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some(id) = self.page.open.clone() else {
            return self.render_away(cx);
        };
        let Some(whole) = self.whole(cx) else {
            return Some(div().child("Reading the feature…").into_any_element());
        };
        if self.is_idea(&id, cx) {
            return self.render_idea(&id, window, cx);
        }
        let Some(f) = whole.feature(&id) else {
            // Its file is gone.
            self.close_page(cx);
            return None;
        };
        let file = self.file_of(&id, cx);
        let (label, tone) = (f.label(), turn_tone(turn(f.stage, f.asks)));
        let head = PanelHead::new(id.to_string(), FEATURE, f.title.clone(), file.clone())
            .pill(label, tone)
            .on_file(cx.listener(|this, _, w, cx| this.page_file(w, cx)))
            .on_source(cx.listener(|this, _, w, cx| this.page_source(w, cx)))
            .source_mark(spot(|| "page-source".into()))
            .file_mark(spot(|| "page-file".into()))
            .on_close(cx.listener(|this, _, w, cx| {
                this.close_page(cx);
                this.focus_view(w, cx);
            }));
        let stage = f.stage;
        let seen = self.page.seen();
        let run = seen.as_ref().and_then(|s| s.run.clone());
        let run = run.filter(|_| stage != Stage::Done);
        let mut parts = self.refused_part(cx);
        let talks = seen.as_ref().is_some_and(|s| s.talk.is_some());
        let agreed = !talks && !matches!(stage, Stage::Idea | Stage::Discussion);
        if self.page.reopening && agreed {
            parts.push(self.reopen_box(&id, stage, cx));
        }
        match (&seen, &run) {
            (Some(seen), Some(run)) if !talks => {
                parts.extend(self.run_parts(seen, run, window, cx));
            }
            _ => parts.extend(self.talk_parts(seen.as_deref(), stage, window, cx)),
        }
        let hold = seen.as_ref().and_then(|s| s.hold.clone());
        if let Some(h) = hold.as_ref().filter(|h| !h.lifted && run.is_none()) {
            let lift = self.button(
                "lift",
                "Lift",
                ButtonKind::Primary,
                true,
                cx,
                |this, _, cx| this.act(Act::Lift, cx),
            );
            parts.push(
                ask_box("The Master holds it", cx)
                    .child(said(&h.why))
                    .child(div().flex().child(lift))
                    .into_any_element(),
            );
        }
        parts.push(self.facts(&id, stage, &whole, hold.as_ref(), cx));
        // While the Master looks at it, its steps are above.
        if let Some(seen) = seen.as_ref().filter(|_| stage == Stage::Ready)
            && run.is_none()
        {
            parts.push(self.build_part(seen.blocked.clone(), cx));
        }
        parts.extend(self.issues_part(&id, cx));
        parts.push(self.article(&id, &file, cx));
        let message = self.may_talk().then(|| self.message(agreed, window, cx));
        Some(self.page_frame(&id, head, parts, message))
    }

    /// Why the last press did nothing.
    fn refused_part(&self, cx: &App) -> Vec<AnyElement> {
        let words = div().debug_selector(|| "page-refused".into());
        let why = self.page.refused.clone().map(|why| {
            let lines = why.lines().map(|l| div().child(l.to_owned()));
            let lines = lines.collect::<Vec<_>>();
            words.text_color(theme(cx).warn).children(lines)
        });
        why.map(IntoElement::into_any_element).into_iter().collect()
    }

    /// A page: its head, what scrolls under it, and what stays at the bottom.
    fn page_frame(
        &self,
        id: &Id,
        head: PanelHead,
        parts: Vec<AnyElement>,
        bottom: Option<AnyElement>,
    ) -> AnyElement {
        let id = id.clone();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(14.))
            .line_height(relative(1.5))
            .relative()
            .children(spot(|| format!("page-{id}")))
            .debug_selector(move || format!("page-{id}"))
            .child(head)
            .child(
                div()
                    .id("page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .pb(px(26.))
                    .children(parts),
            )
            .children(bottom)
            .into_any_element()
    }

    /// What the run needs from the owner, then what it does or what was found.
    fn run_parts(
        &mut self,
        seen: &Seen,
        run: &Run,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        match &run.state {
            State::Asks(q) => vec![self.asks(q, window, cx)],
            State::Working | State::Paused { .. } if seen.live => vec![self.steps(seen, run, cx)],
            State::Working | State::Paused { .. } => vec![self.go_on(
                "It broke off",
                "Its worker is gone, as after a restart of the Mac. It goes on from where it was.",
                cx,
            )],
            State::Broke { why } => vec![self.go_on("It broke off", why, cx)],
            State::TimeUp => vec![self.go_on(
                "Its time ran out",
                "Going on gives it the same time again.",
                cx,
            )],
            State::Refused { why } => vec![self.go_on(
                "It changes what you agreed",
                &format!("{why}\nGoing on lets the Builder put it right."),
                cx,
            )],
            State::Stopped => vec![self.go_on(
                "You stopped this work",
                &format!("What was done is kept on the branch {}.", run.branch()),
                cx,
            )],
            State::Failed => {
                let field = self.field("What should be different?", window, cx);
                let back = self.send_back_button(cx);
                let mut out = vec![
                    ask_box("It failed its checks twice", cx)
                        .child(said(
                            "Say what should be different, and the Builder goes on from there.",
                        ))
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap(px(10.))
                                .child(field)
                                .child(back),
                        )
                        .into_any_element(),
                ];
                let last = run.tries.len();
                out.extend(run.tries.iter().enumerate().map(|(i, t)| {
                    let when = if i + 1 == last {
                        "the last time"
                    } else {
                        "the first time"
                    };
                    let name = format!("What the Validator found {when}");
                    self.found(name, &format!("try-{}", i + 1), t, None, cx)
                }));
                out
            }
            State::Waiting => self.accept_parts(seen, run, window, cx),
            State::Held { .. } | State::Merged { .. } => vec![],
        }
    }

    /// The button that starts this feature, with why it can't be pressed beside it (PAGE-7).
    fn build_part(&self, blocked: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        let build = self.button(
            "build",
            "Build",
            ButtonKind::Primary,
            blocked.is_none(),
            cx,
            |this, _, cx| this.act(Act::Build, cx),
        );
        let why = blocked.map(|why| {
            let says = format!("no build: {why}");
            div()
                .debug_selector(move || says)
                .flex_1()
                .min_w_0()
                .text_color(theme(cx).text_aside)
                .child(why)
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .child(build)
            .children(why)
            .into_any_element()
    }

    /// Why it stopped, with the button that lets it go on (PAGE-5).
    fn go_on(&self, title: &'static str, why: &str, cx: &mut Context<Self>) -> AnyElement {
        let go = self.button(
            "go-on",
            "Go on",
            ButtonKind::Primary,
            true,
            cx,
            |this, _, cx| this.act(Act::GoOn, cx),
        );
        ask_box(title, cx)
            .child(said(why))
            .child(div().flex().child(go))
            .into_any_element()
    }

    fn send_back_button(&self, cx: &mut Context<Self>) -> Div {
        let said = !self.page.typed(cx).trim().is_empty();
        let f = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            this.act(Act::SendBack(this.page.typed(cx)), cx)
        };
        self.button("send-back", "Send back", ButtonKind::Outline, said, cx, f)
    }

    /// The Builder's question, what it suggests, and room for any other answer (PAGE-3).
    fn asks(&mut self, q: &Question, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let suggests = q.suggestion.trim().to_owned();
        let field = self.field("Your answer", window, cx);
        let own = self.page.own_words || suggests.is_empty();
        let can = !own || !self.page.typed(cx).trim().is_empty();
        let answer = suggests.clone();
        let button = self.button("answer", "Answer", ButtonKind::Primary, can, cx, {
            move |this, _, cx| {
                let own = this.page.own_words || answer.is_empty();
                let words = if own {
                    this.page.typed(cx)
                } else {
                    answer.clone()
                };
                this.act(Act::Answer(words), cx)
            }
        });
        let pick = |own: bool| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, w, cx| {
                this.page.own_words = own;
                match &this.page.words {
                    Some(f) if own => f.input.update(cx, |i, cx| i.focus(w, cx)),
                    _ => this.focus.focus(w, cx),
                }
                cx.notify();
            })
        };
        let first = first_sentence(&suggests).to_owned();
        let choices = (!suggests.is_empty()).then(|| {
            [
                Choice::new("take-suggestion", first, !own)
                    .note("What the Builder would do")
                    .on_click(pick(false)),
                Choice::new("own-answer", "Something else", own)
                    .note("In your own words")
                    .on_click(pick(true)),
            ]
        });
        let shown = format!("suggests: {suggests}");
        let recommends = (!suggests.is_empty())
            .then(|| recommendation(suggests, cx).debug_selector(move || shown));
        let question = q.question.clone();
        let shown = format!("asks: {question}");
        let about = (!q.spec.is_empty()).then(|| {
            div().text_color(t.text_aside).child(format!(
                "It's about {}. Your answer is written there.",
                q.spec
            ))
        });
        ask_box(question, cx)
            .debug_selector(move || shown)
            .children(about)
            .children(choices.into_iter().flatten())
            .child(field)
            .children(recommends)
            .child(div().flex().child(button))
            .into_any_element()
    }

    /// What an agent has done, what it does now and what comes after, with its time and the button
    /// that stops it (PAGE-2).
    fn steps(&self, seen: &Seen, run: &Run, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let (who, job, next) = match run.phase {
            Phase::Master => ("Master", "master", "The Builder starts, if nothing clashes"),
            Phase::Build => ("Builder", "builder", "Hand over to the Validator"),
            Phase::Check | Phase::Accept => ("Validator", "validator", "You accept it"),
            Phase::Shape => ("Shaper", "shaper", "You agree it, or say more"),
        };
        let (now, done) = match seen.steps.split_last() {
            _ if matches!(run.state, State::Paused { .. }) => {
                (Doing::new(run, true).is, &seen.steps[..])
            }
            Some((now, done)) => (now.clone(), done),
            None => ("Starting".into(), &[][..]),
        };
        let hidden = match done.len() {
            n if self.page.all_steps || n <= STEPS => 0,
            n => n - STEPS,
        };
        let row = |word: &'static str, went, what: String| {
            let says = format!("{word}: {what}");
            let what = div().debug_selector(move || says).child(what);
            outcome(word, went, STEP_W, what, cx)
        };
        let done = done.iter().skip(hidden);
        let done: Vec<Div> = done.map(|s| row("Done", Went::Good, s.clone())).collect();
        let (now, next) = (
            row("Now", Went::Now, now),
            row("Next", Went::Later, next.into()),
        );
        let earlier = (hidden > 0).then(|| {
            Button::new("all-steps", format!("… {hidden} earlier"))
                .ghost()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.page.all_steps = true;
                    cx.notify();
                }))
        });
        let limit = self
            .project(cx)
            .map(|p| plumb_run::agent::agent(&p.ws, job));
        let limit = limit.map_or_else(String::new, |a| {
            format!(" of the {} limit", plumb_run::crew::time(a.seconds))
        });
        let time = format!("{}{limit}", seen.time);
        let says = format!("time: {time}");
        let stop = self.button("stop", "Stop this work", ButtonKind::Outline, true, cx, {
            |this, _, cx| this.act(Act::Stop, cx)
        });
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(6.))
            .child(part_head(format!("What the {who} is doing")))
            .children(earlier.map(|b| div().flex().child(b)))
            .children(done)
            .child(now)
            .child(next)
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .debug_selector(move || says)
                            .flex_1()
                            .text_color(t.text_aside)
                            .child(time),
                    )
                    .child(stop),
            )
            .into_any_element()
    }

    /// The result to accept or send back, with each spec's proof (PAGE-4).
    fn accept_parts(
        &mut self,
        seen: &Seen,
        run: &Run,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let t = theme(cx).clone();
        let field = self.field("What should be different?", window, cx);
        let mut advice = Vec::new();
        let mut top = None;
        let none = vec![];
        let results = match &seen.proven {
            Some(Ok(p)) => {
                let hand = self.page.hand().len();
                advice.push("accept. Every check passed.".to_owned());
                if hand > 0 {
                    advice.push("What only you can check is below: tick it once you have.".into());
                }
                if p.since > 0 {
                    let s = if p.since == 1 { "" } else { "s" };
                    advice.push(format!(
                        "main has {} newer commit{s} than it was checked with.",
                        p.since
                    ));
                }
                let mut all = p.specs.iter().flat_map(|(_, r)| &r.proofs);
                top = all.find_map(|p| p.picture.clone());
                run.tries.last().unwrap_or(&none)
            }
            _ => &none,
        };
        let wrong = match &seen.proven {
            Some(Err(e)) => Some(said(e).text_color(t.warn)),
            _ => None,
        };
        let advice = (!advice.is_empty()).then(|| recommendation(advice.join(" "), cx));
        let me = cx.entity().downgrade();
        let ticks: Vec<Check> = self
            .page
            .hand()
            .into_iter()
            .map(|(spec, p)| {
                let on = self.page.is_ticked(spec, p);
                let what = self.spec_says(spec, cx);
                let key = (spec.to_owned(), p.check.clone());
                let (me, at) = (me.clone(), run.checked.clone());
                let name = format!("{spec}: {}", what.0);
                Check::new(format!("tick-{spec}-{}", p.check), name, on)
                    .note(format!("{}{}", what.1, p.check))
                    .on_click(move |_, _, cx| {
                        let _ = me.update(cx, |this, cx| {
                            let ticked = &mut this.page.ticked;
                            if ticked.0 != at {
                                *ticked = (at.clone(), BTreeSet::new());
                            }
                            if !ticked.1.remove(&key) {
                                ticked.1.insert(key.clone());
                            }
                            cx.notify();
                        });
                    })
            })
            .collect();
        let accept = self.button(
            "accept",
            "Accept",
            ButtonKind::Primary,
            self.page.may_accept(),
            cx,
            |this, _, cx| this.act(Act::Accept, cx),
        );
        let change = self.button(
            "see-change",
            "See the change",
            ButtonKind::Outline,
            true,
            cx,
            |this, _, cx| this.show_change(cx),
        );
        let back = self.send_back_button(cx);
        let mut out = Vec::new();
        out.extend(top.clone().map(picture));
        out.push(
            ask_box("Does the result match what you wanted?", cx)
                .children(advice)
                .children(wrong)
                .children(ticks)
                .child(div().flex().gap(px(10.)).child(accept).child(change))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(10.))
                        .child(field)
                        .child(back),
                )
                .into_any_element(),
        );
        if !results.is_empty() {
            let name = "What the Validator found".to_owned();
            out.push(self.found(name, "found", results, top.as_ref(), cx));
        }
        out
    }

    /// A spec's text and its `Done when`, as agreed.
    fn spec_says(&self, id: &str, cx: &App) -> (String, String) {
        let node = self.project(cx).and_then(|p| p.ws.graph().node(id));
        let Some(s) = node.and_then(crate::present::what) else {
            return Default::default();
        };
        let done = s.done_when.as_ref();
        let done = done.map_or_else(String::new, |d| {
            // A dot follows: what it's checked by.
            format!("Done when {} · ", d.trim_end_matches('.'))
        });
        (s.text.clone(), done)
    }

    /// Each spec with its result, what the Validator said and the proof. `above` is the picture
    /// that shows already.
    fn found(
        &self,
        name: String,
        of: &str,
        all: &[Checked],
        above: Option<&PathBuf>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx).clone();
        let rows = all.iter().map(|r| {
            let (word, went) = match r.outcome() {
                Outcome::Passed => ("Passed", Went::Good),
                Outcome::Failed | Outcome::NotFound => ("Failed", Went::Bad),
                Outcome::Person => ("You check", Went::Now),
            };
            let says = format!("{of}: {} {word}", r.spec);
            let judged = r.judged.as_ref().map(|(ok, why)| {
                let shown = format!("{of}: {why}");
                let but = if *ok {
                    ""
                } else {
                    "The checks don't prove it: "
                };
                div()
                    .debug_selector(move || shown)
                    .child(format!("{but}{why}"))
            });
            let proofs = r.proofs.iter().map(|p| {
                let shown = format!("{of}: {}: {}", p.check, p.outcome.as_str());
                let is_above = above.is_some() && p.picture.as_ref() == above;
                let shows = match (&p.picture, p.outcome) {
                    (Some(_), _) if is_above => Some("The picture above.".to_owned()),
                    (Some(_), _) | (_, Outcome::Person) => None,
                    _ => Some(p.shows.clone()),
                };
                let below = p.picture.clone().filter(|_| !is_above);
                div()
                    .flex()
                    .flex_col()
                    .text_size(px(13.))
                    .text_color(t.text_aside)
                    .child(div().debug_selector(move || shown).child(format!(
                        "{}: {}",
                        p.check,
                        p.outcome.as_str()
                    )))
                    .children(shows.filter(|s| !s.is_empty()).map(|s| {
                        let shown = format!("{of}: shows {s}");
                        let lines = s.lines().map(|l| div().child(l.to_owned()));
                        div()
                            .debug_selector(move || shown)
                            .font_family(t.mono_font.clone())
                            .text_size(px(12.))
                            .text_color(t.text_quiet)
                            .children(lines.collect::<Vec<_>>())
                    }))
                    .children(below.map(picture))
            });
            let what = div()
                .debug_selector(move || says)
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    mono(r.spec.clone(), cx)
                        .text_size(px(12.))
                        .text_color(t.text_quiet),
                )
                .children(judged)
                .children(proofs);
            outcome(word, went, RESULT_W, what, cx)
        });
        let of = of.to_owned();
        div()
            .debug_selector(move || of)
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(8.))
            .child(part_head(name))
            .children(rows)
            .into_any_element()
    }

    /// Who has it, what it needs and unlocks, and what the Master says.
    fn facts(
        &self,
        id: &Id,
        stage: Stage,
        whole: &Whole,
        hold: Option<&Hold>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx).clone();
        let designs = self
            .project(cx)
            .map(|p| crate::present::designs_of(p.ws.graph(), id))
            .unwrap_or_default();
        let list = |of: &'static str, ids: Vec<Id>, cx: &mut Context<Self>| {
            if ids.is_empty() {
                let says = format!("{of}: nothing");
                return div().debug_selector(move || says).child("Nothing");
            }
            div().children(ids.into_iter().map(|id| {
                let f = whole.feature(&id);
                let stage = f.map_or("", |f| f.stage.as_str());
                let name = format!("{of}-{id}");
                let says = format!("{name}: {stage}");
                let shown = id.to_string();
                div()
                    .debug_selector(move || says)
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .child(
                        mono(shown, cx)
                            .id(ElementId::Name(name.clone().into()))
                            .debug_selector(move || name)
                            .text_size(px(13.))
                            .text_color(t.link)
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .on_click(
                                cx.listener(move |this, _, w, cx| this.open_page(&id, w, cx)),
                            ),
                    )
                    .child(div().text_color(t.text_soft).child(stage))
            }))
        };
        let needs = list("needs", whole.needs(id).cloned().collect(), cx);
        let unlocks = list("unlocks", whole.unlocks(id).cloned().collect(), cx);
        let card = self.board.card(id);
        let first: Vec<&str> = whole
            .needs(id)
            .filter(|n| whole.feature(n).is_some_and(|f| f.stage != Stage::Done))
            .map(|n| &**n)
            .collect();
        let master = master_says(stage, card, hold, &first);
        let says = format!("master: {master}");
        let agent = match stage {
            Stage::Decided => "Held by Master",
            // The Validator is done with it. What comes next is the Builder's.
            Stage::Checking if self.page.run().is_some_and(|r| r.state == State::Failed) => {
                "Builder"
            }
            Stage::Done => "Nobody. It's merged.",
            s => who(s),
        };
        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(8.))
            .child(fact(
                "Agent",
                div()
                    .debug_selector(move || format!("agent: {agent}"))
                    .child(agent),
                cx,
            ))
            .child(fact("Needs first", needs, cx))
            .child(fact("Unlocks", unlocks, cx))
            .child(fact(
                "Master says",
                div().debug_selector(move || says).child(master),
                cx,
            ))
            .when(!designs.is_empty(), |d| {
                let links = designs.into_iter().map(|(name, file)| {
                    let id = format!("design-{name}");
                    let mark = id.clone();
                    mono(name, cx)
                        .id(ElementId::Name(id.clone().into()))
                        .debug_selector(move || id)
                        .relative()
                        .children(spot(|| mark))
                        .text_size(px(13.))
                        .text_color(t.link)
                        .cursor_pointer()
                        .hover(|s| s.underline())
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.open(&file, Goto::Top, w, cx)),
                        )
                });
                let links = div().flex().flex_col().items_start().children(links);
                d.child(fact("Designs", links, cx))
            })
            .when(self.session().is_some(), |d| {
                let open = self.button(
                    "open-session",
                    "Open session in terminal",
                    ButtonKind::Outline,
                    true,
                    cx,
                    |this, w, cx| this.open_session(w, cx),
                );
                d.child(fact("Session", div().flex().child(open), cx))
            })
            .into_any_element()
    }

    /// The issues of the feature's file, and those that name it or one of its specs. Each opens
    /// its place (DESK-6). None when there are none.
    fn issues_part(&self, id: &Id, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx).clone();
        let g = self.project(cx)?.ws.graph();
        let ours = |i: &plumb_core::Issue| !i.ignored && crate::present::is_about(g, i, id);
        let all = g.issues.iter().enumerate().filter(|(_, i)| ours(i));
        let rows = all.map(|(ix, i)| {
            let place = format!("{}:{}", i.file, i.pos.line);
            let name = format!("page-issue {place}");
            let mark = name.clone();
            div()
                .id(("page-issue", ix))
                .debug_selector(move || name)
                .relative()
                .children(spot(|| mark))
                .flex()
                .gap(px(8.))
                .cursor_pointer()
                .hover(|s| s.text_color(t.text_strong))
                .child(div().flex_none().text_color(t.warn).child("⚠"))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(i.message.clone())
                        .child(mono(place, cx).text_color(t.text_quiet)),
                )
                .on_click(cx.listener(move |this, _, w, cx| this.open_issue(ix, w, cx)))
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| {
            div()
                .debug_selector(|| "page-issues".into())
                .flex()
                .flex_none()
                .flex_col()
                .gap(px(8.))
                .child(part_head("Issues"))
                .children(rows)
                .into_any_element()
        })
    }

    /// The feature's file to read: its purpose, its goal and its specs as written (PAGE-1).
    fn article(&mut self, id: &Id, file: &str, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some((goals, doc)) = self.page_doc(id, file, cx) else {
            return div().into_any_element();
        };
        let (why, rest) = split(&doc);
        let heading = |text: String| {
            div()
                .mt(px(8.))
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_strong)
                .child(text)
        };
        let mut out: Vec<AnyElement> = Vec::new();
        if !why.is_empty() {
            out.push(heading("Purpose".into()).into_any_element());
            out.extend(why.iter().map(|b| self.page_block(*b, &doc, file, cx)));
        }
        if !goals.is_empty() {
            out.push(heading("Goal".into()).into_any_element());
            let links = goals.into_iter().map(|g| {
                let name = format!("goal-{g}");
                let says = name.clone();
                plumb_ui::dotted_link(g.to_string(), cx)
                    .id(ElementId::Name(name.into()))
                    .debug_selector(move || says)
                    .text_size(px(13.))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_node(&g, w, cx)))
            });
            let links = links.collect::<Vec<_>>();
            out.push(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(14.))
                    .children(links)
                    .into_any_element(),
            );
        }
        for (i, b) in rest.iter().enumerate() {
            let Some(block) = doc.blocks.get(*b) else {
                continue;
            };
            if let BlockKind::Heading(_) = block.kind {
                out.push(heading(block.text.clone()).into_any_element());
                continue;
            }
            out.push(self.page_block(*b, &doc, file, cx));
            // What a spec leaves out is said under its last line.
            let inside = |b: &usize| {
                let kind = doc.blocks.get(*b).map(|b| &b.kind);
                matches!(kind, Some(BlockKind::Item { depth }) if *depth > 1)
            };
            if rest.get(i + 1).is_some_and(inside) {
                continue;
            }
            let spec = rest.iter().take(i + 1).rev().find(|b| !inside(b));
            let spec = spec.and_then(|b| doc.blocks.get(*b)?.defines.clone());
            out.extend(
                self.left_out(spec, cx)
                    .into_iter()
                    .map(|says| field_line(says, cx).into_any_element()),
            );
        }
        div()
            .debug_selector(|| "page-text".into())
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(8.))
            .pt(px(14.))
            .border_t_1()
            .border_color(t.border)
            .font_family(t.prose_font.clone())
            .text_size(px(15.))
            .line_height(relative(1.5))
            .children(out)
            .into_any_element()
    }

    /// The fields that tell when a spec is done and how that is checked, where it has none.
    fn left_out(&self, spec: Option<Id>, cx: &App) -> Vec<String> {
        let node = spec.and_then(|id| self.project(cx)?.ws.graph().node(&id));
        let Some(s) = node.and_then(crate::present::what).filter(|s| !s.retired) else {
            return vec![];
        };
        let none = [
            (s.done_when.is_none(), "Done when: nobody has said yet."),
            (s.checks.is_empty(), "Checked by: nobody has said yet."),
        ];
        let none = none.into_iter().filter(|(is, _)| *is);
        none.map(|(_, says)| says.to_owned()).collect()
    }

    /// The feature's goals, and its file as blocks.
    fn page_doc(&mut self, id: &Id, file: &str, cx: &App) -> Option<(Vec<Id>, Rc<Doc>)> {
        let p = self.project.as_ref()?.read(cx);
        let NodeData::Feature(f) = &p.ws.graph().node(id)?.data else {
            return None;
        };
        let goals = f.goals.clone();
        if let Some((at, doc)) = &self.page.doc
            && *at == p.generation
        {
            return Some((goals, doc.clone()));
        }
        let doc = Rc::new(p.ws.render(file)?);
        self.page.doc = Some((p.generation, doc.clone()));
        Some((goals, doc))
    }

    fn page_block(
        &self,
        at: usize,
        doc: &Rc<Doc>,
        file: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx).clone();
        let Some(b) = doc.blocks.get(at) else {
            return div().into_any_element();
        };
        let says = b.text.clone();
        let text = |size: f32, colour: Hsla, cx: &mut Context<Self>| {
            let base = TextBase::prose(cx).size(size).color(colour);
            page_text(at, b, doc, base, cx)
        };
        let el = match &b.kind {
            BlockKind::Item { depth: 1 } if b.defines.is_some() => {
                div().child(text(16., t.text, cx))
            }
            BlockKind::Item { depth } if *depth > 1 => div()
                .pl(px(20. * (*depth as f32 - 1.)))
                .mt(px(-4.))
                .child(text(15., t.text_aside, cx)),
            BlockKind::Item { .. } => div()
                .flex()
                .gap(px(8.))
                .child(div().flex_none().text_color(t.text_quiet).child("•"))
                .child(div().flex_1().min_w_0().child(text(16., t.text_prose, cx))),
            BlockKind::Para => div().child(text(16., t.text_prose, cx)),
            _ => div().child(self.block_el(file, at, b, doc, None, cx)),
        };
        // With its words, so a test can tell that they are shown.
        el.debug_selector(move || format!("reads: {says}"))
            .into_any_element()
    }
}

fn said(text: &str) -> Div {
    let lines = text.lines().map(|l| div().child(l.to_owned()));
    let says = format!("says: {text}");
    div()
        .debug_selector(move || says)
        .children(lines.collect::<Vec<_>>())
}

fn recommendation(text: String, cx: &App) -> Div {
    let label = "Recommendation:";
    let spans = vec![plumb_ui::Span {
        range: 0..label.len(),
        bold: true,
        ..Default::default()
    }];
    let t = theme(cx);
    let mut base = TextBase::ui(cx).size(13.);
    base.line_height = 1.5;
    let rich = RichText::new("recommendation", format!("{label} {text}"), spans, base);
    div().child(rich.colors(vec![(0..label.len(), t.link)]))
}

fn field_line(says: String, cx: &App) -> Div {
    let shown = format!("reads: {says}");
    div()
        .debug_selector(move || shown)
        .pl(px(20.))
        .mt(px(-4.))
        .text_size(px(15.))
        .text_color(theme(cx).text_quiet)
        .child(says)
}

/// A picture that a check took, on the design's light ground. A click opens it at its full size.
fn picture(path: PathBuf) -> AnyElement {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = format!("picture-{name}");
    let file = path.clone();
    div()
        .id(ElementId::Name(name.clone().into()))
        .debug_selector(move || name)
        .flex_none()
        .w_full()
        .p(px(20.))
        .flex()
        .justify_center()
        .rounded(px(4.))
        .bg(plumb_ui::theme::c(plumb_ui::tokens::color::PICTURE))
        .cursor_pointer()
        .tooltip(plumb_ui::tip("Open the picture"))
        .on_click(move |_, _, cx| cx.open_with_system(&file))
        .child(
            img(path)
                .w_full()
                .h(px(PICTURE_H))
                .object_fit(ObjectFit::Contain),
        )
        .into_any_element()
}

/// One block's words, where a link to a feature opens its page and any other opens its file.
fn page_text(
    at: usize,
    b: &Block,
    doc: &Rc<Doc>,
    base: TextBase,
    cx: &mut Context<Plumb>,
) -> RichText {
    let mut spans = crate::read::ui_spans(b, doc, 0..b.text.len());
    // A spec's ID reads as the start of its sentence.
    for s in spans.iter_mut().filter(|s| s.look == Look::Id) {
        (s.look, s.bold) = (Look::Plain, false);
    }
    let (me, doc) = (cx.entity().downgrade(), doc.clone());
    RichText::new(("page-text", at), b.text.clone(), spans, base).on_click(move |link, w, cx| {
        let Some(l) = doc.links.get(link).map(|l| l.to.clone()) else {
            return;
        };
        let _ = me.update(cx, |this, cx| match &l {
            LinkTo::Node { id, .. } if this.is_feature(id, cx) => this.open_page(id, w, cx),
            _ => this.go_to(&l, w, cx),
        });
    })
}

/// The blocks that say why the feature exists, and the ones after them. The frontmatter and the
/// title are in the page's head already.
fn split(doc: &Doc) -> (Vec<usize>, Vec<usize>) {
    let (mut why, mut rest) = (vec![], vec![]);
    // What is above the first heading, and what is under "Purpose".
    let mut is_why = true;
    for (i, b) in doc.blocks.iter().enumerate() {
        match b.kind {
            BlockKind::Meta | BlockKind::Heading(1) => continue,
            BlockKind::Heading(2) => {
                is_why = b.text.trim() == "Purpose";
                if is_why {
                    continue;
                }
            }
            _ => {}
        }
        if is_why { &mut why } else { &mut rest }.push(i);
    }
    (why, rest)
}

/// "No. The carrier never calls." starts with "No."
fn first_sentence(text: &str) -> &str {
    let end = text.match_indices(['.', '!', '?', '\n']).find(|(i, s)| {
        let after = text.get(i + s.len()..).unwrap_or("");
        after.is_empty() || after.starts_with(char::is_whitespace) || *s == "\n"
    });
    end.and_then(|(i, s)| text.get(..i + s.len()))
        .map_or(text, str::trim)
}

fn master_says(stage: Stage, card: Option<&Card>, hold: Option<&Hold>, first: &[&str]) -> String {
    let waits = card.map_or("", |c| c.says.trim_end_matches('.'));
    match (stage, hold) {
        (Stage::Decided, Some(h)) if !h.lifted => format!("Hold. {}", h.why),
        (Stage::Decided, _) => format!("Hold. {waits}."),
        (Stage::Idea | Stage::Discussion, _) if first.is_empty() => {
            "Not decided yet. Nothing else is in its way.".into()
        }
        (Stage::Idea | Stage::Discussion, _) => {
            format!("Not decided yet. {} must be done first.", first.join(", "))
        }
        (Stage::Done, _) => "Nothing more. It's done.".into(),
        (_, Some(_)) => "Allowed to run. You lifted its hold.".into(),
        _ => "Allowed to run. Everything it needs is done.".into(),
    }
}

#[cfg(test)]
pub(crate) mod tests;
