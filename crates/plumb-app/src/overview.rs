//! The Project view: one graph from the vision down to every feature, with the stage of each
//! (PROJECT-1..6).
//!
//! What it shows is worked out from the same board as the Board view, so a feature has one stage
//! everywhere. `Whole` is that as a tree, `Layout` says where each box goes, and both are plain
//! data. The view itself only has what the owner looks at: the place, the zoom and what's chosen.

mod whole;

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::model::{Id, Stage};
use plumb_run::board::STAGES;
use plumb_ui::graph::{Line, Node, Part, WORDS, lines, more_box, serif_lines};
use plumb_ui::tokens::size;
use plumb_ui::{Button, ButtonKind, PanelHead, Pill, Tone, legend, mono, theme};

use crate::app::{Goto, Plumb, View};
use crate::page;
use crate::present::{FEATURE, GOAL, MISSION, Turn, VISION, turn_tone};
use crate::spot::spot;
pub use whole::Whole;
use whole::{COLUMNS, Key, Layout, PAD, Rect, SHOWN, WIDTH, Way, What};

/// The legend and the buttons on one line, or with the words about the lines under them when the
/// graph is narrower than this.
const HEADER_H: (f32, f32) = (66., 94.);
const ONE_LINE: f32 = 890.;
/// The headings of the columns, at zoom 1.
const HEADS_H: f32 = 32.;
/// This much of the graph stays in view beside a goal's page, as in the design: up to its goals,
/// and enough of its features to read their IDs and "… 14 more".
const WITH_PAGE: f32 = 900.;
const LIST_ROW_H: f32 = 47.;
const ZOOM: (f32, f32) = (0.25, 2.);
/// It opens as wide as the view, at this zoom or larger so that it can be read.
const READABLE: f32 = 0.5;

/// A goal's features, all of them, to search and filter (PROJECT-4).
struct List {
    goal: Option<Id>,
    input: Entity<InputState>,
    stage: Option<Stage>,
    /// The graph's zoom before and after it made room for this, once it has.
    zoom: Option<(f32, f32)>,
    scroll: UniformListScrollHandle,
    _sub: Subscription,
}

struct Drag {
    from: Point<Pixels>,
    at: (f32, f32),
    moved: bool,
}

#[derive(Default)]
pub struct Overview {
    /// With the project's and the board's generation it was worked out from.
    whole: Option<((u64, u64), Rc<Whole>)>,
    pub chosen: Option<Key>,
    /// Where the graph's top left is in the view, and its zoom once it was shown.
    at: (f32, f32),
    zoom: Option<f32>,
    /// The size it's drawn in.
    room: (f32, f32),
    /// How tall the legend above it is.
    header_h: f32,
    /// Brings what is chosen into view with the next frame.
    reveal: bool,
    drag: Option<Drag>,
    /// The press that ends now was on a node.
    hit: bool,
    focus: Option<FocusHandle>,
    /// Takes the keys with the next frame.
    take_focus: bool,
    list: Option<List>,
    /// A new order is being written. Another press waits for it.
    moving: bool,
    /// Why the last move wasn't made.
    refused: Option<String>,
}

impl Overview {
    /// The view opens: its keys work at once.
    pub fn open(&mut self) {
        self.take_focus = true;
    }

    fn zoom(&self) -> f32 {
        self.zoom.unwrap_or(1.)
    }

    /// A place in the window as one in the graph's view.
    fn in_graph(&self, p: Point<Pixels>) -> (f32, f32) {
        (
            f32::from(p.x),
            f32::from(p.y) - size::TITLE_BAR - self.header_h,
        )
    }

    /// Zooms around a point of the view, which stays where it is.
    fn zoom_to(&mut self, zoom: f32, around: (f32, f32)) {
        let (was, is) = (self.zoom(), zoom.clamp(ZOOM.0, ZOOM.1));
        let keep = |at: f32, p: f32| p - (p - at) / was * is;
        self.at = (keep(self.at.0, around.0), keep(self.at.1, around.1));
        self.zoom = Some(is);
    }

    fn zoom_by(&mut self, by: f32) {
        let middle = (self.room.0 / 2., self.room.1 / 2.);
        self.zoom_to(self.zoom() * by, middle);
    }

    /// The zoom at which all of it is in view.
    fn fit(&self, height: f32) -> f32 {
        (self.room.0 / WIDTH).min(self.room.1 / height).min(1.)
    }

    /// The graph can't be moved out of the view.
    fn keep_in(&mut self, height: f32) {
        let z = self.zoom();
        let keep = |at: f32, room: f32, all: f32| {
            let free = room - all;
            at.clamp(free.min(0.), free.max(0.))
        };
        self.at = (
            keep(self.at.0, self.room.0, WIDTH * z),
            keep(self.at.1, self.room.1, height * z),
        );
    }

    fn bring_in(&mut self, r: Rect) {
        let z = self.zoom();
        let one = |at: f32, room: f32, before: f32, from: f32, long: f32| {
            let (from, long) = (from * z, long * z);
            // The start counts when not all of it fits.
            at.min(room - PAD - from - long).max(before - from)
        };
        self.at = (
            one(self.at.0, self.room.0, PAD, r.x, r.w),
            one(self.at.1, self.room.1, HEADS_H * z + 8., r.y, r.h),
        );
    }

    /// What has the white border: what is chosen, but a goal while the page with its list is open
    /// and the keys are still on its "… more".
    fn outlined(&self) -> Option<Key> {
        match (&self.chosen, &self.list) {
            (Some(Key::More(Some(goal))), Some(l)) if l.goal.as_ref() == Some(goal) => {
                Some(Key::Node(goal.clone()))
            }
            (chosen, _) => chosen.clone(),
        }
    }

    fn choose(&mut self, key: Option<Key>, reveal: bool) {
        self.chosen = key;
        self.reveal |= reveal;
        self.refused = None;
    }
}

impl Plumb {
    pub fn whole(&mut self, cx: &App) -> Option<Rc<Whole>> {
        let p = self.project.as_ref()?.read(cx);
        let (version, columns) = self.board.known()?;
        let now = (p.generation, version);
        if let Some((at, w)) = &self.overview.whole
            && *at == now
        {
            return Some(w.clone());
        }
        let lines = |text: &str| serif_lines(COLUMNS[1].1, text, cx);
        let w = Rc::new(Whole::new(p.ws.graph(), columns, p.ws.built(), lines));
        self.overview.whole = Some((now, w.clone()));
        Some(w)
    }

    /// Opens a node's file in Read, at the node.
    pub fn open_node(&mut self, id: &Id, window: &mut Window, cx: &mut Context<Self>) {
        let file = self
            .project(cx)
            .and_then(|p| p.ws.graph().node(id))
            .map(|n| n.file.to_string());
        if let Some(file) = file {
            self.focus.focus(window, cx);
            self.open(&file, Goto::Id(id.clone()), window, cx);
        }
    }

    /// The keys go back to the view when its page closes.
    pub fn focus_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == View::Project {
            self.overview.take_focus = true;
        } else {
            self.focus.focus(window, cx);
        }
    }

    /// In Project the feature whose page is open is the chosen one, and stays in view.
    pub fn show_open_page(&mut self, cx: &mut Context<Self>) {
        if self.view == View::Project
            && let Some(id) = self.page.open.clone()
        {
            self.overview.choose(Some(Key::Node(id)), true);
            cx.notify();
        }
    }

    /// Enter or a double-click on what is chosen.
    fn open_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.overview.chosen.clone() {
            Some(Key::Node(id)) if self.is_feature(&id, cx) => self.open_page(&id, window, cx),
            Some(Key::Node(id)) => self.open_node(&id, window, cx),
            Some(Key::More(goal)) => self.open_list(goal, window, cx),
            None => {}
        }
    }

    /// Chooses a node from elsewhere, and brings it into view. A feature opens its page too, as a
    /// click on it does.
    pub fn show_in_project(&mut self, id: &Id, window: &mut Window, cx: &mut Context<Self>) {
        self.set_view(View::Project, cx);
        if self.is_feature(id, cx) {
            self.open_page(id, window, cx);
        } else {
            self.close_page(cx);
            self.overview.choose(Some(Key::Node(id.clone())), true);
        }
        cx.notify();
    }

    /// What a click on a node does, for a screenshot.
    #[cfg(feature = "shot")]
    pub fn choose_node(&mut self, id: &str, cx: &mut Context<Self>) {
        self.overview.choose(Some(Key::Node(id.into())), true);
        cx.notify();
    }

    fn node_click(&mut self, key: &Key, count: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.overview.hit = true;
        if self.overview.drag.take().is_some_and(|d| d.moved) {
            return;
        }
        self.overview.choose(Some(key.clone()), false);
        // One click opens a feature's page (PAGE-1). Any other page closes.
        let is_feature = matches!(key, Key::Node(id) if self.is_feature(id, cx));
        if !is_feature {
            self.close_page(cx);
        }
        if is_feature || count >= 2 || matches!(key, Key::More(_)) {
            self.open_chosen(window, cx);
        }
        cx.notify();
    }

    /// What "Fit" does, for a screenshot.
    #[cfg(feature = "shot")]
    pub fn fit_project(&mut self, cx: &mut Context<Self>) {
        self.fit_graph(cx);
    }

    pub fn open_list(&mut self, goal: Option<Id>, window: &mut Window, cx: &mut Context<Self>) {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Find by name, ID or stage"));
        let sub = cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, w, cx| {
            match ev {
                InputEvent::Change => {
                    if let Some(l) = &this.overview.list {
                        l.scroll.scroll_to_item(0, ScrollStrategy::Top);
                    }
                }
                InputEvent::PressEnter { .. } => {
                    // The chosen one if it's in the list, else the first.
                    let Some((whole, rows)) = this.list_rows(cx) else {
                        return;
                    };
                    let ids: Vec<&Id> = rows.iter().map(|f| &whole.features[*f].id).collect();
                    let chosen = match &this.overview.chosen {
                        Some(Key::Node(id)) if ids.contains(&id) => Some(id.clone()),
                        _ => ids.first().map(|id| (*id).clone()),
                    };
                    if let Some(id) = chosen {
                        this.open_page(&id, w, cx);
                    }
                }
                _ => {}
            }
            cx.notify();
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        self.overview.take_focus = false;
        // The list takes room from the graph, which keeps the row that opened it in view.
        self.overview.choose(Some(Key::More(goal.clone())), true);
        // From one list to another there is room already.
        let made_room = self.overview.list.as_ref().and_then(|l| l.zoom);
        self.overview.list = Some(List {
            goal,
            input,
            stage: None,
            zoom: made_room,
            scroll: UniformListScrollHandle::new(),
            _sub: sub,
        });
        cx.notify();
    }

    /// A press in the list doesn't take the keys from it.
    fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(l) = &self.overview.list {
            l.input.update(cx, |i, cx| i.focus(window, cx));
        }
    }

    fn close_list(&mut self, cx: &mut Context<Self>) {
        let list = self.overview.list.take();
        // As large as before, unless it was zoomed since.
        if let Some((was, is)) = list.and_then(|l| l.zoom)
            && self.overview.zoom() == is
        {
            self.overview.zoom_to(was, (0., 0.));
        }
        self.overview.take_focus = true;
        // The keys go on from what is chosen.
        self.overview.reveal = true;
        cx.notify();
    }

    /// What the open list shows now.
    fn list_rows(&mut self, cx: &App) -> Option<(Rc<Whole>, Vec<usize>)> {
        let whole = self.whole(cx)?;
        let l = self.overview.list.as_ref()?;
        let rows = whole.listed(whole.goal(&l.goal)?, &l.input.read(cx).value(), l.stage);
        Some((whole, rows))
    }

    fn list_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let down = match ev.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                return self.close_list(cx);
            }
            "down" => true,
            "up" => false,
            _ => return,
        };
        cx.stop_propagation();
        let Some((whole, rows)) = self.list_rows(cx) else {
            return;
        };
        let at = match &self.overview.chosen {
            Some(Key::Node(id)) => rows.iter().position(|f| whole.features[*f].id == *id),
            _ => None,
        };
        let to = match (at, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(rows.len().saturating_sub(1)),
            (Some(i), false) => i.saturating_sub(1),
        };
        if let Some(f) = rows.get(to) {
            let id = whole.features[*f].id.clone();
            self.overview.choose(Some(Key::Node(id)), true);
            if let Some(l) = &self.overview.list {
                l.scroll.scroll_to_item(to, ScrollStrategy::Center);
            }
        }
        cx.notify();
    }

    fn graph_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        if k.modifiers.platform || k.modifiers.control {
            return;
        }
        let way = match k.key.as_str() {
            "up" => Some(Way::Up),
            "down" => Some(Way::Down),
            "left" => Some(Way::Left),
            "right" => Some(Way::Right),
            _ => None,
        };
        match (way, k.key.as_str()) {
            (Some(way @ (Way::Up | Way::Down)), _) if k.modifiers.alt => {
                if let Some(Key::Node(id)) = self.overview.chosen.clone() {
                    self.move_mission(&id, way == Way::Up, cx);
                }
            }
            (Some(_), _) if k.modifiers.alt => return,
            (Some(way), _) => {
                let Some(whole) = self.whole(cx) else { return };
                // Its place is the same in both.
                let chosen = self.overview.chosen.as_ref();
                let at = chosen.and_then(|k| Layout::new(&whole, chosen).at(k));
                let to = Layout::new(&whole, None).step(at, way).cloned();
                if let Some(to) = to {
                    // An open page goes along, as far as there are features.
                    if self.page.open.is_some() {
                        match &to {
                            Key::Node(id) if self.is_feature(id, cx) => {
                                self.open_page(id, window, cx)
                            }
                            _ => self.close_page(cx),
                        }
                    }
                    self.overview.choose(Some(to), true);
                }
            }
            (_, "enter") => self.open_chosen(window, cx),
            (_, "escape") if self.page.open.is_some() => self.close_page(cx),
            (_, "escape") if self.overview.list.is_some() => self.close_list(cx),
            (_, "escape") => self.overview.choose(None, false),
            (_, "=" | "+") => self.overview.zoom_by(1.25),
            (_, "-") => self.overview.zoom_by(0.8),
            (_, "0") => self.fit_graph(cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn fit_graph(&mut self, cx: &mut Context<Self>) {
        if let Some(whole) = self.whole(cx) {
            let height = Layout::new(&whole, None).height;
            let o = &mut self.overview;
            o.zoom = Some(o.fit(height).max(ZOOM.0));
            o.at = (0., 0.);
            cx.notify();
        }
    }

    /// Moves a mission one place in the vision (PROJECT-6). A build that runs goes on: only the
    /// next pick reads the order.
    fn move_mission(&mut self, id: &Id, up: bool, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone() else {
            return;
        };
        // Until the first look at the runs it isn't known whether there is a repo to commit in.
        if self.overview.moving || self.board.known().is_none() {
            return;
        }
        let is_mission = |w: &Rc<Whole>| w.missions.iter().any(|m| m.id.as_ref() == Some(id));
        if !self.whole(cx).is_some_and(|w| is_mission(&w)) {
            return;
        }
        self.overview.moving = true;
        self.overview.refused = None;
        let store = self.board.store();
        let root = project.read(cx).root.clone();
        let id = id.clone();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(
                    async move { plumb_run::order::move_mission(&root, store.as_deref(), &id, up) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                this.overview.moving = false;
                this.overview.refused = done.err();
                this.overview.reveal = true;
                // It's on screen at once, without waiting for the file watcher.
                project.update(cx, |p, cx| {
                    let vision = format!("{}/vision.md", p.ws.config().root);
                    p.reread(&vision, cx);
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_project(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(whole) = self.whole(cx) else {
            let why = self.board.unread();
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(t.text_muted)
                .child(why.unwrap_or_else(|| "Reading the project…".into()))
                .into_any_element();
        };
        let list = self.overview.list.as_ref();
        if list.is_some_and(|l| whole.goal(&l.goal).is_none()) {
            // Its goal is gone.
            self.close_list(cx);
        }
        let lay = Layout::new(&whole, self.overview.chosen.as_ref());
        let window_size = window.viewport_size();
        let beside = if self.dock_shows() {
            self.dock_w(window)
        } else {
            0.
        };
        let wide = (f32::from(window_size.width) - beside).max(1.);
        let side = self.render_page(window, cx);
        let side = side.or_else(|| self.render_list(&whole, cx));
        let side = side.or_else(|| self.render_order(&whole, cx));
        let side_w = page::width(wide);
        let side_w = if side.is_some() { side_w } else { 0. };
        let room_w = (wide - side_w).max(1.);
        let header_h = if room_w < ONE_LINE {
            HEADER_H.1
        } else {
            HEADER_H.0
        };
        let above = size::TITLE_BAR + header_h + size::STATUS_BAR;
        let o = &mut self.overview;
        if o.zoom.is_some() {
            // What is under the mouse stays there, so a double-click on the vision is one.
            o.at.1 -= header_h - o.header_h;
        }
        o.header_h = header_h;
        o.room = (room_w, (f32::from(window_size.height) - above).max(1.));
        if o.zoom.is_none() {
            o.zoom = Some((o.room.0 / WIDTH).clamp(READABLE, 1.));
        }
        if o.list.as_ref().is_some_and(|l| l.zoom.is_none()) {
            let was = o.zoom();
            o.zoom_to((o.room.0 / WITH_PAGE).max(READABLE).min(was), (0., 0.));
            let is = o.zoom();
            if let Some(l) = &mut o.list {
                l.zoom = Some((was, is));
            }
        }
        if std::mem::take(&mut o.reveal)
            && let Some(at) = o.outlined().and_then(|k| lay.at(&k))
        {
            // With a goal's page open, what the goal is under too, as far as there is room.
            let up = |i: &usize| lay.spots[*i].parent;
            let with_page = o.outlined() != o.chosen;
            let all = std::iter::successors(Some(at), up);
            let mut all: Vec<usize> = all.take(if with_page { 3 } else { 1 }).collect();
            // Its "… more" comes first, so that what it is under wins when there isn't room.
            all.extend(
                o.chosen
                    .as_ref()
                    .filter(|_| with_page)
                    .and_then(|k| lay.at(k)),
            );
            all.reverse();
            for i in all {
                o.bring_in(lay.spots[i].rect);
            }
        }
        o.keep_in(lay.height);
        let focus = o.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        if std::mem::take(&mut o.take_focus) {
            window.focus(&focus, cx);
        }

        let graph = self.render_graph(&whole, &lay, cx);
        let header = self.render_graph_header(&whole, cx);
        let side = side.map(|p| page::panel(side_w, p, cx));
        if let Some(change) = self.render_change(cx) {
            let both = div().flex_1().min_h_0().flex().child(change);
            return both.children(side).into_any_element();
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(
                        div()
                            .id("graph")
                            .debug_selector(|| "graph".into())
                            .track_focus(&focus)
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_hidden()
                            .on_key_down(cx.listener(|this, e, w, cx| this.graph_key(e, w, cx)))
                            .on_scroll(
                                cx.listener(|this, e: &ScrollEvent, _, cx| {
                                    this.graph_scroll(e, cx)
                                }),
                            )
                            .on_pinch(cx.listener(|this, e: &PinchEvent, _, cx| {
                                let o = &mut this.overview;
                                let at = o.in_graph(e.position);
                                o.zoom_to(o.zoom() * (1. + e.delta), at);
                                cx.notify();
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, e: &MouseDownEvent, w, cx| {
                                    w.focus(&focus, cx);
                                    let at = this.overview.at;
                                    this.overview.hit = false;
                                    this.overview.drag = Some(Drag {
                                        from: e.position,
                                        at,
                                        moved: false,
                                    });
                                }),
                            )
                            .on_mouse_move(
                                cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                                    this.graph_drag(e, cx)
                                }),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let o = &mut this.overview;
                                let moved = o.drag.take().is_some_and(|d| d.moved);
                                if !std::mem::take(&mut o.hit) && !moved {
                                    o.choose(None, false);
                                    this.close_page(cx);
                                }
                                cx.notify();
                            }))
                            .children(graph),
                    ),
            )
            .children(side)
            .into_any_element()
    }

    fn graph_scroll(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) {
        let by = e.delta.pixel_delta(px(20.));
        let o = &mut self.overview;
        if e.modifiers.platform {
            let by = (f32::from(by.y) * 0.005).exp();
            let at = o.in_graph(e.position);
            o.zoom_to(o.zoom() * by, at);
        } else {
            o.at = (o.at.0 + f32::from(by.x), o.at.1 + f32::from(by.y));
        }
        cx.notify();
    }

    fn graph_drag(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let o = &mut self.overview;
        if e.pressed_button != Some(MouseButton::Left) {
            o.drag = None;
            return;
        }
        let Some(d) = &mut o.drag else { return };
        let by = e.position - d.from;
        // A hand that shakes while it clicks doesn't move anything.
        d.moved |= by.x.abs() > px(4.) || by.y.abs() > px(4.);
        if d.moved {
            o.at = (d.at.0 + f32::from(by.x), d.at.1 + f32::from(by.y));
            cx.notify();
        }
    }

    /// The lines, then the boxes that are in view.
    fn render_graph(&self, whole: &Whole, lay: &Layout, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let o = &self.overview;
        let (z, at, room) = (o.zoom(), o.at, o.room);
        let chosen = o.chosen.as_ref();
        let outlined = o.outlined();
        let joined = whole.joined(chosen);
        let place = |(x, y): (f32, f32)| (at.0 + x * z, at.1 + y * z);
        let seen = |y1: f32, y2: f32| y1.min(y2) < room.1 && y1.max(y2) > 0.;
        let drawn = lay.lines(whole, chosen).into_iter().filter_map(|l| {
            let (from, to, l) = match l {
                Line::Holds { from, to } => {
                    let (from, to) = (place(from), place(to));
                    (from, to, Line::Holds { from, to })
                }
                Line::Arrow { from, to, out } => {
                    let (from, to, out) = (place(from), place(to), out * z);
                    (from, to, Line::Arrow { from, to, out })
                }
            };
            seen(from.1, to.1 + 1.).then_some(l)
        });
        let mut out = vec![lines(drawn.collect(), z, cx).into_any_element()];
        for s in &lay.spots {
            let (x, y) = place((s.rect.x, s.rect.y));
            let (w, h) = (s.rect.w * z, s.rect.h * z);
            if !seen(y, y + h) || x > room.0 || x + w < 0. {
                continue;
            }
            let is_chosen = s.key.is_some() && s.key == outlined;
            let mut node = match s.what {
                What::Vision => match &whole.vision {
                    Some(v) => Node::new(v.id.to_string(), v.title.clone(), VISION)
                        .label("VISION")
                        .serif()
                        .text(v.says.clone())
                        .tip(v.says.clone()),
                    None => continue,
                },
                What::Mission(m) => self.mission_box(whole, m, z, cx),
                What::Goal(m, k) => {
                    let goal = &whole.missions[m].goals[k];
                    let id = goal.id.as_ref().map_or("—".to_owned(), |id| id.to_string());
                    Node::new(id, goal.title.clone(), GOAL)
                        .pill(whole.done(std::iter::once(goal)), Tone::Rest)
                        .tip(goal.title.clone())
                }
                What::Feature(f) => {
                    let f = &whole.features[f];
                    let (first, more) = f.first_specs();
                    let mut node = Node::new(f.id.to_string(), f.title.clone(), FEATURE)
                        .pill(f.label(), turn_tone(f.turn()))
                        .faint(!joined.is_empty() && !joined.contains(&f.id))
                        .tip(format!("{}\n{}", f.title, f.says));
                    for s in first {
                        let state = if s.proven { "proven" } else { "not yet" };
                        node = node.part(Part {
                            id: s.id.to_string().into(),
                            text: s.text.clone(),
                            state: Some((state.into(), s.proven)),
                        });
                    }
                    if more > 0 {
                        node = node.part(Part {
                            id: "…".into(),
                            text: format!("{more} more specs").into(),
                            state: None,
                        });
                    }
                    node
                }
                What::More(m, k) => {
                    let goal = &whole.missions[m].goals[k];
                    let key = Key::More(goal.id.clone());
                    let row = more_box(
                        format!("more-{}", goal.id.as_deref().unwrap_or("")),
                        format!("… {} more", goal.features.len() - SHOWN),
                        whole.hidden(goal, &joined),
                        FEATURE,
                        is_chosen,
                        z,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, w, cx| this.node_click(&key, 1, w, cx)));
                    out.push(
                        div()
                            .absolute()
                            .left(px(x))
                            .top(px(y))
                            .w(px(w))
                            .h(px(h))
                            .child(row)
                            .into_any_element(),
                    );
                    continue;
                }
            };
            node = node.zoom(z).chosen(is_chosen);
            if let Some(key) = s.key.clone() {
                node = node.on_click(cx.listener(move |this, e: &ClickEvent, w, cx| {
                    this.node_click(&key, e.click_count(), w, cx)
                }));
            }
            let id = match &s.key {
                Some(Key::Node(id)) => Some(id.clone()),
                _ => None,
            };
            out.push(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(w))
                    .h(px(h))
                    .when_some(id, |d, id| {
                        d.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, e: &MouseDownEvent, w, cx| {
                                let items = this.node_items(&id, cx);
                                this.show_menu(e.position, items, w, cx);
                            }),
                        )
                    })
                    .child(node)
                    .children(s.key.as_ref().and_then(|k| match k {
                        Key::Node(id) => spot(|| format!("node-{id}")),
                        Key::More(_) => None,
                    }))
                    .into_any_element(),
            );
        }
        // The headings stay at the top, over what moves under them.
        if z >= WORDS {
            let t = theme(cx);
            let heads = [
                ("Vision", VISION),
                ("Mission", MISSION),
                ("Goal", GOAL),
                ("Feature and its specs", FEATURE),
            ];
            let heads = heads.into_iter().zip(COLUMNS).map(|((name, hue), (x, _))| {
                div()
                    .debug_selector(move || format!("heading-{name}"))
                    .absolute()
                    .left(px(at.0 + x * z))
                    .whitespace_nowrap()
                    .text_color(t.hue(hue).1)
                    .child(name)
            });
            out.push(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(HEADS_H * z))
                    .bg(t.bg_editor)
                    .text_size(px(13. * z))
                    .line_height(px(21. * z))
                    .font_weight(FontWeight::SEMIBOLD)
                    .children(heads)
                    .into_any_element(),
            );
        }
        out
    }

    fn mission_box(&self, whole: &Whole, m: usize, z: f32, cx: &mut Context<Self>) -> Node {
        let mission = &whole.missions[m];
        let Some(id) = mission.id.clone() else {
            return Node::new("—", mission.text.clone(), MISSION)
                .serif()
                .pill(whole.done(mission.goals.iter()), Tone::Rest);
        };
        let t = theme(cx).clone();
        let last = whole.missions.iter().rposition(|m| m.id.is_some()) == Some(m);
        let done = whole.done(mission.goals.iter());
        let mut node = Node::new(id.to_string(), mission.text.clone(), MISSION)
            .serif()
            .tip(format!("{}\n{done}", mission.text))
            .pill(done, Tone::Rest);
        for (up, can) in [(true, m > 0), (false, !last)] {
            if !can {
                continue;
            }
            let (name, sign, tip) = if up {
                (
                    "up",
                    "↑",
                    "Move up, so it comes first in the next pick · ⌥↑",
                )
            } else {
                (
                    "down",
                    "↓",
                    "Move down, so it comes later in the next pick · ⌥↓",
                )
            };
            let name = format!("{name}-{id}");
            let id = id.clone();
            node = node.control(
                div()
                    .id(ElementId::Name(name.clone().into()))
                    .debug_selector(move || name)
                    .flex_none()
                    .size(px(22. * z))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(3.))
                    .text_size(px(13. * z))
                    .text_color(t.text)
                    .cursor_pointer()
                    .hover(|s| s.bg(t.bg_on))
                    .tooltip(plumb_ui::tip(tip))
                    .child(sign)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.move_mission(&id, up, cx);
                    })),
            );
        }
        node
    }

    fn render_graph_header(&self, whole: &Whole, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let o = &self.overview;
        let says = match (&o.refused, &o.chosen) {
            (Some(why), _) => div()
                .debug_selector(|| "refused".into())
                .text_color(t.warn)
                .child(format!("It can't be moved: {why}")),
            (None, Some(Key::Node(id))) if whole.home.contains_key(id) => {
                let all = |ids: Vec<&Id>| match ids.len() {
                    0 => "nothing".to_owned(),
                    _ => ids.iter().map(|i| &***i).collect::<Vec<_>>().join(", "),
                };
                let needs = all(whole.needs(id).collect());
                let unlocks = all(whole.unlocks(id).collect());
                div().child(format!("{id} needs {needs} · unlocks {unlocks}"))
            }
            _ => div().child("Lines on the right: what is still waiting for what"),
        };
        let button = |id: &'static str, label: &'static str| Button::new(id, label);
        let one_line = o.header_h == HEADER_H.0;
        let says = div()
            .debug_selector(|| "legend-says".into())
            .min_w_0()
            .child(says.truncate());
        let (beside, under) = if one_line {
            (says.flex_1(), None)
        } else {
            (div().flex_1(), Some(says.w_full()))
        };
        let first = div()
            .flex()
            .w_full()
            .items_center()
            .gap(px(22.))
            .children(Turn::ALL.map(|turn| legend(turn.as_str(), turn_tone(turn))))
            .child(beside)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(4.))
                    .child(
                        button("zoom-out", "−").on_click(cx.listener(|this, _, _, cx| {
                            this.overview.zoom_by(0.8);
                            this.overview.take_focus = true;
                            cx.notify();
                        })),
                    )
                    .child(
                        button("zoom-in", "+").on_click(cx.listener(|this, _, _, cx| {
                            this.overview.zoom_by(1.25);
                            this.overview.take_focus = true;
                            cx.notify();
                        })),
                    )
                    .child(
                        button("zoom-fit", "Fit").on_click(cx.listener(|this, _, _, cx| {
                            this.overview.take_focus = true;
                            this.fit_graph(cx)
                        })),
                    ),
            );
        div()
            .flex()
            .flex_none()
            .flex_col()
            .justify_center()
            .gap(px(8.))
            .h(px(o.header_h))
            .overflow_hidden()
            .px(px(PAD))
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(t.text_soft)
            .child(first)
            .children(under)
            .into_any_element()
    }

    /// The file a node is in.
    pub fn file_of(&self, id: &Id, cx: &App) -> String {
        let p = self.project(cx);
        let n = p.and_then(|p| p.ws.graph().node(id));
        n.map(|n| n.file.to_string()).unwrap_or_default()
    }

    /// With the vision chosen, its missions in order, each with buttons to move it (PROJECT-6).
    fn render_order(&self, whole: &Whole, cx: &mut Context<Self>) -> Option<AnyElement> {
        let v = whole.vision.as_ref()?;
        if self.overview.chosen != Some(Key::Node(v.id.clone())) {
            return None;
        }
        let t = theme(cx).clone();
        let missions = whole
            .missions
            .iter()
            .filter_map(|m| Some((m, m.id.clone()?)));
        let last = missions.clone().count().saturating_sub(1);
        let rows: Vec<Div> = missions
            .enumerate()
            .map(|(i, (m, id))| {
                let button = |up: bool, cx: &mut Context<Self>| {
                    let (name, sign) = if up {
                        ("first", "↑")
                    } else {
                        ("later", "↓")
                    };
                    let name = format!("{name}-{id}");
                    let id = id.clone();
                    let says = name.clone();
                    div().debug_selector(move || says).flex_none().child(
                        Button::new(ElementId::Name(name.into()), sign)
                            .kind(ButtonKind::Outline)
                            .disabled(if up { i == 0 } else { i == last })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.overview.take_focus = true;
                                this.move_mission(&id, up, cx);
                                cx.notify();
                            })),
                    )
                };
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .min_h(px(36.))
                    .py(px(5.))
                    .border_t_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex_none()
                            .w(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.hue(MISSION).1)
                            .child((i + 1).to_string()),
                    )
                    .child(div().flex_1().min_w_0().child(m.text.clone()))
                    .child(button(true, cx))
                    .child(button(false, cx))
            })
            .collect();
        Some(
            div()
                .id("mission-order")
                .debug_selector(|| "mission-order".into())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(14.))
                .pb(px(26.))
                .child(
                    PanelHead::new("VISION", VISION, v.title.clone(), self.file_of(&v.id, cx))
                        .on_close(cx.listener(|this, _, _, cx| {
                            this.overview.choose(None, false);
                            this.overview.take_focus = true;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .flex_col()
                        .child(subhead("What comes first"))
                        .child(
                            div()
                                .mt(px(2.))
                                .mb(px(8.))
                                .text_color(t.text_aside)
                                .child("The Master starts work in this order."),
                        )
                        .children(rows),
                )
                .child(
                    div()
                        .flex_none()
                        .border_t_1()
                        .border_color(t.border)
                        .pt(px(14.))
                        .font_family(t.prose_font.clone())
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .text_color(t.text_soft)
                        .child(v.says.clone()),
                )
                .into_any_element(),
        )
    }

    fn render_list(&mut self, whole: &Rc<Whole>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = theme(cx).clone();
        let (_, rows) = self.list_rows(cx)?;
        let l = self.overview.list.as_ref()?;
        let goal = whole.goal(&l.goal)?;
        let total = goal.features.len();
        let picked = l.stage;
        let stages = std::iter::once(None).chain(STAGES.map(Some));
        let stages: Vec<AnyElement> = stages
            .filter_map(|s| {
                let n = whole.listed(goal, "", s).len();
                if n == 0 {
                    return None;
                }
                let name = s.map_or("All", Stage::as_str);
                let label = s.map_or(name.to_owned(), |_| format!("{name} {n}"));
                Some(
                    div()
                        .debug_selector(move || format!("only-{name}"))
                        .child(
                            Button::new(ElementId::Name(format!("only-{name}").into()), label)
                                .kind(ButtonKind::Outline)
                                .on(s == picked)
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    if let Some(l) = &mut this.overview.list {
                                        l.stage = s;
                                        l.scroll.scroll_to_item(0, ScrollStrategy::Top);
                                    }
                                    this.focus_list(w, cx);
                                    cx.notify();
                                })),
                        )
                        .into_any_element(),
                )
            })
            .collect();
        let count = if rows.len() == total {
            format!("All {total} features")
        } else {
            format!("{} of {total} features", rows.len())
        };
        let none = rows.is_empty();
        let this = cx.entity().downgrade();
        let chosen = self.overview.chosen.clone();
        let shown = whole.clone();
        let table = uniform_list("list-rows", rows.len(), move |range, _, cx| {
            let one = |i: usize| {
                let f = shown.features.get(*rows.get(i)?)?;
                let key = Key::Node(f.id.clone());
                let this = this.clone();
                let name = format!("list-{}", f.id);
                let is_chosen = chosen.as_ref() == Some(&key);
                let t = theme(cx);
                let hover = t.bg_hover_row;
                let row = div()
                    .id(ElementId::Name(name.clone().into()))
                    .size_full()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(4.))
                    .border_t_1()
                    .border_color(t.border)
                    .cursor_pointer()
                    .when(is_chosen, |d| d.bg(t.bg_selected))
                    .when(!is_chosen, |d| d.hover(move |s| s.bg(hover)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_height(px(19.))
                            .child(div().truncate().child(f.title.clone()))
                            .child(
                                mono(f.id.to_string(), cx)
                                    .truncate()
                                    .text_color(t.hue(FEATURE).1),
                            ),
                    )
                    .child(Pill::new(f.label(), turn_tone(f.turn())).strong())
                    .on_click(move |e, w, cx| {
                        let _ = this.update(cx, |this, cx| {
                            this.overview.choose(Some(key.clone()), true);
                            if e.click_count() >= 2 {
                                this.open_chosen(w, cx);
                            } else {
                                this.focus_list(w, cx);
                            }
                            cx.notify();
                        });
                    });
                Some(
                    div()
                        .debug_selector(move || name)
                        .h(px(LIST_ROW_H))
                        .child(row)
                        .into_any_element(),
                )
            };
            range.filter_map(one).collect()
        })
        .track_scroll(&l.scroll)
        .flex_1()
        .min_h_0();
        let (id, file) = match &goal.id {
            Some(id) => (id.to_string(), self.file_of(id, cx)),
            None => ("—".into(), String::new()),
        };
        Some(
            div()
                .debug_selector(|| "feature-list".into())
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(14.))
                .capture_key_down(cx.listener(|this, e, _, cx| this.list_key(e, cx)))
                .child(
                    PanelHead::new(id, GOAL, goal.title.clone(), file)
                        .pill(whole.done(std::iter::once(goal)), Tone::Rest)
                        .on_close(cx.listener(|this, _, _, cx| this.close_list(cx))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(subhead(count))
                        .child(
                            // As high as the buttons under it (LOOK-2).
                            Input::new(&l.input)
                                .with_size(Size::Small)
                                .text_size(px(12.))
                                .flex_none(),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .flex_wrap()
                                .gap(px(4.))
                                .children(stages),
                        )
                        .when(none, |d| {
                            d.child(div().text_color(t.text_faint).child("No match"))
                        })
                        .child(table),
                )
                .into_any_element(),
        )
    }
}

fn subhead(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

#[cfg(test)]
mod tests;
