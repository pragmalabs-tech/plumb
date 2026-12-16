//! The Agents view: each agent with what it does now, what it may use and what it never does,
//! and the dock's Set up tab, where a click changes it (AGENTS-1..4).
//!
//! Everything comes from `plumb-run`, read in the background from the same files as `plumb runs`
//! and from `main`, so the screen shows what the next run would be given.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::model::AgentData;
use plumb_run::Store;
use plumb_run::agent::Agent;
use plumb_run::crew::{self, Change, Crew, Doing};
use plumb_ui::{Check, caption, id_label, theme};

use crate::app::{Plumb, View};

/// How often it looks at the runs while it's on screen.
const LOOK: Duration = Duration::from_secs(1);
/// The models to pick from, by the names that always mean the newest one.
const MODELS: [&str; 4] = ["haiku", "sonnet", "opus", "fable"];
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

fn open(root: &Path) -> Result<Store, String> {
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
    fn set_up_agent(&mut self, job: &str, change: Change, cx: &mut Context<Self>) {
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
        let rows: Vec<AnyElement> = crew
            .agents
            .iter()
            .enumerate()
            .map(|(i, a)| self.agent_row(i, a, &crew, cx))
            .collect();
        div()
            .id("agents")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }

    /// One agent: what it's for, then each fact on its own line.
    fn agent_row(&self, i: usize, a: &Agent, crew: &Crew, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let facts = facts(a, crew, &self.agents.now)
            .into_iter()
            .map(|(name, lines)| {
                let quiet = lines.is_empty() || name == "Never";
                let lines = lines.into_iter().map(|l| match l.split_once("  ") {
                    // A feature, and what happens to it.
                    Some((id, rest)) if name == "Now" => div()
                        .flex()
                        .gap(px(8.))
                        .child(id_label(id.to_owned(), cx))
                        .child(div().flex_1().min_w_0().child(rest.to_owned())),
                    _ => div().child(l),
                });
                div()
                    .flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .w(px(64.))
                            .flex_none()
                            .text_color(t.text_faint)
                            .child(name),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(if quiet { t.text_muted } else { t.text })
                            .when(lines.len() == 0, |d| d.child("None"))
                            .children(lines),
                    )
            });
        let id = format!("agent-{}", a.job);
        let hover = t.bg_hover_row;
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id)
            .flex()
            .flex_col()
            .gap(px(3.))
            .px(px(20.))
            .py(px(12.))
            .border_b_1()
            .border_color(t.border)
            .cursor_pointer()
            .map(|d| {
                if self.agents.selected == i {
                    d.bg(t.bg_hover_row)
                } else {
                    d.hover(move |s| s.bg(hover))
                }
            })
            .child(
                div()
                    .pb(px(3.))
                    .flex()
                    .items_baseline()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crew::title(&a.job)),
                    )
                    .child(div().text_color(t.text_muted).child(a.does())),
            )
            .children(facts)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.agents.selected = i;
                this.agents.refused = None;
                cx.notify();
            }))
            .into_any_element()
    }

    /// The dock's Set up tab. Each choice is one change, made when it's clicked.
    pub fn render_agent_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(crew) = self.agents.crew.clone() else {
            return div().into_any_element();
        };
        let Some(a) = crew.agents.get(self.agents.selected) else {
            return div().into_any_element();
        };
        let me = cx.entity().downgrade();
        // None is for the choice that is already made: a click on it changes nothing.
        let check = |kind: &str, name: &str, on: bool, change: Option<Change>| {
            let (me, job) = (me.clone(), a.job.clone());
            Check::new(format!("{kind}-{name}"), name.to_owned(), on).on_click(move |_, _, cx| {
                if let Some(change) = change.clone() {
                    let _ = me.update(cx, |this, cx| this.set_up_agent(&job, change, cx));
                }
            })
        };

        let model = a.model.as_deref();
        let mut models: Vec<Option<&str>> = vec![None];
        models.extend(MODELS.map(Some));
        if !models.contains(&model) {
            models.push(model);
        }
        let models = models.into_iter().map(|m| {
            let change = (m != model).then(|| Change::Model(m.map(str::to_owned)));
            check("model", m.unwrap_or("default"), m == model, change).round()
        });
        let is = |s: &str| AgentData::seconds(s) == Some(a.seconds);
        let times = TIMES.iter().map(|s| {
            let change = (!is(s)).then(|| Change::Time((*s).to_owned()));
            check("time", s, is(s), change).round()
        });
        // A time that was written by hand is shown too, so one is always picked.
        let own = (!TIMES.iter().any(|s| is(s)))
            .then(|| check("time", &crew::time(a.seconds), true, None).round());
        // `Skill` isn't here: an agent has it when it has a skill.
        let tools = AgentData::TOOLS.iter().filter(|t| **t != "Skill");
        let tools = tools.map(|tool| {
            let on = a.tools.iter().any(|x| x == tool);
            let change = Change::Tool((*tool).to_owned(), !on);
            div()
                .w(relative(0.5))
                .child(check("tool", tool, on, Some(change)))
        });
        let skills = crew.skills.iter().map(|s| {
            let on = a.has_skill(&s.name);
            let change = Change::Skill(s.name.clone(), !on);
            check("skill", &s.name, on, Some(change)).note(s.about.clone())
        });
        let servers = crew.servers.iter().flatten().map(|s| {
            let on = a.servers.contains(&s.name);
            let change = Change::Server(s.name.clone(), !on);
            check("server", &s.name, on, Some(change)).note(s.about.clone())
        });

        let part = |name: &str, body: Div| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(caption(name.to_owned(), cx))
                // The marks line up with the captions.
                .child(body.mx(px(-6.)))
        };
        let wrap = || div().flex().flex_wrap();
        let note = |s: String| div().px(px(6.)).text_color(t.text_muted).child(s);
        let no_skill = crew
            .skills
            .is_empty()
            .then(|| note("The repo has none in .claude/skills/.".into()));
        let no_server = match &crew.servers {
            Err(e) => Some(note(e.clone()).text_color(t.warn)),
            Ok(l) if l.is_empty() => Some(note("The repo has none in .mcp.json.".into())),
            Ok(_) => None,
        };
        let wrong = [&self.agents.unread, &self.agents.refused];
        div()
            .id("agent-panel")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crew::title(&a.job)),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(t.text_muted)
                            .child("A click is committed on main. The next run uses it."),
                    ),
            )
            .children(
                wrong
                    .into_iter()
                    .flatten()
                    .map(|e| div().text_color(t.warn).child(e.clone())),
            )
            .child(part("Model", wrap().children(models)))
            .child(part(
                "Time for a feature",
                wrap().children(times).children(own),
            ))
            .child(part("Tools", wrap().children(tools)))
            .child(part("Skills", div().children(no_skill).children(skills)))
            .child(part(
                "MCP servers",
                div().children(no_server).children(servers),
            ))
            .child(
                part(
                    "Never, and can't be changed",
                    div().children(a.never().iter().map(|n| note((*n).to_owned()))),
                )
                .debug_selector(|| "never".into()),
            )
            .into_any_element()
    }
}

/// What the screen says about one agent, with its lines. No line reads "None".
fn facts(
    a: &Agent,
    crew: &Crew,
    now: &[(&'static str, Doing)],
) -> Vec<(&'static str, Vec<String>)> {
    let list = |l: Vec<&str>| -> Vec<String> {
        let text = l.join(", ");
        (!text.is_empty()).then_some(text).into_iter().collect()
    };
    let now = now.iter().filter(|(job, _)| *job == a.job);
    let model = a.model.as_deref().unwrap_or("Claude Code's default");
    // A skill it has is listed with the skills.
    let tools = a.tools.iter().map(String::as_str).filter(|t| *t != "Skill");
    let skills = crew.skills.iter().map(|s| s.name.as_str());
    let servers = crew.servers.iter().flatten().map(|s| &s.name);
    let servers = servers.filter(|s| a.servers.contains(s));
    let time = format!("{} at most for a feature", crew::time(a.seconds));
    vec![
        ("Now", now.map(|(_, d)| doing(d)).collect()),
        ("Model", list(vec![model])),
        ("Tools", list(tools.collect())),
        ("Time", vec![time]),
        ("Skills", list(skills.filter(|s| a.has_skill(s)).collect())),
        ("Servers", list(servers.map(String::as_str).collect())),
        ("Never", a.never().iter().map(|n| (*n).to_owned()).collect()),
    ]
}

/// The line of `plumb runs`.
fn doing(d: &Doing) -> String {
    // A picture for a check must be the same each time (SHOTS-1), and the time never is.
    if cfg!(feature = "shot") && std::env::var_os("PLUMB_STILL").is_some() {
        return format!("{}  {}", d.feature, d.is);
    }
    d.to_string()
}

#[cfg(test)]
mod tests {
    // By name: all of gpui's would bring its own `test` with it.
    use super::{LOOK, Plumb, View, facts, open};
    use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext, px};
    use plumb_run::{Phase, Question, Run, State};
    use std::path::{Path, PathBuf};

    fn git(root: &Path, args: &[&str]) -> String {
        let mut git = std::process::Command::new("git");
        let out = git.arg("-C").arg(root).args(args).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "git {args:?}: {said}");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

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

    /// A repo with a Builder, two skills and a server, committed on `main`.
    fn repo(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plumb-agents-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("repo");
        for (path, text) in FILES {
            let p = root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let root = root.canonicalize().unwrap();
        git(&root, &["init", "-q", "--template=", "-b", "main"]);
        git(&root, &["config", "user.name", "Owner"]);
        git(&root, &["config", "user.email", "owner@example.com"]);
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", "Start"]);
        root
    }

    /// The app itself on that repo, with Agents open.
    fn app<'a>(
        root: &Path,
        cx: &'a mut TestAppContext,
    ) -> (Entity<Plumb>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            plumb_ui::theme::init(cx);
        });
        let root = root.to_owned();
        let (app, cx) = cx.add_window_view(|w, cx| Plumb::new(Some(root), w, cx));
        app.update(cx, |app, cx| app.set_view(View::Agents, cx));
        settle(cx);
        (app, cx)
    }

    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.refresh();
            let _ = w.draw(cx);
        });
    }

    fn click(cx: &mut VisualTestContext, what: &'static str) {
        let at = cx.debug_bounds(what).unwrap_or_else(|| panic!("no {what}"));
        cx.simulate_click(at.center(), Modifiers::default());
        settle(cx);
    }

    fn shown(app: &Entity<Plumb>, cx: &mut VisualTestContext, i: usize, what: &str) -> Vec<String> {
        app.read_with(cx, |app, _| {
            let crew = app.agents.crew.as_ref().unwrap();
            let all = facts(&crew.agents[i], crew, &app.agents.now);
            all.into_iter().find(|(n, _)| *n == what).unwrap().1
        })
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
        let (app, cx) = app(&root, cx);
        for row in ["agent-builder", "agent-validator", "agent-master"] {
            assert!(cx.debug_bounds(row).is_some(), "{row}");
        }
        assert_eq!(shown(&app, cx, 0, "Model"), ["haiku"]);
        assert_eq!(shown(&app, cx, 0, "Tools"), ["Read, Bash, WebSearch"]);
        assert_eq!(
            shown(&app, cx, 0, "Time"),
            ["1 h 30 min at most for a feature"]
        );
        assert_eq!(shown(&app, cx, 0, "Now"), NONE);
        assert_eq!(shown(&app, cx, 1, "Tools"), ["Read, Glob, Grep"]);
        assert_eq!(
            shown(&app, cx, 2, "Never")[0],
            "Start what Plumb holds back"
        );

        // A run that changes while the screen is open is on it a second later.
        let run = Run {
            feature: "CART".into(),
            title: "Cart".into(),
            n: 1,
            named: false,
            phase: Phase::Build,
            state: State::Asks(Question::default()),
            step: String::new(),
            base: String::new(),
            started: 0,
            worked: 125,
            since: None,
            heard: 0,
            limit_from: 0,
            session: None,
            tell: vec![],
            words: vec![],
            checked: String::new(),
            tries: vec![],
        };
        open(&root).unwrap().save(&run).unwrap();
        cx.executor().advance_clock(LOOK);
        settle(cx);
        assert_eq!(shown(&app, cx, 0, "Now"), ["CART  Asks you · 2 min"]);
        assert_eq!(shown(&app, cx, 1, "Now"), NONE);

        // What it never does is there to read: a click on it changes nothing.
        let before = git(&root, &["rev-parse", "main"]);
        click(cx, "never");
        assert_eq!(git(&root, &["rev-parse", "main"]), before);
        assert_eq!(git(&root, &["status", "--porcelain"]), "");
    }

    /// AGENTS-2, the click. That the next run uses it is checked in plumb-cli.
    #[gpui_kit::test]
    fn set_up_an_agent(cx: &mut TestAppContext) {
        let root = repo("set-up");
        let (app, cx) = app(&root, cx);
        click(cx, "tool-WebSearch");
        assert_eq!(
            last_change(&root),
            ["-tools: [Read, Bash, WebSearch]", "+tools: [Read, Bash]"]
        );
        assert_eq!(shown(&app, cx, 0, "Tools"), ["Read, Bash"]);
        click(cx, "model-opus");
        assert_eq!(last_change(&root), ["-model: haiku", "+model: opus"]);
        // The choice that is already made makes no commit.
        let before = git(&root, &["rev-parse", "main"]);
        click(cx, "time-1 h 30 min");
        click(cx, "model-opus");
        assert_eq!(git(&root, &["rev-parse", "main"]), before);
        click(cx, "time-45m");
        assert_eq!(last_change(&root), ["-time: 90m", "+time: 45m"]);
        assert_eq!(git(&root, &["status", "--porcelain"]), "");

        // Another agent, by its row.
        click(cx, "agent-validator");
        click(cx, "tool-Grep");
        assert_eq!(shown(&app, cx, 1, "Tools"), ["Read, Glob"]);
        assert_eq!(shown(&app, cx, 0, "Tools"), ["Read, Bash"]);

        // A change that can't be made is said, and the screen shows what is still true.
        git(&root, &["checkout", "-q", "-b", "mine"]);
        click(cx, "tool-Glob");
        let why = app.read_with(cx, |app, _| app.agents.refused.clone());
        assert!(why.unwrap().contains("switch to main first"));
        assert_eq!(shown(&app, cx, 1, "Tools"), ["Read, Glob"]);
    }

    /// AGENTS-3, the list and the click.
    #[gpui_kit::test]
    fn skills_are_per_agent(cx: &mut TestAppContext) {
        let root = repo("skills");
        let (app, cx) = app(&root, cx);
        // Each skill is on the Set up tab, with what it does written in its row.
        for (skill, about) in [
            ("skill-release", "skill-release: Cut a release."),
            ("skill-wording", "skill-wording: Plain words."),
        ] {
            let row = cx
                .debug_bounds(skill)
                .unwrap_or_else(|| panic!("no {skill}"));
            let words = cx
                .debug_bounds(about)
                .unwrap_or_else(|| panic!("the tab doesn't show “{about}”"));
            assert!(words.size.height > px(0.), "“{about}” is empty");
            assert!(row.contains(&words.center()), "“{about}” isn't in its row");
        }
        assert_eq!(shown(&app, cx, 0, "Skills"), NONE);
        click(cx, "skill-wording");
        assert_eq!(last_change(&root), ["+skills: [wording]"]);
        assert_eq!(shown(&app, cx, 0, "Skills"), ["wording"]);
        assert_eq!(shown(&app, cx, 1, "Skills"), NONE);
        click(cx, "skill-wording");
        assert_eq!(last_change(&root), ["-skills: [wording]", "+skills: []"]);
    }

    /// AGENTS-4, the list and the click.
    #[gpui_kit::test]
    fn servers_are_per_agent(cx: &mut TestAppContext) {
        let root = repo("servers");
        let (app, cx) = app(&root, cx);
        for i in 0..3 {
            assert_eq!(shown(&app, cx, i, "Servers"), NONE);
        }
        click(cx, "server-docs");
        assert_eq!(last_change(&root), ["+servers: [docs]"]);
        assert_eq!(shown(&app, cx, 0, "Servers"), ["docs"]);
        assert_eq!(shown(&app, cx, 1, "Servers"), NONE);
    }
}
