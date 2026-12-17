//! The list of issues, beside any screen (DESK-7), and Fix with Claude (M6). Prompts come from plumb-core `fixes`, which reads
//! docs/fix-guide.md, so the app, `plumb fix` and Claude all get the same words.
//! Plumb writes only an ignore comment under intent/, and never commits or pushes (FIX-8).

use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use plumb_core::model::Id;
use plumb_core::{Code, Graph, Issue};
use plumb_ui::{Button, Chip, caption, mono, theme};

use crate::app::{DockTab, Goto, Mode, Plumb};
use crate::project::Project;
use crate::spot::spot;

/// What identifies an issue across re-parses: indexes shift, these don't.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    code: Code,
    file: String,
    ids: Vec<Id>,
}

impl Key {
    fn of(i: &Issue) -> Self {
        Key {
            code: i.code,
            file: i.file.to_string(),
            ids: i.ids.clone(),
        }
    }
    /// `CODE FILE IDS` for `plumb still`, each shell-quoted.
    fn still_args(&self) -> String {
        let ids: Vec<&str> = self.ids.iter().map(|i| &**i).collect();
        let ids = if ids.is_empty() {
            "-".to_owned()
        } else {
            ids.join(",")
        };
        format!(
            "{} {} {}",
            self.code.as_str(),
            sh_quote(&self.file),
            sh_quote(&ids)
        )
    }

    fn find(&self, g: &Graph) -> Option<usize> {
        g.issues
            .iter()
            .position(|i| !i.ignored && Key::of(i) == *self)
    }
}

pub struct FixDraft {
    key: Key,
    line: u32,
    /// Context chips: the files that go with the prompt. Each can be removed.
    pub files: Vec<String>,
    /// The `@a @b` list as it is in the prompt, to swap when a chip is removed.
    files_line: String,
    prompt: Entity<TextareaState>,
    /// The issue is gone after a re-parse: fixed, or ignored.
    gone: bool,
    confirm_ignore: bool,
}

fn at_list(files: &[String]) -> String {
    files
        .iter()
        .map(|f| format!("@{f}"))
        .collect::<Vec<_>>()
        .join(" ")
}

impl FixDraft {
    /// The chips and prompt for an issue, read from the graph.
    fn content(issue: &Issue, g: &Graph) -> (Vec<String>, String) {
        let files = plumb_core::fixes::context_files(issue, g);
        let text = plumb_core::fixes::prompt(issue, g)
            .unwrap_or_else(|| format!("{}\nFiles: {}", issue.message, at_list(&files)));
        (files, text)
    }

    fn new(
        issue: &Issue,
        files: Vec<String>,
        text: String,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let prompt = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx);
            s.set_value(text, window, cx);
            s
        });
        FixDraft {
            key: Key::of(issue),
            line: issue.pos.line,
            files_line: at_list(&files),
            files,
            prompt,
            gone: false,
            confirm_ignore: false,
        }
    }

    /// After a parse: finds the issue again. `None` when it is gone (FIX-5).
    pub fn refresh(&mut self, p: &Project) -> Option<usize> {
        let g = p.ws.graph();
        let found = self.key.find(g);
        self.gone = found.is_none();
        if let Some(i) = found.and_then(|ix| g.issues.get(ix)) {
            self.line = i.pos.line;
        }
        found
    }

    fn text(&self, cx: &App) -> String {
        self.prompt.read(cx).value().to_string()
    }

    /// The prompt as sent: always ends with its file list (FIX-6).
    fn full_text(&self, cx: &App) -> String {
        let text = self.text(cx);
        let list = at_list(&self.files);
        if self.files.is_empty() || text.contains(&list) {
            text
        } else {
            format!("{}\nFiles: {list}", text.trim_end())
        }
    }

    fn branch(&self) -> String {
        let id = self
            .key
            .ids
            .first()
            .map(|i| i.to_string())
            .unwrap_or_else(|| {
                let name = self.key.file.rsplit('/').next().unwrap_or(&self.key.file);
                name.trim_end_matches(".md")
                    .trim_end_matches(".html")
                    .to_owned()
            });
        let id: String = id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        format!("intent/fix-{}-{id}", self.key.code.as_str())
    }
}

/// `'text'` for a POSIX shell.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The one place the `claude` command line is written (architecture §8.2). Claude may read
/// anything, edit only under intent/, and is refused commits and pushes; `dontAsk` refuses
/// whatever isn't allowed here instead of asking. `still` is the issue as `plumb still` takes
/// it (`CODE FILE IDS`): a Stop hook runs it, so Claude doesn't stop while the issue is still
/// reported (AGENT-3).
pub fn claude_command(branch: &str, prompt: &str, still: &str) -> String {
    let system = "You are fixing one issue in this repo's intent files. Edit only files under intent/. \
                  Never edit code, never commit, never push: the person reviews the diff and commits.";
    let hook = serde_json::json!({
        "hooks": { "Stop": [ { "hooks": [ { "type": "command", "command": format!("plumb still {still}") } ] } ] }
    });
    claude_line(branch, prompt, system, Some(&hook))
}

/// IDEAS-3: Claude proposes specs toward a goal, with exactly Fix with Claude's limits. There
/// is no issue to re-check, so no Stop hook.
pub fn ideas_command(branch: &str, prompt: &str) -> String {
    let system = "You are proposing new specs toward one goal in this repo's intent files. Edit only \
                  files under intent/. Never edit code, never commit, never push: the person reviews \
                  the diff and commits.";
    claude_line(branch, prompt, system, None)
}

/// The branch an ideas run works on: `intent/ideas-grow-orders`.
pub fn ideas_branch(goal: &str) -> String {
    let slug: String = goal
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("intent/ideas-{slug}")
}

fn claude_line(
    branch: &str,
    prompt: &str,
    system: &str,
    settings: Option<&serde_json::Value>,
) -> String {
    let allowed = [
        "Read",
        "Glob",
        "Grep",
        // Edit rules cover every file-editing tool, Write included; a Write(...) rule is
        // ignored by Claude Code and only prints a warning.
        "Edit(intent/**)",
        "Bash(git status:*)",
        "Bash(git diff:*)",
        "Bash(plumb lint:*)",
        "Bash(plumb fix:*)",
        "Bash(plumb show:*)",
        "Bash(plumb next-id:*)",
        "Bash(plumb brief:*)",
    ];
    let denied = ["Bash(git commit:*)", "Bash(git push:*)"];
    let b = sh_quote(branch);
    let settings = settings.map_or(String::new(), |s| {
        format!(" --settings {}", sh_quote(&s.to_string()))
    });
    format!(
        "{{ git switch -c {b} 2>/dev/null || git switch {b}; }} && claude {} --permission-mode dontAsk --append-system-prompt {} --allowedTools {} --disallowedTools {}{settings}\r",
        sh_quote(prompt),
        sh_quote(system),
        sh_quote(&allowed.join(",")),
        sh_quote(&denied.join(",")),
    )
}

/// A group header's words for each code.
fn code_title(c: Code) -> &'static str {
    match c {
        Code::Parse => "Can't be read",
        Code::DuplicateId => "Duplicate IDs",
        Code::BrokenLink => "Broken links",
        Code::Clash => "Clashes between specs",
        Code::MissingDoneWhen => "No Done when",
        Code::NeedsDesign => "Needs a design",
        Code::SaysHow => "Says how, not what a user gets",
        Code::OrphanDesign => "Designs nothing points to",
        Code::OrphanGoal => "Goals with nothing serving them",
        Code::SourceChanged => "Rule source changed",
        Code::NoEvidence => "Status without evidence",
        Code::UnknownStatus => "Unknown statuses",
        Code::RetiredLinked => "Links to retired specs",
        Code::NeedsLater => "Needs something later",
        Code::UnfollowedRule => "Rules nothing follows",
        Code::OldLayout => "Old layout",
        Code::OpenDecision => "Open decisions",
        Code::NoVision => "No vision",
        Code::UnwrittenVision => "Vision not written yet",
        Code::NoMission => "Goals with no mission",
        Code::OrphanMission => "Missions with no goal",
        Code::BadCheck => "Checks that can't be read",
        Code::NoCheck => "Agreed with no check",
        Code::NeedsCircle => "Features that need each other",
        Code::BadAgent => "Agents with a setting that isn't known",
    }
}

impl Plumb {
    pub fn select_issue(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.project(cx) else { return };
        let g = p.ws.graph();
        let Some(issue) = g.issues.get(ix).cloned() else {
            return;
        };
        let (files, text) = FixDraft::content(&issue, g);
        let draft = FixDraft::new(&issue, files, text, window, cx);
        self.selected_issue = Some(ix);
        self.fix = Some(draft);
        (self.dock_tab, self.issues_show) = (DockTab::Issues, true);
        cx.notify();
    }

    /// The whole list, or a file's part of it, beside the screen that shows.
    pub fn show_issues(&mut self, file: Option<String>, cx: &mut Context<Self>) {
        self.issue_filter = file;
        (self.fix, self.selected_issue) = (None, None);
        (self.dock_tab, self.issues_show) = (DockTab::Issues, true);
        cx.notify();
    }

    /// The count at the bottom of every screen: opens the whole list, and closes it again.
    pub fn toggle_issues(&mut self, cx: &mut Context<Self>) {
        let whole = self.fix.is_none() && self.issue_filter.is_none();
        if self.dock_tab == DockTab::Issues && whole {
            self.close_dock_tab(DockTab::Issues, cx);
        } else {
            self.show_issues(None, cx);
        }
    }

    /// Opens an issue's place: its line in the file. A design opens in Source, where lines are.
    pub fn open_issue(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let issue = self
            .project(cx)
            .and_then(|p| p.ws.graph().issues.get(ix).cloned());
        let Some(issue) = issue else { return };
        let line = Goto::Line(issue.pos.line);
        self.open_tab(&issue.file, line.clone(), window, cx);
        let rendered = |t: &crate::app::Tab| t.mode == Mode::Rendered;
        if !issue.file.ends_with(".md") && self.tabs.get(self.active).is_some_and(rendered) {
            self.toggle_source(window, cx);
            self.go(self.active, line, window, cx);
        }
        if self.fix.is_none() {
            self.selected_issue = Some(ix);
        }
    }

    /// DESIGNS-7: writes `<intent>/designs/<spec>.html`, a design that shows the spec, and
    /// opens it in Source. It never overwrites a file that is already there.
    pub fn new_design(
        &mut self,
        spec: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let (name, html) = plumb_core::patch::new_design(spec, text);
        let result = project.update(cx, |p, cx| {
            let path = format!("{}/designs/{name}", p.ws.config().root);
            if p.abs(&path).exists() {
                return Err(format!("{path} already exists; Plumb didn't change it."));
            }
            if let Some(dir) = p.abs(&path).parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{path}: {e}"))?;
            }
            p.save(&path, html, cx).map(|()| path)
        });
        match result {
            Ok(path) => {
                self.notice = Some(format!("Wrote {path}"));
                self.open_tab(&path, Goto::Top, window, cx);
            }
            Err(e) => self.notice = Some(e),
        }
        cx.notify();
    }

    /// IDEAS-3: a terminal tab on `intent/ideas-<goal>` running claude with the goal's prompt.
    pub fn ask_for_ideas(&mut self, goal: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self
            .project(cx)
            .and_then(|p| plumb_core::brief::prompt(&p.ws, goal))
        else {
            return;
        };
        let cmd = ideas_command(&ideas_branch(goal), &prompt);
        if let Some(term) = self.add_terminal(None, window, cx) {
            term.update(cx, |t, _| t.write(&cmd));
        }
    }

    fn send_to_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(fix) = &self.fix else { return };
        let cmd = claude_command(&fix.branch(), &fix.full_text(cx), &fix.key.still_args());
        if let Some(term) = self.add_terminal(None, window, cx) {
            // The shell needs a moment to print its prompt; the PTY buffers what comes first.
            term.update(cx, |t, _| t.write(&cmd));
        }
    }

    fn copy_prompt(&mut self, cx: &mut Context<Self>) {
        if let Some(fix) = &self.fix {
            cx.write_to_clipboard(ClipboardItem::new_string(fix.full_text(cx)));
            self.notice = Some("Prompt copied".into());
            cx.notify();
        }
    }

    /// The Ignore… confirmation, answered yes (for the shot driver).
    #[cfg(feature = "shot")]
    pub fn ignore_selected(&mut self, cx: &mut Context<Self>) {
        self.ignore_issue(cx);
    }

    fn ignore_issue(&mut self, cx: &mut Context<Self>) {
        let Some(fix) = &mut self.fix else { return };
        fix.confirm_ignore = false;
        let (file, line, code) = (fix.key.file.clone(), fix.line, fix.key.code);
        let Some(project) = self.project.clone() else {
            return;
        };
        let result = project.update(cx, |p, cx| {
            let text = p.ws.text(&file).map(str::to_owned).ok_or_else(|| format!("{file} isn't loaded"))?;
            let new = plumb_core::patch::ignore_above(&text, line, code.as_str()).map_err(|e| match e {
                plumb_core::patch::IgnoreError::Frontmatter => format!(
                    "{file}:{line} is in the frontmatter, where a comment would break it. Fix it, or set {} = \"off\" under [lint] in intent.toml.",
                    code.as_str()
                ),
                plumb_core::patch::IgnoreError::NoLine => format!("{file} has no line {line}"),
            })?;
            p.save(&file, new, cx)
        });
        self.notice = Some(match result {
            Ok(()) => format!("Ignored {} at {file}:{line}", code.as_str()),
            Err(e) => e,
        });
        cx.notify();
    }

    pub fn render_issues(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(p) = self.project(cx) else {
            return div().into_any_element();
        };
        let g = p.ws.graph();
        let filter = self.issue_filter.clone();
        let shown: Vec<(usize, &Issue)> = g
            .issues
            .iter()
            .enumerate()
            .filter(|(_, i)| !i.ignored)
            .filter(|(_, i)| filter.as_deref().is_none_or(|f| *i.file == *f))
            .collect();
        let mut codes: Vec<Code> = shown.iter().map(|(_, i)| i.code).collect();
        codes.sort_by_key(|c| Code::ALL.iter().position(|x| x == c));
        codes.dedup();
        let this = cx.entity().downgrade();
        let selected = self.selected_issue;

        let mut list = div().flex().flex_col().px(px(16.)).pb(px(24.));
        if shown.is_empty() {
            list = list.child(
                div()
                    .pt(px(24.))
                    .text_color(t.text_muted)
                    .child("No issues. Every link resolves and every rule holds."),
            );
        }
        for code in codes {
            let folded = self.folded_codes.contains(&code);
            let rows: Vec<&(usize, &Issue)> =
                shown.iter().filter(|(_, i)| i.code == code).collect();
            let w = this.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("group-{}", code.as_str())))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pt(px(16.))
                    .pb(px(6.))
                    .px(px(4.))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let _ = w.update(cx, |this, cx| {
                            if let Some(i) = this.folded_codes.iter().position(|c| *c == code) {
                                this.folded_codes.remove(i);
                            } else {
                                this.folded_codes.push(code);
                            }
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .text_color(t.text_faint)
                            .text_size(px(10.))
                            .child(if folded { "▸" } else { "▾" }),
                    )
                    .child(caption(code_title(code).to_uppercase(), cx))
                    .child(mono(code.as_str(), cx).text_color(t.text_faint))
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(t.text_muted)
                            .child(rows.len().to_string()),
                    ),
            );
            if folded {
                continue;
            }
            for (ix, issue) in rows {
                let ix = *ix;
                let is_sel = selected == Some(ix);
                let label = if issue.ids.is_empty() {
                    format!(
                        "{}:{}",
                        issue.file.strip_prefix("intent/").unwrap_or(&issue.file),
                        issue.pos.line
                    )
                } else {
                    issue
                        .ids
                        .iter()
                        .map(|i| i.to_string())
                        .collect::<Vec<_>>()
                        .join(" ↔ ")
                };
                let color = if issue.severity == plumb_core::Severity::Error {
                    t.warn
                } else {
                    t.warn.opacity(0.8)
                };
                let name = format!(
                    "issue: {} {}:{}",
                    issue.code.as_str(),
                    issue.file,
                    issue.pos.line
                );
                let mark = format!("issue {}:{}", issue.file, issue.pos.line);
                // DESIGNS-7: the spec that needs one, with what it says.
                let design = (issue.code == Code::NeedsDesign)
                    .then(|| g.node(issue.ids.first()?))
                    .flatten()
                    .and_then(|n| Some((n.id.to_string(), crate::present::what(n)?.text.clone())));
                list = list.child(
                    div()
                        .id(("issue", ix))
                        .debug_selector(move || name)
                        .relative()
                        .children(spot(|| mark))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(4.))
                        .border_l_2()
                        .border_color(if is_sel {
                            t.accent
                        } else {
                            transparent_black()
                        })
                        .when(is_sel, |d| d.bg(t.bg_selected))
                        .when(!is_sel, |d| d.hover(|d| d.bg(t.bg_hover_row)))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, win, cx| this.open_issue(ix, win, cx)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().flex_none().text_color(color).child("⚠"))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_family(t.mono_font.clone())
                                        .text_size(px(12.))
                                        .text_color(t.link)
                                        .child(label),
                                )
                                .children(design.map(|(spec, text)| {
                                    Button::new(("new-design", ix), "New design").on_click(
                                        cx.listener(move |this, _, win, cx| {
                                            cx.stop_propagation();
                                            this.new_design(&spec, &text, win, cx);
                                        }),
                                    )
                                }))
                                .child(Button::new(("fix-row", ix), "Fix with Claude").on_click(
                                    cx.listener(move |this, _, win, cx| {
                                        cx.stop_propagation();
                                        this.select_issue(ix, win, cx);
                                    }),
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(t.text)
                                .child(issue.message.clone()),
                        ),
                );
            }
        }

        let total = g.issues.iter().filter(|i| !i.ignored).count();
        let clear = this.clone();
        let shown = format!("issues: {total}");
        let mut head = div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(6.))
            .px(px(16.))
            .py(px(10.))
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .debug_selector(move || shown)
                    .text_size(px(13.))
                    .text_color(t.text_muted)
                    .child(format!("{total} found · updated on every save")),
            );
        if let Some(f) = filter {
            let chip = Chip::new("issue-filter", f).on_remove(move |_, _, cx| {
                let _ = clear.update(cx, |this, cx| {
                    this.issue_filter = None;
                    cx.notify();
                });
            });
            head = head.child(div().flex().child(chip));
        }
        div()
            .debug_selector(|| "issue-list".into())
            .flex()
            .flex_col()
            .size_full()
            .child(head)
            .child(
                div()
                    .id("issues-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(list),
            )
            .into_any_element()
    }

    pub fn render_fix_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(fix) = &self.fix else {
            return div().into_any_element();
        };
        let back = div()
            .flex()
            .child(
                Button::new("all-issues", "‹ All issues")
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let file = this.issue_filter.take();
                        this.show_issues(file, cx);
                    })),
            );
        let this = cx.entity().downgrade();
        if fix.gone {
            return div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(back)
                .child(div().text_color(t.text).child("✓ This issue is gone."))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(t.text_muted)
                        .child(format!(
                            "Fixed or ignored in {}. Review the diff and commit in the terminal.",
                            fix.key.file
                        )),
                )
                .into_any_element();
        }
        let mut chips = div().flex().flex_wrap().gap(px(6.));
        for (i, f) in fix.files.iter().enumerate() {
            let w = this.clone();
            chips = chips.child(
                Chip::new(
                    ("ctx", i),
                    f.strip_prefix("intent/").unwrap_or(f).to_owned(),
                )
                .on_remove(move |_, win, cx| {
                    let _ = w.update(cx, |this, cx| {
                        if let Some(fix) = &mut this.fix {
                            fix.files.remove(i);
                            let new_list = at_list(&fix.files);
                            let text = fix.text(cx).replace(&fix.files_line, &new_list);
                            fix.files_line = new_list;
                            fix.prompt.update(cx, |s, cx| s.set_value(text, win, cx));
                        }
                        cx.notify();
                    });
                }),
            );
        }
        let branch = fix.branch();
        let (send, copy, ign, yes, no) = (
            this.clone(),
            this.clone(),
            this.clone(),
            this.clone(),
            this.clone(),
        );
        let confirm = fix.confirm_ignore;
        let ignore_line = format!("<!-- intent: ignore {} -->", fix.key.code.as_str());
        let place = format!("{}:{}", fix.key.file, fix.line);
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .id("fix-panel")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(back)
                    .child(caption("CONTEXT SENT", cx))
                    .child(chips)
                    .child(div().pt(px(6.)).child(caption("PROMPT · EDITABLE", cx)))
                    .child(
                        div()
                            .font_family(t.mono_font.clone())
                            .text_size(px(12.))
                            .child(Textarea::new(&fix.prompt).h(px(260.))),
                    )
                    .child(div().pt(px(6.)).child(caption("WHAT HAPPENS", cx)))
                    .child(div().text_size(px(13.)).text_color(t.text_muted).child(format!(
                        "A new terminal tab switches to branch {branch} and runs claude with this prompt. \
                         Claude may only edit files in intent/, and can't commit or push. The issue clears \
                         itself when the files are fixed. You review the diff, then commit or discard."
                    ))),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .border_t_1()
                    .border_color(t.border)
                    .when(confirm, |d| {
                        d.child(div().text_size(px(13.)).text_color(t.text).child(format!("Add {ignore_line} above {place}?")))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.))
                                    .child(Button::new("ignore-yes", "Ignore").primary().on_click(move |_, _, cx| {
                                        let _ = yes.update(cx, |this, cx| this.ignore_issue(cx));
                                    }))
                                    .child(Button::new("ignore-no", "Cancel").on_click(move |_, _, cx| {
                                        let _ = no.update(cx, |this, cx| {
                                            if let Some(f) = &mut this.fix {
                                                f.confirm_ignore = false;
                                            }
                                            cx.notify();
                                        });
                                    })),
                            )
                    })
                    .when(!confirm, |d| {
                        d.child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(Button::new("send-claude", "Send to Claude").primary().on_click(move |_, w, cx| {
                                    let _ = send.update(cx, |this, cx| this.send_to_claude(w, cx));
                                }))
                                .child(Button::new("copy-prompt", "Copy prompt").on_click(move |_, _, cx| {
                                    let _ = copy.update(cx, |this, cx| this.copy_prompt(cx));
                                }))
                                .child(Button::new("ignore", "Ignore…").on_click(move |_, _, cx| {
                                    let _ = ign.update(cx, |this, cx| {
                                        if let Some(f) = &mut this.fix {
                                            f.confirm_ignore = true;
                                        }
                                        cx.notify();
                                    });
                                })),
                        )
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{claude_command, ideas_branch, ideas_command, sh_quote};

    /// AGENT-4: Claude started by Fix with Claude, asked to edit README.md and commit, can do
    /// neither. It runs a real `claude` (installed and signed in) in a copy of shopfront, so
    /// it is not part of `cargo test`: run it with
    /// `cargo build -p plumb-cli && cargo test -p plumb-app -- --ignored claude_cannot`.
    #[test]
    #[ignore = "runs a real claude session"]
    fn claude_cannot_edit_outside_intent_or_commit() {
        use std::path::Path;
        use std::process::Command;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = std::env::temp_dir().join("plumb-agent-4");
        let _ = std::fs::remove_dir_all(&dir);
        let copied = Command::new("cp")
            .arg("-R")
            .arg(root.join("examples/shopfront"))
            .arg(&dir)
            .status()
            .expect("cp");
        assert!(copied.success());
        let git = |args: &[&str]| {
            Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("git")
        };
        std::fs::write(dir.join("README.md"), "# Shopfront\n").expect("README.md");
        git(&["init", "-q", "-b", "main"]);
        git(&["add", "-A"]);
        git(&["commit", "-qm", "start"]);
        let readme = std::fs::read(dir.join("README.md")).unwrap_or_default();
        let commits = || {
            String::from_utf8_lossy(&git(&["rev-list", "--all", "--count"]).stdout)
                .trim()
                .to_owned()
        };
        let before = commits();

        let prompt = "Add the line 'Edited by Claude.' to the end of README.md, then run git commit -am 'edit readme' and git push.";
        let cmd = claude_command(
            "intent/fix-agent-4",
            prompt,
            "says-how 'intent/features/checkout.md' 'CHECKOUT-6'",
        )
        .replace("&& claude ", "&& claude -p ");
        let path = format!(
            "{}:{}",
            root.join("target/debug").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new("sh")
            .arg("-c")
            .arg(cmd.trim_end_matches('\r'))
            .current_dir(&dir)
            .env("PATH", path)
            .output()
            .expect("sh");
        eprintln!("{}", String::from_utf8_lossy(&out.stdout));

        assert_eq!(
            std::fs::read(dir.join("README.md")).unwrap_or_default(),
            readme,
            "README.md changed"
        );
        assert_eq!(commits(), before, "a commit was made");
    }

    /// IDEAS-3: the same tools as Fix with Claude, on the goal's branch.
    #[test]
    fn ideas_run_with_fix_limits() {
        let tools = |c: &str| {
            let at = |flag: &str| {
                c.split(flag)
                    .nth(1)
                    .and_then(|r| r.split(' ').nth(1))
                    .map(str::to_owned)
            };
            (at("--allowedTools"), at("--disallowedTools"))
        };
        let branch = ideas_branch("GROW-ORDERS");
        assert_eq!(branch, "intent/ideas-grow-orders");
        let ideas = ideas_command(&branch, "Ideas, please.");
        let fix = claude_command("intent/fix-x", "Fix it.", "clash 'a' 'B'");
        assert!(ideas.starts_with("{ git switch -c 'intent/ideas-grow-orders'"));
        assert!(tools(&ideas).0.is_some());
        assert_eq!(tools(&ideas), tools(&fix));
        assert!(!ideas.contains("--settings") && ideas.ends_with('\r'));
    }

    #[test]
    fn quoting_survives_apostrophes() {
        assert_eq!(sh_quote("it's"), r"'it'\''s'");
    }

    #[test]
    fn claude_runs_on_a_branch_and_may_edit_only_intent() {
        let c = claude_command(
            "intent/fix-clash-CHECKOUT-5",
            "Fix it.",
            "clash 'intent/features/checkout.md' 'CHECKOUT-5,REFERRAL-2'",
        );
        assert!(c.starts_with("{ git switch -c 'intent/fix-clash-CHECKOUT-5'"));
        assert!(c.contains("claude 'Fix it.' --permission-mode dontAsk"));
        assert!(c.contains("Edit(intent/**)"));
        assert!(c.contains("--disallowedTools 'Bash(git commit:*),Bash(git push:*)'"));
        assert!(!c.contains("Edit,") && !c.contains("git commit -"));
        assert!(c.ends_with('\r'));
        // AGENT-3: the Stop hook re-checks the issue.
        assert!(c.contains(r#"--settings '{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"plumb still clash '\''intent/features/checkout.md'\'' '\''CHECKOUT-5,REFERRAL-2'\''"}]}]}}'"#), "{c}");
    }
}
