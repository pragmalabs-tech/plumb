//! The desk (DESK-1..5): the bar over every screen, and what its controls do. An idea goes in
//! there, it says how many things need the owner, and it pauses the agents. What changed while the
//! owner was away opens beside Board and Project, as `design/factory/since-you-left.png` has it.
//!
//! While Plumb is open this also starts the next ready feature, when the owner turned that on.

use std::collections::BTreeSet;
use std::sync::Arc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::model::Id;
use plumb_run::desk::{self, Desk};
use plumb_run::left::{Left, News, Part};
use plumb_run::store::now;
use plumb_run::{Started, Store};
use plumb_ui::{
    Button, ButtonKind, MenuItem, dotted_link, mono, theme, title_bar, title_bar_control,
};

use crate::app::{Plumb, View};
use crate::menus::Cmd;
use crate::page::plumb;
use crate::spot::spot;

/// In a window narrower than this the button beside the idea field stays away. Enter does the same.
const ROOMY: f32 = 1160.;

#[derive(Default)]
pub struct DeskState {
    idea: Option<(Entity<InputState>, Subscription)>,
    /// The two switches of this repo, as last read.
    pub is: Desk,
    /// Everything that needs the owner, what blocks the most first.
    pub needs: Vec<Id>,
    /// A press is being done. Another waits for it.
    busy: bool,
    /// What was started by itself already, with the files as they were. What ends at once isn't
    /// started over and over.
    tried: BTreeSet<(String, u64)>,
    pub away: Away,
}

/// What changed since Plumb was last in front (DESK-5).
pub struct Away {
    /// The window is behind another one, or just came back and hasn't looked yet.
    gone: bool,
    /// The board as it was when the window was last in front.
    left: Option<Left>,
    /// When that was and what changed since. None when nothing did.
    pub news: Option<(u64, Vec<News>)>,
    /// The page with it shows.
    pub open: bool,
    /// The store's record was read.
    read: bool,
    /// Plumb is in front.
    front: bool,
}

impl Default for Away {
    fn default() -> Self {
        Away {
            // Opening a repo is coming back to it.
            gone: true,
            left: None,
            news: None,
            open: false,
            read: false,
            front: true,
        }
    }
}

/// Waits for a worker in the background, so it's seen as gone when it ends.
pub fn let_go(s: Started) {
    let mut worker = s.worker;
    std::thread::spawn(move || worker.wait());
}

impl Plumb {
    // ---- an idea (DESK-1) ----

    /// The field in the top bar, made when it's first drawn.
    fn idea_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some((i, _)) = &self.desk.idea {
            return i.clone();
        }
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Put an idea in. One line is enough.")
        });
        let sub = cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, w, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.add_idea(w, cx);
            }
        });
        self.desk.idea = Some((input.clone(), sub));
        input
    }

    /// ⌘N, from anywhere.
    pub fn new_idea(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_some() {
            let input = self.idea_field(window, cx);
            input.update(cx, |i, cx| i.focus(window, cx));
            cx.notify();
        }
    }

    /// Writes the idea's file, and nothing else: no agent is told, and nothing is committed.
    fn add_idea(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(project), Some((input, _))) = (self.project.clone(), &self.desk.idea) else {
            return;
        };
        let input = input.clone();
        let words = input.read(cx).value().trim().to_owned();
        if words.is_empty() {
            return;
        }
        let saved = project.update(cx, |p, cx| {
            let today = desk::clock(now(), "%Y-%m-%d").ok_or("what day it is isn't known")?;
            let dir = format!("{}/ideas", p.ws.config().root);
            std::fs::create_dir_all(p.abs(&dir)).map_err(|e| format!("{dir}: {e}"))?;
            let id = p.ws.next_id("IDEA").ok_or("no ID is free")?;
            let (name, text) = plumb_core::patch::new_idea(&id, &today, &words);
            let path = format!("{dir}/{name}");
            if p.abs(&path).exists() {
                return Err(format!("{path} already exists; Plumb didn't change it."));
            }
            p.save(&path, text, cx).map(|()| id)
        });
        self.notice = Some(match saved {
            Ok(id) => {
                input.update(cx, |i, cx| i.set_value("", window, cx));
                self.focus_view(window, cx);
                format!("{id} is saved")
            }
            // The words stay where they are.
            Err(e) => e,
        });
        cx.notify();
    }

    // ---- what needs the owner (DESK-2) ----

    /// Opens what blocks the most. When that is open already, the one after it.
    pub fn next_need(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = &self.desk.needs;
        let open = self.page.open.as_ref().filter(|_| self.beside());
        let at = all.iter().position(|id| Some(id) == open);
        let next = at.map_or(0, |i| (i + 1) % all.len());
        if let Some(id) = all.get(next).cloned() {
            self.open_page(&id, window, cx);
        }
    }

    /// Whether the view has pages beside it.
    pub fn beside(&self) -> bool {
        matches!(self.view, View::Project | View::Board)
    }

    // ---- what starts and what rests (DESK-3, DESK-4) ----

    /// Does one thing with the repo's runs in the background, and says why when it's refused.
    fn with_runs(
        &mut self,
        f: impl FnOnce(&Store) -> Result<(), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.board.store().filter(|_| !self.desk.busy) else {
            return;
        };
        self.desk.busy = true;
        let repo = store.repo.clone();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { f(&store) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.board.store().is_none_or(|s| s.repo != repo) {
                    return;
                }
                this.desk.busy = false;
                this.notice = done.err();
                this.watch_board(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn pause(&mut self, at_once: bool, cx: &mut Context<Self>) {
        self.with_runs(move |s| desk::pause(s, at_once), cx);
    }

    fn resume(&mut self, cx: &mut Context<Self>) {
        self.desk.tried.clear();
        self.with_runs(
            |s| {
                let on = desk::resume(s, &plumb(s)?)?;
                on.into_iter().for_each(let_go);
                Ok(())
            },
            cx,
        );
    }

    pub fn start_by_itself(&mut self, on: bool, cx: &mut Context<Self>) {
        self.desk.tried.clear();
        self.with_runs(move |s| desk::start_by_itself(s, on), cx);
    }

    /// Called with each look at the runs. `due` is what `plumb-run` says may start now.
    fn start_due(&mut self, due: Option<String>, cx: &mut Context<Self>) {
        let files = self.project(cx).map_or(0, |p| p.generation);
        if let Some(due) = due.filter(|_| !self.desk.busy)
            && self.desk.tried.insert((due, files))
        {
            self.with_runs(|s| plumb_run::start(s, None, &plumb(s)?).map(let_go), cx);
        }
    }

    // ---- away (DESK-5) ----

    /// The window came to the front, or went behind another.
    pub fn front_changed(&mut self, front: bool, cx: &mut Context<Self>) {
        // A picture shows the same whatever else is in front on that Mac.
        if cfg!(feature = "shot") && std::env::var_os("PLUMB_STILL").is_some() {
            return;
        }
        let away = &mut self.desk.away;
        if std::mem::replace(&mut away.front, front) == front {
            return;
        }
        if front {
            away.gone = true;
            self.watch_board(cx);
        } else {
            self.leave();
        }
    }

    /// Keeps the board as the owner sees it now, with the time.
    pub fn leave(&mut self) {
        let away = &mut self.desk.away;
        if away.gone {
            // They were gone already, or never saw it.
            return;
        }
        away.gone = true;
        if let (Some(store), Some((_, columns))) = (self.board.store(), self.board.known()) {
            let left = Left::new(columns);
            let _ = store.save_left(&left);
            away.left = Some(left);
        }
    }

    /// Called with each look at the board.
    pub fn desk_seen(&mut self, seen: Seen, cx: &mut Context<Self>) {
        let Seen { is, needs, due } = seen;
        if (&self.desk.is, &self.desk.needs) != (&is, &needs) {
            (self.desk.is, self.desk.needs) = (is, needs);
            cx.notify();
        }
        self.start_due(due, cx);

        let (Some(store), Some((_, columns))) = (self.board.store(), self.board.known()) else {
            return;
        };
        let away = &mut self.desk.away;
        if !std::mem::replace(&mut away.read, true) {
            away.left = store.left();
        }
        if !away.front {
            return;
        }
        let seen = Left::new(columns);
        if std::mem::take(&mut away.gone) {
            let news = away.left.as_ref().map(|l| (l.at, l.since(columns)));
            away.news = news.filter(|(_, n)| !n.is_empty());
            // It never takes the place of a page that is open: there can be words in it.
            away.open = away.news.is_some();
            cx.notify();
        }
        // What the owner sees now is what they saw last, also if Plumb never gets to say goodbye.
        if away.left.as_ref().is_none_or(|l| !l.is_same(&seen)) {
            let _ = store.save_left(&seen);
            away.left = Some(seen);
        }
    }

    /// The page with what changed, where a feature's page would be.
    pub fn render_away(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx).clone();
        let away = &self.desk.away;
        let (at, news) = away.news.as_ref().filter(|_| away.open)?;
        let title = format!("Since {}", when(*at));
        let shown = title.clone();
        let parts = [
            (Part::Finished, "Finished"),
            (Part::Moving, "Moving"),
            (Part::Waits, "Stopped, waiting for you"),
            (Part::Held, "On hold"),
        ];
        let parts = parts.into_iter().filter_map(|(part, name)| {
            let lines: Vec<Div> = news
                .iter()
                .filter(|n| n.part == part)
                .map(|n| {
                    let id: Id = n.id.as_str().into();
                    let says = format!("since: {} {}", n.id, n.says);
                    let row = format!("since-{}", n.id);
                    let mark = row.clone();
                    let line = div()
                        .id(ElementId::Name(row.clone().into()))
                        .debug_selector(move || row)
                        .relative()
                        .children(spot(|| mark))
                        .flex()
                        .items_baseline()
                        .gap(px(6.))
                        .cursor_pointer()
                        .hover(|s| s.text_color(t.text_strong))
                        .child(dotted_link(n.id.clone(), cx).flex_none().text_size(px(12.)))
                        .child(div().flex_1().min_w_0().child(n.says.clone()))
                        .on_click(cx.listener(move |this, _, w, cx| this.open_page(&id, w, cx)));
                    // With its words, so a test can tell that they are shown.
                    div().debug_selector(move || says).child(line)
                })
                .collect();
            (!lines.is_empty()).then(|| {
                div()
                    .debug_selector(move || format!("since: {name}"))
                    .flex()
                    .flex_none()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .mt(px(8.))
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_strong)
                            .child(name),
                    )
                    .children(lines)
            })
        });
        let parts: Vec<Div> = parts.collect();
        let head = div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(mono("SINCE-YOU-LEFT", cx).flex_1())
                    .child(
                        div().debug_selector(|| "close-since".into()).child(
                            Button::new("close-since", "✕")
                                .ghost()
                                .on_click(cx.listener(|this, _, w, cx| {
                                    this.close_away(cx);
                                    this.focus_view(w, cx);
                                })),
                        ),
                    ),
            )
            .child(
                div()
                    .debug_selector(move || format!("since: {shown}"))
                    .font_family(t.prose_font.clone())
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(mono("From the ledger and the agents’ runs", cx).text_color(t.text_quiet));
        Some(
            div()
                .debug_selector(|| "since-you-left".into())
                .relative()
                .children(spot(|| "since-you-left".into()))
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(head)
                .child(
                    div()
                        .id("since")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .pt(px(14.))
                        .pb(px(26.))
                        .border_t_1()
                        .border_color(t.border)
                        .font_family(t.prose_font.clone())
                        .text_size(px(15.))
                        .line_height(relative(1.5))
                        .text_color(t.text_prose)
                        .children(parts),
                )
                .into_any_element(),
        )
    }

    pub fn close_away(&mut self, cx: &mut Context<Self>) {
        self.desk.away.open = false;
        cx.notify();
    }

    /// "Since you left": the page with it, in the place of any other.
    fn open_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_page(cx);
        if !self.beside() {
            self.set_view(View::Board, cx);
        }
        self.desk.away.open = true;
        self.focus_view(window, cx);
        cx.notify();
    }

    // ---- the bar ----

    pub fn render_top_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let t = theme(cx).clone();
        let name = self.project(cx).map_or("Plumb".into(), |p| p.name());
        let bar = title_bar(cx).debug_selector(|| "top-bar".into()).child(
            div()
                .min_w(px(40.))
                .max_w(px(180.))
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        );
        if self.project.is_none() {
            return bar;
        }
        let named = |id: &'static str, b: Button| {
            let at = div().debug_selector(move || id.into()).relative();
            title_bar_control(at.flex_none().children(spot(|| id.into())).child(b))
        };
        let views = [
            ("view-project", "Project", View::Project),
            ("view-board", "Board", View::Board),
            ("view-agents", "Agents", View::Agents),
        ];
        let views = views.map(|(id, label, view)| {
            let b = Button::new(id, label)
                .ghost()
                .bar()
                .on(self.view == view)
                .on_click(cx.listener(move |this, _, w, cx| this.switch_view(view, w, cx)));
            named(id, b)
        });
        let input = self.idea_field(window, cx);
        let idea = div()
            .debug_selector(|| "idea".into())
            .relative()
            .children(spot(|| "idea".into()))
            .flex_1()
            .min_w_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.focus_view(w, cx);
                }
            }))
            .child(
                // As high as the buttons beside it: the small size is 24 px (LOOK-2).
                Input::new(&input)
                    .with_size(Size::Small)
                    .text_size(px(12.))
                    .bg(t.bg_editor)
                    .border_color(t.border_strong),
            );
        let add = named(
            "add-idea",
            Button::new("add-idea", "Add idea")
                .bar()
                .on_click(cx.listener(|this, _, w, cx| this.add_idea(w, cx))),
        );
        let roomy = f32::from(window.viewport_size().width) >= ROOMY;
        let away = self.desk.away.news.is_some().then(|| {
            named(
                "since",
                Button::new("since", "Since you left")
                    .kind(ButtonKind::Outline)
                    .bar()
                    .on_click(cx.listener(|this, _, w, cx| this.open_away(w, cx))),
            )
        });
        let off = self.board.store().is_none() || self.desk.busy;
        let pause = if self.desk.is.paused {
            named(
                "resume",
                Button::new("resume", "Resume agents")
                    .kind(ButtonKind::Outline)
                    .bar()
                    .disabled(off)
                    .on_click(cx.listener(|this, _, _, cx| this.resume(cx))),
            )
        } else {
            named(
                "pause",
                Button::new("pause", "Pause agents")
                    .kind(ButtonKind::Outline)
                    .bar()
                    .disabled(off)
                    .on_click(cx.listener(|this, ev: &ClickEvent, w, cx| {
                        let items = vec![
                            (
                                MenuItem::new("Let them finish their step"),
                                Cmd::Pause { at_once: false },
                            ),
                            (MenuItem::new("Stop them now"), Cmd::Pause { at_once: true }),
                        ];
                        this.show_menu(ev.position(), items, w, cx);
                    })),
            )
        };
        let n = self.desk.needs.len();
        let says = match n {
            0 => "Nothing needs you".to_owned(),
            1 => "1 needs you".into(),
            n => format!("{n} need you"),
        };
        let shown = format!("needs: {n}");
        let needs = Button::new("needs", says)
            .kind(if n == 0 {
                ButtonKind::Outline
            } else {
                ButtonKind::Call
            })
            .bar()
            .disabled(n == 0)
            .on_click(cx.listener(|this, _, w, cx| this.next_need(w, cx)));
        bar.child(div().flex().flex_none().gap(px(4.)).children(views))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .child(idea)
                    .when(roomy, |d| d.child(add)),
            )
            .children(away)
            .child(pause)
            .child(
                div()
                    .debug_selector(move || shown)
                    .child(named("needs", needs)),
            )
    }
}

/// "yesterday, 18:40", as this Mac's clock shows it.
fn when(at: u64) -> String {
    const DAY: &str = "%Y-%m-%d";
    let said = |at: u64, how: &str| desk::clock(at, how).unwrap_or_default();
    let time = said(at, "%H:%M");
    let day = said(at, DAY);
    if day == said(now(), DAY) {
        format!("today, {time}")
    } else if day == said(now().saturating_sub(24 * 60 * 60), DAY) {
        format!("yesterday, {time}")
    } else {
        let date = said(at, "%e %B");
        format!("{}, {time}", date.trim())
    }
}

/// What a look at the runs says for the bar.
#[derive(Default)]
pub struct Seen {
    pub is: Desk,
    pub needs: Vec<Id>,
    pub due: Option<String>,
}

/// Kept apart from the board's own look, because it's the same in every view.
pub fn look(
    store: Option<&Arc<Store>>,
    g: &plumb_core::Graph,
    columns: &[plumb_run::board::Column],
    live: impl Fn(&plumb_run::Run) -> bool,
) -> Result<Seen, String> {
    let (is, due) = match store {
        Some(s) => (s.desk()?, desk::due(s, g, live)?),
        None => Default::default(),
    };
    let needs = plumb_run::board::needs_you(g, columns);
    Ok(Seen { is, needs, due })
}

#[cfg(test)]
mod tests;
