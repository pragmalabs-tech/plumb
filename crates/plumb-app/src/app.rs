//! The root view: actions and keymap (v1-scope "Keyboard"), open tabs, navigation, and the
//! layout every view shares (v1-scope "Layout").

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::model::Id;
use plumb_core::render::Doc;
use plumb_ui::theme;

use crate::project::{Project, ProjectEvent};
use crate::quick_open::{QuickOpen, QuickOpenEvent};
use crate::source::SourceTab;

actions!(
    plumb,
    [
        OpenFolder,
        QuickOpenFile,
        ToggleSource,
        NewIdea,
        ShowProject,
        ShowBoard,
        ShowAgents,
        ToggleTerminal,
        InsertContext,
        Save,
        CloseTab,
        NewTerminal,
        SelectAll,
        Quit
    ]
);

pub fn keymap() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("cmd-o", OpenFolder, None),
        KeyBinding::new("cmd-p", QuickOpenFile, None),
        KeyBinding::new("cmd-/", ToggleSource, None),
        KeyBinding::new("cmd-/", ToggleSource, Some("Input")),
        KeyBinding::new("cmd-n", NewIdea, None),
        KeyBinding::new("cmd-n", NewIdea, Some("Input")),
        KeyBinding::new("cmd-n", NewIdea, Some("Terminal")),
        KeyBinding::new("cmd-1", ShowProject, None),
        KeyBinding::new("cmd-2", ShowBoard, None),
        KeyBinding::new("cmd-3", ShowAgents, None),
        KeyBinding::new("ctrl-`", ToggleTerminal, None),
        KeyBinding::new("ctrl-`", ToggleTerminal, Some("Input")),
        KeyBinding::new("ctrl-`", ToggleTerminal, Some("Terminal")),
        KeyBinding::new("cmd-shift-i", InsertContext, None),
        KeyBinding::new("cmd-shift-i", InsertContext, Some("Input")),
        KeyBinding::new("cmd-s", Save, None),
        KeyBinding::new("cmd-s", Save, Some("Input")),
        KeyBinding::new("cmd-w", CloseTab, None),
        KeyBinding::new("cmd-w", CloseTab, Some("Input")),
        KeyBinding::new("cmd-q", Quit, None),
        // READ-13: ⌘A selects the whole rendered file while Read has focus.
        KeyBinding::new("cmd-a", SelectAll, Some("Read")),
    ]
}

/// The app's own menus. What the dock and the keys do is here too, for who looks for it.
pub fn menus() -> Vec<Menu> {
    let menu = |name: &'static str, items| Menu {
        name: name.into(),
        items,
        disabled: false,
    };
    vec![
        menu(
            "Plumb",
            vec![
                MenuItem::action("Open Folder…", OpenFolder),
                MenuItem::action("Quick Open", QuickOpenFile),
                MenuItem::action("Add Idea", NewIdea),
                MenuItem::separator(),
                MenuItem::action("Quit Plumb", Quit),
            ],
        ),
        menu(
            "View",
            vec![
                MenuItem::action("Project", ShowProject),
                MenuItem::action("Board", ShowBoard),
                MenuItem::action("Agents", ShowAgents),
                MenuItem::separator(),
                MenuItem::action("Terminal", ToggleTerminal),
            ],
        ),
    ]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// An open file, with the list of files beside it. It's where a file, its Source or a design
    /// opens, and not a view to choose (DESK-6).
    Read,
    Project,
    Board,
    Agents,
}

impl View {
    /// Whether it has a tab of its own in the dock, beside the terminal's.
    pub fn has_panel(self) -> bool {
        !self.is_whole()
    }

    /// Whether it shows everything by itself, so that the list of files stays away (LOOK-1).
    pub fn is_whole(self) -> bool {
        self != View::Read
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DockTab {
    /// What belongs to the open file: its links, or what Source says about it.
    Panel,
    /// Every issue, beside any screen (DESK-7).
    Issues,
    Terminal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Rendered,
    Source,
}

/// Where to land when opening a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goto {
    Top,
    Id(Id),
    Line(u32),
}

pub struct Tab {
    pub path: String,
    pub mode: Mode,
    pub scroll: ScrollHandle,
    /// The rendered file and the project generation it was made from.
    pub doc: Option<(u64, Rc<Doc>)>,
    /// The block flashing after navigation.
    pub flash: Option<usize>,
    /// The block the person last clicked or was taken to: the Read view's context.
    pub current: Option<usize>,
    pub source: Option<Entity<SourceTab>>,
    /// The Read view's text selection (READ-12..16).
    pub sel: crate::selection::ReadSel,
    /// An HTML design's page (PREVIEW-1..8).
    pub preview: crate::preview::Preview,
}

/// What the hover card is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HoverKey {
    /// A link in a rendered file: the file and the link's index in its `Doc`.
    Link(String, usize),
    /// An issue span in a rendered file.
    Problem(String, usize),
    /// An ID outside any rendered file: a Preview's state links (PREVIEW-4).
    Id(String),
}

#[derive(Default)]
pub struct Hover {
    pub pending: Option<HoverKey>,
    pub shown: Option<(HoverKey, Point<Pixels>)>,
    pub over_card: bool,
    pub task: Option<Task<()>>,
}

pub struct Plumb {
    pub project: Option<Entity<Project>>,
    pub error: Option<String>,
    pub view: View,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub dock_tab: DockTab,
    pub dock_width: f32,
    /// The list of issues was asked for, and not closed since.
    pub issues_show: bool,
    /// The terminal was asked for, and not closed since. Its shells run on when it's closed.
    pub terminal_shows: bool,
    pub resizing_dock: bool,
    pub hover: Hover,
    pub quick: Option<Entity<QuickOpen>>,
    pub focus: FocusHandle,
    /// Where focus was before ⌃` moved it to the terminal.
    pub focus_before_terminal: Option<FocusHandle>,
    /// The list of issues: show only this file's issues.
    pub issue_filter: Option<String>,
    pub folded_codes: Vec<plumb_core::Code>,
    /// Folded project-panel folders, by key under the intent folder (SHELL-9).
    pub folded: std::collections::BTreeSet<String>,
    /// The project panel's keyboard focus and the row it has selected (SHELL-12).
    pub panel_focus: FocusHandle,
    pub panel_sel: Option<String>,
    /// The open right-click menu (MENU-1..4) and the focus it takes for its keys.
    pub menu: Option<crate::menus::OpenMenu>,
    /// Draw every Preview as a picture: set by screenshot runs, which capture only what
    /// GPUI draws (PREVIEW-1).
    pub still_all: bool,
    pub menu_focus: FocusHandle,
    /// The link under the mouse in Read, for its right-click menu (MENU-3).
    pub link_under: Option<HoverKey>,
    pub selected_issue: Option<usize>,
    pub fix: Option<crate::issues::FixDraft>,
    pub agents: crate::agents::Agents,
    pub board: crate::board::Board,
    /// The bar over every screen, and what changed while the owner was away (DESK-1..5).
    pub desk: crate::desk::DeskState,
    pub overview: crate::overview::Overview,
    /// The feature's page beside Board or Project (PAGE-1).
    pub page: crate::page::Page,
    pub terminals: crate::terminal::Terminals,
    pub flash_task: Option<Task<()>>,
    /// The code block whose Copy was just clicked, `(path, block)`, and the task that
    /// clears it after a second (READ-9).
    pub copied: Option<(String, usize)>,
    pub copied_task: Option<Task<()>>,
    pub tick: Option<Task<()>>,
    pub notice: Option<String>,
    /// The state last written for this repo, so the tick writes only changes (SHELL-11).
    saved_state: Option<crate::state::RepoState>,
    _quit: Option<Subscription>,
    _front: Option<Subscription>,
    _subs: Vec<Subscription>,
}

impl Plumb {
    pub fn new(root: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut me = Plumb {
            project: None,
            error: None,
            view: View::Project,
            tabs: vec![],
            active: 0,
            dock_tab: DockTab::Panel,
            dock_width: 360.,
            issues_show: false,
            terminal_shows: false,
            resizing_dock: false,
            hover: Hover::default(),
            copied: None,
            copied_task: None,
            quick: None,
            focus: cx.focus_handle(),
            focus_before_terminal: None,
            issue_filter: None,
            folded_codes: vec![],
            folded: Default::default(),
            panel_focus: cx.focus_handle(),
            panel_sel: None,
            menu: None,
            still_all: false,
            menu_focus: cx.focus_handle(),
            link_under: None,
            selected_issue: None,
            fix: None,
            agents: Default::default(),
            board: Default::default(),
            desk: Default::default(),
            overview: Default::default(),
            page: Default::default(),
            terminals: crate::terminal::Terminals::default(),
            flash_task: None,
            tick: None,
            notice: None,
            saved_state: None,
            _quit: None,
            _front: None,
            _subs: vec![],
        };
        me._front = Some(cx.observe_window_activation(window, |this, window, cx| {
            this.front_changed(window.is_window_active(), cx);
        }));
        me._quit = Some(cx.on_app_quit(|this, cx| {
            this.leave();
            this.save_state(cx);
            async {}
        }));
        if let Some(root) = root {
            me.open_project(root, window, cx);
        }
        // "parsed 5 s ago" stays roughly right without redrawing every frame.
        me.tick = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let alive = this.update(cx, |this, cx| {
                    this.save_state(cx);
                    cx.notify()
                });
                if alive.is_err() {
                    break;
                }
            }
        }));
        me.focus.focus(window, cx);
        me
    }

    pub fn project<'a>(&self, cx: &'a App) -> Option<&'a Project> {
        self.project.as_ref().map(|p| p.read(cx))
    }

    pub fn open_project(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match Project::load(&root) {
            Ok(loaded) => {
                let project = cx.new(|cx| Project::new(loaded, cx));
                self.set_project(project, window, cx);
            }
            Err(e) => {
                self.error = Some(e);
                cx.notify();
            }
        }
    }

    pub fn set_project(
        &mut self,
        project: Entity<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._subs = vec![cx.subscribe_in(
            &project,
            window,
            |this, _, ev: &ProjectEvent, window, cx| match ev {
                ProjectEvent::Changed => this.project_changed(window, cx),
            },
        )];
        self.save_state(cx);
        self.leave();
        let root = project.read(cx).root.clone();
        window.set_window_title(&format!("{} — Plumb", project.read(cx).name()));
        self.project = Some(project);
        self.agents = Default::default();
        self.board = Default::default();
        self.desk = Default::default();
        self.overview = Default::default();
        self.page = Default::default();
        self.tabs.clear();
        self.active = 0;
        (self.fix, self.selected_issue, self.issue_filter) = (None, None, None);
        self.dock_tab = DockTab::Panel;
        (self.issues_show, self.terminal_shows) = (false, false);
        self.error = None;
        // Shells of the previous repo end with it.
        self.terminals = crate::terminal::Terminals::default();
        self.terminals.set_root(root);
        self.sync_terminal_ids(cx);
        self.restore_state(window, cx);
        // The files that were open are there, behind Project (DESK-6).
        self.set_view(View::Project, cx);
        cx.notify();
    }

    /// The layout to keep for this repo (SHELL-11).
    fn repo_state(&self, cx: &App) -> Option<(PathBuf, crate::state::RepoState)> {
        let p = self.project(cx)?;
        Some((
            p.root.clone(),
            crate::state::RepoState {
                tabs: self.tabs.iter().map(|t| t.path.clone()).collect(),
                active: self.active,
                dock_width: Some(self.dock_width),
                folded: self.folded.iter().cloned().collect(),
            },
        ))
    }

    /// Writes the layout if it changed since the last write. Outside the repo, so it is not
    /// one of the app's file writes (RULE-LOCAL-WRITES).
    pub fn save_state(&mut self, cx: &App) {
        let Some((root, s)) = self.repo_state(cx) else {
            return;
        };
        if self.saved_state.as_ref() != Some(&s) && crate::state::save(&root, &s) {
            self.saved_state = Some(s);
        }
    }

    fn restore_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.project(cx).map(|p| p.root.clone()) else {
            return;
        };
        let s = crate::state::load(&root);
        if let Some(w) = s.dock_width {
            self.dock_width = w;
        }
        for path in &s.tabs {
            let html = path.ends_with(".html") || path.ends_with(".htm");
            if (!html || self.previewable(path, cx)) && root.join(path).is_file() {
                self.open(path, Goto::Top, window, cx);
            }
        }
        if let Some(ix) = s
            .tabs
            .get(s.active)
            .and_then(|p| self.tabs.iter().position(|t| t.path == *p))
        {
            self.active = ix;
        }
        // After opening, which unfolds the folders that hold the tabs.
        self.folded = s.folded.iter().cloned().collect();
        self.saved_state = self.repo_state(cx).map(|(_, s)| s);
    }

    fn project_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            if let Some(s) = &tab.source {
                s.update(cx, |s, cx| s.sync(window, cx));
            }
        }
        // The places in the list shift with each read, so only the one being fixed is found again.
        self.selected_issue = match (&mut self.fix, &self.project) {
            (Some(fix), Some(p)) => fix.refresh(p.read(cx)),
            _ => None,
        };
        self.sync_terminal_ids(cx);
        self.reload_previews(cx);
        self.watch_board(cx);
        cx.notify();
    }

    // ---- navigation (nav.rs in architecture §8.2) ----

    /// The rendered file for a tab, cached per project generation.
    pub fn doc(&mut self, ix: usize, cx: &App) -> Option<Rc<Doc>> {
        let project = self.project.as_ref()?.read(cx);
        let tab = self.tabs.get_mut(ix)?;
        if let Some((generation, doc)) = &tab.doc
            && *generation == project.generation
        {
            return Some(doc.clone());
        }
        let doc = Rc::new(project.ws.render(&tab.path).or_else(|| {
            let text = std::fs::read_to_string(project.abs(&tab.path)).ok()?;
            Some(project.ws.render_text(&tab.path, &text))
        })?);
        tab.doc = Some((project.generation, doc.clone()));
        Some(doc)
    }

    /// Opens a file in a tab: Markdown in Read, a design in Preview (the system browser where
    /// there is no web view), anything else in Source (v1-scope "Project panel").
    pub fn open(&mut self, path: &str, goto: Goto, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.as_ref() else {
            return;
        };
        // SHELL-9: the folders holding an opened file unfold, so it shows in the panel.
        let root = project.read(cx).ws.config().root.clone();
        for dir in crate::panel::ancestors(path, &root) {
            self.folded.remove(&dir);
        }
        let html = path.ends_with(".html") || path.ends_with(".htm");
        if html && !self.previewable(path, cx) {
            self.open_in_browser(path, cx);
            return;
        }
        self.open_tab(path, goto, window, cx);
    }

    /// Opens a file in a tab, whatever its kind: Markdown in Read, anything else (HTML
    /// included) in Source. `open` sends HTML to the browser instead.
    pub fn open_tab(
        &mut self,
        path: &str,
        goto: Goto,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mode = if path.ends_with(".md") || self.previewable(path, cx) {
            Mode::Rendered
        } else {
            Mode::Source
        };
        let ix = match self.tabs.iter().position(|t| t.path == path) {
            Some(ix) => ix,
            None => {
                self.tabs.push(Tab {
                    path: path.to_owned(),
                    mode,
                    scroll: ScrollHandle::new(),
                    doc: None,
                    flash: None,
                    current: None,
                    source: None,
                    sel: crate::selection::ReadSel::new(cx),
                    preview: Default::default(),
                });
                self.tabs.len() - 1
            }
        };
        self.active = ix;
        self.view = View::Read;
        self.hover = Hover::default();
        if self.tabs.get(ix).is_some_and(|t| t.mode == Mode::Source) {
            self.ensure_source(ix, window, cx);
        }
        self.go(ix, goto, window, cx);
        cx.notify();
    }

    /// Scrolls a tab to a place and flashes it once (READ-2), or moves the Source cursor.
    pub fn go(&mut self, ix: usize, goto: Goto, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc(ix, cx) else { return };
        let block = match &goto {
            Goto::Top => None,
            Goto::Id(id) => doc.block_defining(id).or_else(|| {
                let p = self.project(cx)?;
                let n = p.ws.graph().node(id)?;
                let line = n.span.map_or(1, |s| s.line);
                doc.blocks.iter().rposition(|b| b.line <= line)
            }),
            Goto::Line(line) => doc.blocks.iter().rposition(|b| b.line <= *line),
        };
        let line = match &goto {
            Goto::Line(l) => Some(*l),
            _ => block.and_then(|b| doc.blocks.get(b)).map(|b| b.line),
        };
        let Some(tab) = self.tabs.get_mut(ix) else {
            return;
        };
        tab.current = block.or(tab.current);
        match tab.mode {
            Mode::Rendered => {
                if let Some(b) = block {
                    // The target at the top, as following a link to a heading does in a browser.
                    tab.scroll.scroll_to_top_of_item(b);
                    tab.flash = Some(b);
                    self.flash_task = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(700))
                            .await;
                        let _ = this.update(cx, |this, cx| {
                            if let Some(t) = this.tabs.get_mut(ix) {
                                t.flash = None;
                            }
                            cx.notify();
                        });
                    }));
                } else {
                    tab.scroll.set_offset(point(px(0.), px(0.)));
                }
            }
            Mode::Source => {
                if let (Some(s), Some(line)) = (tab.source.clone(), line) {
                    s.update(cx, |s, cx| s.goto(line, 1, window, cx));
                }
            }
        }
    }

    pub fn ensure_source(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let Some(tab) = self.tabs.get_mut(ix) else {
            return;
        };
        if tab.source.is_none() {
            let path = tab.path.clone();
            tab.source = Some(cx.new(|cx| SourceTab::new(project, path, window, cx)));
        }
    }

    /// ⌘/: Rendered ↔ Source at the same what (SOURCE-1).
    pub fn toggle_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.beside() {
            // The file of the open page (PAGE-1).
            self.page_source(window, cx);
            return;
        }
        if self.view != View::Read {
            return;
        }
        let ix = self.active;
        let Some(tab) = self.tabs.get(ix) else { return };
        // PREVIEW-2: a design's Preview switches to Source and back as Markdown does; its
        // page keeps its scroll position, as it is only hidden.
        let page = self.previewable(&tab.path, cx);
        if !tab.path.ends_with(".md") && !page {
            return;
        }
        match tab.mode {
            Mode::Rendered => {
                let line = self.context_line(cx);
                self.ensure_source(ix, window, cx);
                if let Some(tab) = self.tabs.get_mut(ix) {
                    tab.mode = Mode::Source;
                    if let Some(s) = tab.source.clone() {
                        s.update(cx, |s, cx| s.goto(line.unwrap_or(1), 1, window, cx));
                    }
                }
            }
            Mode::Source => {
                let line = tab.source.as_ref().map(|s| s.read(cx).cursor_line(cx));
                if let Some(tab) = self.tabs.get_mut(ix) {
                    tab.mode = Mode::Rendered;
                }
                self.focus.focus(window, cx);
                if let Some(line) = line.filter(|_| !page) {
                    self.go(ix, Goto::Line(line), window, cx);
                }
            }
        }
        self.hover = Hover::default();
        cx.notify();
    }

    /// The line of the current context in the active tab.
    fn context_line(&mut self, cx: &App) -> Option<u32> {
        let ix = self.active;
        let doc = self.doc(ix, cx)?;
        let tab = self.tabs.get(ix)?;
        match tab.mode {
            Mode::Rendered => Some(
                tab.current
                    .and_then(|b| doc.blocks.get(b))
                    .map_or(1, |b| b.line),
            ),
            Mode::Source => tab.source.as_ref().map(|s| s.read(cx).cursor_line(cx)),
        }
    }

    /// What the person is looking at, as `(label, path:line)` (TERM-4): the what under the
    /// cursor in an open file, or the issue that is being fixed.
    pub fn context(&mut self, cx: &App) -> Option<(String, String)> {
        if self.dock_tab == DockTab::Issues
            && let Some(ix) = self.selected_issue
        {
            let i = self.project(cx)?.ws.graph().issues.get(ix)?;
            return Some((
                format!("{} {}", i.code.as_str(), i.ids.first().map_or("", |s| s)),
                format!("{}:{}", i.file, i.pos.line),
            ));
        }
        match self.view {
            View::Read => {
                let ix = self.active;
                let path = self.tabs.get(ix)?.path.clone();
                let line = self.context_line(cx)?;
                let p = self.project(cx)?;
                let id =
                    p.ws.graph()
                        .nodes
                        .iter()
                        .filter(|n| *n.file == *path && n.kind == plumb_core::NodeKind::Spec)
                        .filter_map(|n| Some((n, n.span?)))
                        .find(|(_, s)| crate::present::span_has_line(s, line))
                        .map(|(n, s)| (n.id.to_string(), s.line));
                Some(match id {
                    Some((id, l)) => (id, format!("{path}:{l}")),
                    None => (
                        path.rsplit('/').next().unwrap_or(&path).to_owned(),
                        format!("{path}:{line}"),
                    ),
                })
            }
            View::Project | View::Board | View::Agents => None,
        }
    }

    pub fn close_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.tabs.len() {
            self.tabs.remove(ix);
            if self.active >= self.tabs.len() {
                self.active = self.tabs.len().saturating_sub(1);
            } else if self.active > ix {
                self.active -= 1;
            }
            self.hover = Hover::default();
            cx.notify();
        }
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if let Some(s) = tab.source.clone() {
            let res = s.update(cx, |s, cx| s.save(window, cx));
            self.notice = res.err();
            cx.notify();
        }
    }

    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.hover = Hover::default();
        if view == View::Agents {
            self.watch_agents(cx);
        }
        self.watch_board(cx);
        if view == View::Project {
            self.overview.open();
            self.show_open_page(cx);
        }
        cx.notify();
    }

    /// What the buttons and the keys do: the keyboard goes along. What had it may not be on screen
    /// any more, and then no key would do anything.
    pub fn switch_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.set_view(view, cx);
        self.focus_view(window, cx);
    }

    fn open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(root) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.open_project(root, window, cx));
            }
        })
        .detach();
    }

    fn quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let q = cx.new(|cx| QuickOpen::new(project, window, cx));
        self._subs.push(
            cx.subscribe_in(&q, window, |this, _, ev: &QuickOpenEvent, window, cx| {
                this.quick = None;
                match ev {
                    // A feature opens as its page; a file or a spec as what is written there.
                    QuickOpenEvent::Open(_, Goto::Id(id)) if this.is_feature(id, cx) => {
                        this.open_page(id, window, cx)
                    }
                    QuickOpenEvent::Open(path, goto) => this.open(path, goto.clone(), window, cx),
                    QuickOpenEvent::Dismiss => this.focus.focus(window, cx),
                }
                cx.notify();
            }),
        );
        self.quick = Some(q);
        cx.notify();
    }

    pub fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focused_terminal = self.terminals.is_focused(window, cx);
        if self.dock_tab == DockTab::Terminal && focused_terminal {
            // Pressed again: back to where focus was (TERM-3).
            if let Some(f) = self.focus_before_terminal.take() {
                f.focus(window, cx);
            } else {
                self.focus.focus(window, cx);
            }
        } else {
            self.focus_before_terminal = window.focused(cx);
            self.show_terminal(window, cx);
            self.terminals.focus(window, cx);
        }
        cx.notify();
    }

    fn show_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dock_tab = DockTab::Terminal;
        self.terminal_shows = true;
        self.ensure_terminal(window, cx);
    }

    /// ⌘⇧I and "Send to terminal": types `path:line` at the prompt, never Enter (TERM-4, READ-4).
    pub fn type_in_terminal(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show_terminal(window, cx);
        self.terminals.type_text(text, cx);
        self.terminals.focus(window, cx);
        cx.notify();
    }
}

impl Render for Plumb {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        self.sync_previews(cx);
        let body = if self.project.is_some() {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .when(!self.view.is_whole(), |d| {
                    d.child(self.render_project_panel(window, cx))
                })
                .child(self.render_main(window, cx))
                .when(self.dock_shows(), |d| d.child(self.render_dock(window, cx)))
                .into_any_element()
        } else {
            self.render_welcome(cx).into_any_element()
        };
        div()
            .id("plumb")
            .key_context("Plumb")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg_app)
            .text_color(t.text)
            .font_family(t.ui_font.clone())
            .text_size(px(13.))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" && this.beside() {
                    if this.page.open.is_some() {
                        this.close_page(cx);
                    } else if this.desk.away.open {
                        this.close_away(cx);
                    } else {
                        return;
                    }
                    this.focus_view(w, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenFolder, w, cx| this.open_folder(w, cx)))
            .on_action(cx.listener(|this, _: &QuickOpenFile, w, cx| this.quick_open(w, cx)))
            .on_action(cx.listener(|this, _: &ToggleSource, w, cx| this.toggle_source(w, cx)))
            .on_action(cx.listener(|this, _: &NewIdea, w, cx| this.new_idea(w, cx)))
            .on_action(
                cx.listener(|this, _: &ShowProject, w, cx| this.switch_view(View::Project, w, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ShowBoard, w, cx| this.switch_view(View::Board, w, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ShowAgents, w, cx| this.switch_view(View::Agents, w, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleTerminal, w, cx| this.toggle_terminal(w, cx)))
            .on_action(cx.listener(|this, _: &NewTerminal, w, cx| {
                this.add_terminal(None, w, cx);
            }))
            .on_action(cx.listener(|this, _: &InsertContext, w, cx| {
                if let Some((_, place)) = this.context(cx) {
                    this.type_in_terminal(&place, w, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Save, w, cx| this.save(w, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, _, cx| {
                if this.view == View::Read {
                    this.close_tab(this.active, cx);
                }
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, w, cx| {
                if this.resizing_dock {
                    let width = f32::from(w.bounds().size.width - e.position.x);
                    this.dock_width =
                        plumb_ui::tokens::size::dock_width(width, f32::from(w.bounds().size.width));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.resizing_dock {
                        this.resizing_dock = false;
                        cx.notify();
                    }
                }),
            )
            .child(self.render_top_bar(window, cx))
            .child(body)
            .child(self.render_status_bar(cx))
            .children(self.quick.clone().map(|q| {
                deferred(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .flex()
                        .justify_center()
                        .pt(px(80.))
                        .child(q),
                )
                .with_priority(2)
            }))
            .children(self.render_hover_card(window, cx))
            .children(self.render_menu(cx))
    }
}
