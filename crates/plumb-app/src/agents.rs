//! The Agents view: the agents on the left with what each has in hand, and one agent's page with
//! what it may use, where a click changes it, and what it never does (AGENTS-1..4). It looks like
//! `design/factory/agents-builder.png` (LOOK-1).
//!
//! Everything comes from `plumb-run`, read in the background from the same files as `plumb runs`
//! and from `main`, so the screen shows what the next run would be given.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::model::{AgentData, Stage};
use plumb_run::Store;
use plumb_run::agent::Agent;
use plumb_run::board::Card;
use plumb_run::crew::{self, Change, Crew, Doing};
use plumb_ui::{Check, MenuItem, Select, board as ui, mono, theme};

use crate::app::{Plumb, View};
use crate::board::{cards, few, hold};
use crate::menus::Cmd;
use crate::present::FEATURE;

/// How often it looks at the runs while it's on screen.
const LOOK: Duration = Duration::from_secs(1);
/// The models to pick from, by the names that always mean the newest one.
const MODELS: [&str; 4] = ["haiku", "sonnet", "opus", "fable"];
/// The jobs from the top of the list down.
const ORDER: [&str; 4] = ["master", "shaper", "builder", "validator"];
const TIMES: [&str; 6] = ["15m", "30m", "45m", "1h", "2h", "4h"];

#[derive(Default)]
pub struct Agents {
    store: Option<Arc<Store>>,
    crew: Option<Rc<Crew>>,
    now: Vec<(&'static str, Doing)>,
    /// Why the last look failed.
    unread: Option<String>,
    /// Why the last change wasn't made.
    refused: Option<String>,
    pub selected: usize,
    /// A change is being committed. Another click waits for it.
    saving: bool,
    task: Option<Task<()>>,
}

struct Seen {
    store: Arc<Store>,
    /// None when `main` hasn't moved since the last look.
    crew: Option<Crew>,
    now: Vec<(&'static str, Doing)>,
}

pub(crate) fn open(root: &Path) -> Result<Store, String> {
    // A test never reads or writes the person's own runs.
    if cfg!(test) {
        return Store::open_in(root, &root.with_extension("state"));
    }
    Store::open(root)
}

fn look(root: &Path, store: Option<Arc<Store>>, had: Option<&str>) -> Result<Seen, String> {
    let store = match store {
        Some(s) => s,
        None => Arc::new(open(root)?),
    };
    let crew = if had == Some(&*crew::at(&store)?) {
        None
    } else {
        Some(crew::crew(&store)?)
    };
    Ok(Seen {
        now: crew::now(&store),
        crew,
        store,
    })
}

impl Plumb {
    /// Looks now, and again each second while the view is open.
    pub fn watch_agents(&mut self, cx: &mut Context<Self>) {
        self.agents.task = Some(cx.spawn(async move |this, cx| {
            loop {
                let asked = this.update(cx, |this, cx| {
                    let a = &this.agents;
                    let root = this.project(cx)?.root.clone();
                    let had = a.crew.as_ref().map(|c| c.at.clone());
                    Some((root, a.store.clone(), had))
                });
                let Ok(Some((root, store, had))) = asked else {
                    return;
                };
                let seen = cx
                    .background_executor()
                    .spawn(async move { look(&root, store, had.as_deref()) })
                    .await;
                let open = this.update(cx, |this, cx| {
                    this.agents_seen(seen, cx);
                    this.view == View::Agents
                });
                if !open.unwrap_or(false) {
                    return;
                }
                cx.background_executor().timer(LOOK).await;
            }
        }));
    }

    fn agents_seen(&mut self, seen: Result<Seen, String>, cx: &mut Context<Self>) {
        let a = &mut self.agents;
        match seen {
            Ok(seen) => {
                a.store = Some(seen.store);
                a.unread = None;
                if let Some(c) = seen.crew {
                    a.crew = Some(Rc::new(c));
                }
                a.now = seen.now;
            }
            Err(e) => a.unread = Some(e),
        }
        cx.notify();
    }

    /// Changes one thing about an agent and commits it on `main` (AGENTS-2), then shows what is
    /// there now.
    pub fn set_up_agent(&mut self, job: &str, change: Change, cx: &mut Context<Self>) {
        let Some(store) = self.agents.store.clone().filter(|_| !self.agents.saving) else {
            return;
        };
        self.agents.saving = true;
        let job = job.to_owned();
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { crew::set_up(&store, &job, &change) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.agents.saving = false;
                this.agents.refused = done.err();
                this.watch_agents(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn render_agents(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(crew) = self.agents.crew.clone() else {
            let why = self.agents.unread.clone();
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(t.text_muted)
                .child(why.unwrap_or_else(|| "Reading the agents…".into()))
                .into_any_element();
        };
        let mut rows: Vec<(usize, &Agent)> = crew.agents.iter().enumerate().collect();
        // As the work goes: what may start, then who builds it, then who checks it.
        rows.sort_by_key(|(_, a)| ORDER.iter().position(|j| *j == a.job));
        let rows: Vec<AnyElement> = rows
            .into_iter()
            .map(|(i, a)| self.agent_row(i, a, cx))
            .collect();
        // The list has 300 px and the page 560; of what is left the page takes three quarters.
        let share = |of: f32, least: f32| {
            let mut d = div();
            d.style().flex_grow = Some(of);
            d.flex_basis(px(least)).min_w_0().h_full()
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                share(1., 300.)
                    .id("agents")
                    .overflow_y_scroll()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .bg(t.bg_panel)
                    .border_r_1()
                    .border_color(t.border)
                    .children(rows),
            )
            .child(
                share(3., 560.)
                    .id("agent-page")
                    .overflow_y_scroll()
                    .pt(px(20.))
                    .px(px(28.))
                    .pb(px(40.))
                    .child(self.agent_page(&crew, cx)),
            )
            .into_any_element()
    }

    /// What this agent has in hand now.
    fn in_hand(&self, job: &str) -> Vec<&Doing> {
        let now = self.agents.now.iter().filter(|(j, _)| *j == job);
        now.map(|(_, d)| d).collect()
    }

    /// The features that may start, and the ones that wait.
    fn may_run(&self) -> (&[Card], &[Card]) {
        let columns = self.board.known().map_or(&[][..], |(_, c)| c);
        (cards(columns, Stage::Ready), cards(columns, Stage::Decided))
    }

    /// The features an agent has, or what the Master sees, in a few words. None when it's free.
    fn busy_with(&self, job: &str) -> Option<String> {
        let has: Vec<String> = self
            .in_hand(job)
            .iter()
            .map(|d| d.feature.clone())
            .collect();
        if !has.is_empty() {
            return Some(few(&has));
        }
        let (ready, held) = self.may_run();
        (job == "master" && ready.len() + held.len() > 0)
            .then(|| format!("{} can run, {} on hold", ready.len(), held.len()))
    }

    fn agent_row(&self, i: usize, a: &Agent, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let id = format!("agent-{}", a.job);
        let hover = t.bg_hover_row;
        let busy = self.busy_with(&a.job);
        let dot = div()
            .flex_none()
            .size(px(10.))
            .mt(px(5.))
            .rounded(px(5.))
            .border_2();
        let dot = match busy {
            Some(_) => dot.border_color(t.accent).bg(t.accent),
            None => dot.border_color(t.text_muted),
        };
        let says = busy.unwrap_or_else(|| "Free".into());
        let shown = format!("{id}: {says}");
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id)
            .flex()
            .flex_none()
            .gap(px(12.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(4.))
            .text_size(px(13.))
            .line_height(relative(1.45))
            .cursor_pointer()
            .map(|d| {
                if self.agents.selected == i {
                    d.bg(t.bg_selected)
                } else {
                    d.hover(move |s| s.bg(hover))
                }
            })
            .child(dot)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crew::title(&a.job)),
                    )
                    .child(
                        div()
                            .debug_selector(move || shown)
                            .text_size(px(12.))
                            .text_color(t.text_soft)
                            .truncate()
                            .child(says),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.agents.selected = i;
                this.agents.refused = None;
                cx.notify();
            }))
            .into_any_element()
    }

    /// One agent: what it does now, and what it may use. Each choice is one change, made when
    /// it's clicked.
    fn agent_page(&self, crew: &Crew, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(a) = crew.agents.get(self.agents.selected) else {
            return div().into_any_element();
        };
        let me = cx.entity().downgrade();
        let check = |kind: &str, name: &str, on: bool, change: Change| {
            let (me, job) = (me.clone(), a.job.clone());
            Check::new(format!("{kind}-{name}"), name.to_owned(), on).on_click(move |_, _, cx| {
                let _ = me.update(cx, |this, cx| this.set_up_agent(&job, change.clone(), cx));
            })
        };
        // Claude's own tools. `Skill` isn't here: an agent has it when it has a skill.
        let tools = AgentData::TOOLS.iter().filter(|t| **t != "Skill");
        let tools = tools.map(|tool| {
            let on = a.tools.iter().any(|x| x == tool);
            let change = Change::Tool((*tool).to_owned(), !on);
            div()
                .w(relative(0.166))
                .min_w(px(136.))
                .child(check("tool", tool, on, change))
        });
        let line = || div().border_t_1().border_color(t.border);
        let skills = crew.skills.iter().map(|s| {
            let on = a.has_skill(&s.name);
            let change = Change::Skill(s.name.clone(), !on);
            line().child(check("skill", &s.name, on, change).note(s.about.clone()))
        });
        let servers = crew.servers.iter().flatten().map(|s| {
            let on = a.servers.contains(&s.name);
            let change = Change::Server(s.name.clone(), !on);
            line().child(check("server", &s.name, on, change).note(s.about.clone()))
        });
        let none = |s: &str| {
            let text = div().px(px(4.)).py(px(8.)).text_color(t.text_quiet);
            line().child(text.child(s.to_owned()))
        };
        let no_skill = (crew.skills.is_empty())
            .then(|| none("The repo has none. They go in .claude/skills/."));
        let no_server = match &crew.servers {
            Err(e) => Some(none(e).text_color(t.warn)),
            Ok(l) if l.is_empty() => Some(none("The repo has none. They go in .mcp.json.")),
            Ok(_) => None,
        };
        let part = |name: &str| {
            let head = heading(name).mb(px(4.));
            div().flex().flex_col().gap(px(4.)).child(head)
        };
        let says = |name: &'static str, text: Vec<&'static str>| {
            div()
                .debug_selector(move || name.to_lowercase())
                .flex_1()
                .min_w(px(240.))
                .child(heading(name).mb(px(6.)))
                .children(text.into_iter().map(|l| {
                    div()
                        // With its words, so a test can tell that they are shown.
                        .debug_selector(move || l.into())
                        .text_color(t.text_soft)
                        .child(l)
                }))
        };
        let wrong = [&self.agents.unread, &self.agents.refused];
        let wrong = wrong.into_iter().flatten();
        div()
            .max_w(px(820.))
            .flex()
            .flex_col()
            .gap(px(22.))
            .text_size(px(13.))
            .line_height(relative(1.5))
            .child(self.agent_head(a, crew, cx))
            .children(wrong.map(|e| div().text_color(t.warn).child(e.clone())))
            .children(self.agent_work(a, cx))
            .child(part("Skills").children(no_skill).children(skills))
            .child(
                part("Tools it can use (MCP)")
                    .children(no_server)
                    .children(servers),
            )
            .child(
                part("Claude’s own tools")
                    .child(line().pt(px(4.)).flex().flex_wrap().children(tools)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(32.))
                    .gap_y(px(20.))
                    .child(says("May change", vec![a.may()]))
                    .child(says("Must never", a.never().to_vec()))
                    .child(says("Stops and asks when", vec![a.asks()])),
            )
            .into_any_element()
    }

    /// Its name, its job and its file, with what is picked out of several beside them.
    fn agent_head(&self, a: &Agent, crew: &Crew, cx: &mut Context<Self>) -> Div {
        let t = theme(cx).clone();
        let model = a.model.as_deref();
        let mut models: Vec<Option<&str>> = vec![None];
        models.extend(MODELS.map(Some));
        if !models.contains(&model) {
            models.push(model);
        }
        // The names that mean the newest one are written like names.
        let name = |m: Option<&str>| match m {
            None => "Default".to_owned(),
            Some(m) if MODELS.contains(&m) => crew::title(m),
            Some(m) => m.to_owned(),
        };
        let models = models.into_iter().map(|m| {
            let change = Change::Model(m.map(str::to_owned));
            (name(m), m == model, change)
        });
        let is = |s: &str| AgentData::seconds(s) == Some(a.seconds);
        let mut times: Vec<(String, bool, Change)> = TIMES
            .iter()
            .map(|s| {
                let long = AgentData::seconds(s).map_or_else(String::new, crew::time);
                (long, is(s), Change::Time((*s).to_owned()))
            })
            .collect();
        if !TIMES.iter().any(|s| is(s)) {
            // A time that was written by hand is shown too. A click on it changes nothing.
            let same = Change::Time(format!("{}m", a.seconds / 60));
            times.push((crew::time(a.seconds), true, same));
        }
        let path = crew.files.get(self.agents.selected).cloned().flatten();
        let path = path.unwrap_or_else(|| "No file yet. The first change makes it.".into());
        div()
            .flex()
            .items_end()
            .gap(px(14.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .mr(px(10.))
                    .child(
                        div()
                            .font_family(t.prose_font.clone())
                            .text_size(px(16.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crew::title(&a.job)),
                    )
                    .child(div().mt(px(4.)).text_color(t.text_soft).child(a.does()))
                    .child(
                        mono(path, cx)
                            .text_color(t.text_quiet)
                            .line_height(relative(1.75)),
                    ),
            )
            .child(self.pick_one("Time limit", &a.job, times, cx))
            .child(self.pick_one("Model", &a.job, models.collect(), cx))
    }

    /// One setting out of several, each with the change that picks it.
    fn pick_one(
        &self,
        label: &'static str,
        job: &str,
        all: Vec<(String, bool, Change)>,
        cx: &mut Context<Self>,
    ) -> Select {
        let picked = all.iter().position(|(_, on, _)| *on);
        let value = picked.and_then(|i| all.get(i)).map(|(n, ..)| n.clone());
        let me = cx.entity().downgrade();
        let job = job.to_owned();
        Select::new(label, value.unwrap_or_default()).on_open(move |at, w, cx| {
            let items = all.iter().map(|(name, on, change)| {
                // The one that is already picked makes no change.
                let cmd = match on {
                    true => Cmd::Nothing,
                    false => Cmd::SetUp(job.clone(), change.clone()),
                };
                (MenuItem::new(name.clone()), cmd)
            });
            let _ = me.update(cx, |this, cx| {
                this.show_menu(at, items.collect(), w, cx);
                if let Some(m) = &mut this.menu {
                    m.highlight = picked;
                }
            });
        })
    }

    /// What it has in hand, in the words of `plumb runs`. The Master's page has what may start
    /// and what is on hold too.
    fn agent_work(&self, a: &Agent, cx: &Context<Self>) -> Vec<Div> {
        let t = theme(cx);
        let title = |id: &str| {
            let p = self.project(cx);
            let n = p.and_then(|p| p.ws.graph().node(id));
            n.and_then(|n| n.title.clone()).unwrap_or_default()
        };
        let part = |name: &str| div().flex().flex_col().gap(px(8.)).child(heading(name));
        let mut out = Vec::new();
        let now = self.in_hand(&a.job);
        let (ready, held) = self.may_run();
        let master = a.job == "master";
        if !now.is_empty() || !master || ready.len() + held.len() == 0 {
            let nothing = now.is_empty().then(|| {
                div()
                    .debug_selector(|| "works on nothing".into())
                    .text_color(t.text_quiet)
                    .child("Nothing now.")
            });
            let all = now.into_iter().map(|d| {
                ui::work(
                    d.feature.clone(),
                    FEATURE,
                    title(&d.feature),
                    doing(d),
                    false,
                    cx,
                )
            });
            out.push(part("Working on").children(nothing).children(all));
        }
        if master && ready.len() + held.len() > 0 {
            let one = |c: &Card, says: String, good: bool| {
                ui::work(c.id.to_string(), FEATURE, c.title.clone(), says, good, cx)
            };
            let ready = ready
                .iter()
                .map(|c| one(c, format!("Can run. {}.", c.says), true));
            let held = held
                .iter()
                .map(|c| one(c, format!("On hold: {}.", hold(c)), false));
            out.push(part("What may run").children(ready).children(held));
        }
        out
    }
}

fn heading(text: &str) -> Div {
    div()
        .flex_none()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.to_owned())
}

/// The line of `plumb runs`, after the feature.
fn doing(d: &Doing) -> String {
    // A picture for a check must be the same each time (SHOTS-1), and the time never is.
    if cfg!(feature = "shot") && std::env::var_os("PLUMB_STILL").is_some() {
        return d.is.clone();
    }
    format!("{} · {}", d.is, crew::time(d.seconds))
}

#[cfg(test)]
mod tests {
    // By name: all of gpui's would bring its own `test` with it.
    use super::{AgentData, LOOK, Plumb, View, open};
    use crate::testing::{self, app, at, git, run, settle, stages};
    use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
    use plumb_run::{Phase, Question, State};
    use std::path::{Path, PathBuf};

    const FILE: &str = "intent/agents/b.md";
    const FILES: [(&str, &str); 4] = [
        (
            FILE,
            "---\nid: B\njob: builder\nmodel: haiku\ntools: [Read, Bash, WebSearch]\ntime: 90m\n---\n\n# B\n",
        ),
        (
            ".claude/skills/release/SKILL.md",
            "---\nname: release\ndescription: Cut a release.\n---\n",
        ),
        (
            ".claude/skills/wording/SKILL.md",
            "---\nname: wording\ndescription: Plain words.\n---\n",
        ),
        (
            ".mcp.json",
            "{\"mcpServers\": {\"docs\": {\"command\": \"docs\"}}}",
        ),
    ];

    /// A repo with a Builder, two skills and a server.
    fn repo(name: &str) -> PathBuf {
        testing::repo(&format!("agents-{name}"), &FILES)
    }

    fn click(cx: &mut VisualTestContext, what: &'static str) {
        let at = cx.debug_bounds(what).unwrap_or_else(|| panic!("no {what}"));
        cx.simulate_click(at.center(), Modifiers::default());
        settle(cx);
    }

    /// The app on the Agents view, in a window where a whole page is in view.
    fn agents<'a>(
        root: &Path,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Plumb>, &'a mut VisualTestContext) {
        let (app, cx) = app(root, View::Agents, cx);
        cx.simulate_resize(size(px(1440.), px(1400.)));
        settle(cx);
        (app, cx)
    }

    /// Whether these words are on the screen.
    fn shows(cx: &mut VisualTestContext, what: &str) -> bool {
        at(cx, what).is_some_and(|b| b.size.height > px(0.))
    }

    /// The tools, skills or servers that are on, on the page that is open.
    fn on(cx: &mut VisualTestContext, kind: &str, all: &[&str]) -> Vec<String> {
        let is = |cx: &mut VisualTestContext, name: &str, state: &str| {
            shows(cx, &format!("{kind}-{name} is {state}"))
        };
        all.iter()
            .filter(|n| {
                assert!(is(cx, n, "on") || is(cx, n, "off"), "no {kind} {n}");
                is(cx, n, "on")
            })
            .map(|n| (*n).to_owned())
            .collect()
    }

    fn tools(cx: &mut VisualTestContext) -> Vec<String> {
        let all: Vec<&str> = AgentData::TOOLS
            .into_iter()
            .filter(|t| *t != "Skill")
            .collect();
        on(cx, "tool", &all)
    }

    /// Picks one of several in the menu that the field opens.
    fn pick(cx: &mut VisualTestContext, field: &'static str, item: &'static str) {
        click(cx, field);
        click(cx, item);
    }

    /// The lines the last commit took out of the Builder's file and put in.
    fn last_change(root: &Path) -> Vec<String> {
        git(root, &["show", "-U0", "--format=", "main", "--", FILE])
            .lines()
            .filter(|l| l.starts_with(['+', '-']) && !l.starts_with("+++") && !l.starts_with("---"))
            .map(str::to_owned)
            .collect()
    }

    const NONE: [&str; 0] = [];

    /// AGENTS-1, the screen. That it's the same as `plumb runs` is checked in plumb-cli.
    #[gpui_kit::test]
    fn agents_are_listed(cx: &mut TestAppContext) {
        let root = repo("listed");
        let (_, cx) = agents(&root, cx);
        // One row for each, as the work goes.
        let rows = ["agent-master", "agent-builder", "agent-validator"];
        let tops = rows.map(|r| at(cx, r).unwrap_or_else(|| panic!("no {r}")).top());
        assert!(tops.is_sorted(), "{tops:?}");
        for row in rows {
            assert!(shows(cx, &format!("{row}: Free")), "{row}");
        }

        // The Builder's page is open, with its file's settings.
        assert!(shows(cx, "Model: Haiku"));
        assert!(shows(cx, "Time limit: 1 h 30 min"));
        assert_eq!(tools(cx), ["Read", "Bash", "WebSearch"]);
        assert!(shows(cx, "works on nothing"));
        assert!(shows(
            cx,
            "Change a spec you agreed, its check or the ledger"
        ));
        // The Validator has no file, and the settings it has anyway.
        click(cx, "agent-validator");
        assert!(shows(cx, "Model: Default"));
        assert!(shows(cx, "Time limit: 2 h 00 min"));
        assert_eq!(tools(cx), ["Read", "Glob", "Grep"]);
        click(cx, "agent-master");
        assert!(shows(cx, "Start what Plumb holds back"));

        // A run that changes while the screen is open is on it a second later, as in `plumb runs`.
        let run = run("CART", Phase::Build, State::Asks(Question::default()));
        open(&root).unwrap().save(&run).unwrap();
        cx.executor().advance_clock(LOOK);
        settle(cx);
        assert!(shows(cx, "agent-builder: CART"));
        assert!(shows(cx, "agent-validator: Free"));
        click(cx, "agent-builder");
        // Two lines of 13 px words, with room around them (LOOK-2).
        let row = at(cx, "work-CART: Asks you · 2 min").unwrap();
        assert!((row.size.height - px(55.)).abs() < px(1.), "{row:?}");
        click(cx, "agent-validator");
        assert!(!shows(cx, "work-CART: Asks you · 2 min"));

        // What it never does is there to read: a click on it changes nothing.
        let before = git(&root, &["rev-parse", "main"]);
        click(cx, "must never");
        assert_eq!(git(&root, &["rev-parse", "main"]), before);
        assert_eq!(git(&root, &["status", "--porcelain"]), "");
    }

    /// LOOK-1: the Master's row and page say what may run, in the board's own words.
    #[gpui_kit::test]
    fn master_shows_what_may_run(cx: &mut TestAppContext) {
        let root = stages("agents-master", |_| "G");
        let (_, cx) = agents(&root, cx);
        assert!(shows(cx, "agent-master: 2 can run, 3 on hold"));
        click(cx, "agent-master");
        for says in [
            "work-FIRST: Can run. Next to build.",
            "work-SECOND: Can run. Comes after FIRST.",
            "work-BLOCKED: On hold: waits for FIRST, TALK.",
            "work-HELD: On hold: it changes the same screen as FIRST.",
        ] {
            assert!(shows(cx, says), "{says}");
        }
    }

    /// AGENTS-2, the click. That the next run uses it is checked in plumb-cli.
    #[gpui_kit::test]
    fn set_up_an_agent(cx: &mut TestAppContext) {
        let root = repo("set-up");
        let (app, cx) = agents(&root, cx);
        click(cx, "tool-WebSearch");
        assert_eq!(
            last_change(&root),
            ["-tools: [Read, Bash, WebSearch]", "+tools: [Read, Bash]"]
        );
        assert_eq!(tools(cx), ["Read", "Bash"]);
        pick(cx, "select-Model", "item-Opus");
        assert_eq!(last_change(&root), ["-model: haiku", "+model: opus"]);
        assert!(shows(cx, "Model: Opus"));
        // The choice that is already made makes no commit.
        let before = git(&root, &["rev-parse", "main"]);
        pick(cx, "select-Time limit", "item-1 h 30 min");
        pick(cx, "select-Model", "item-Opus");
        assert_eq!(git(&root, &["rev-parse", "main"]), before);
        pick(cx, "select-Time limit", "item-45 min");
        assert_eq!(last_change(&root), ["-time: 90m", "+time: 45m"]);
        assert!(shows(cx, "Time limit: 45 min"));
        assert_eq!(git(&root, &["status", "--porcelain"]), "");

        // Another agent, by its row.
        click(cx, "agent-validator");
        click(cx, "tool-Grep");
        assert_eq!(tools(cx), ["Read", "Glob"]);
        click(cx, "agent-builder");
        assert_eq!(tools(cx), ["Read", "Bash"]);

        // A change that can't be made is said, and the screen shows what is still true.
        git(&root, &["checkout", "-q", "-b", "mine"]);
        click(cx, "agent-validator");
        click(cx, "tool-Glob");
        let why = app.read_with(cx, |app, _| app.agents.refused.clone());
        assert!(why.unwrap().contains("switch to main first"));
        assert_eq!(tools(cx), ["Read", "Glob"]);
    }

    /// AGENTS-3, the list and the click.
    #[gpui_kit::test]
    fn skills_are_per_agent(cx: &mut TestAppContext) {
        let root = repo("skills");
        let (_, cx) = agents(&root, cx);
        let skills = ["release", "wording"];
        // Each skill is on the page, with what it does written in its row.
        for (skill, about) in [
            ("skill-release", "skill-release: Cut a release."),
            ("skill-wording", "skill-wording: Plain words."),
        ] {
            let row = at(cx, skill).unwrap_or_else(|| panic!("no {skill}"));
            let words = at(cx, about).unwrap_or_else(|| panic!("it doesn't show “{about}”"));
            assert!(words.size.height > px(0.), "“{about}” is empty");
            assert!(row.contains(&words.center()), "“{about}” isn't in its row");
        }
        assert_eq!(on(cx, "skill", &skills), NONE);
        click(cx, "skill-wording");
        assert_eq!(last_change(&root), ["+skills: [wording]"]);
        assert_eq!(on(cx, "skill", &skills), ["wording"]);
        click(cx, "agent-validator");
        assert_eq!(on(cx, "skill", &skills), NONE);
        click(cx, "agent-builder");
        click(cx, "skill-wording");
        assert_eq!(last_change(&root), ["-skills: [wording]", "+skills: []"]);
    }

    /// AGENTS-4, the list and the click.
    #[gpui_kit::test]
    fn servers_are_per_agent(cx: &mut TestAppContext) {
        let root = repo("servers");
        let (_, cx) = agents(&root, cx);
        for agent in ["agent-master", "agent-validator", "agent-builder"] {
            click(cx, agent);
            assert_eq!(on(cx, "server", &["docs"]), NONE);
        }
        click(cx, "server-docs");
        assert_eq!(last_change(&root), ["+servers: [docs]"]);
        assert_eq!(on(cx, "server", &["docs"]), ["docs"]);
        click(cx, "agent-validator");
        assert_eq!(on(cx, "server", &["docs"]), NONE);
    }
}
