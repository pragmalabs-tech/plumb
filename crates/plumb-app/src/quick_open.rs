//! ⌘P: find a file by name or a what by ID (SHELL-6).

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::NodeKind;
use plumb_ui::{id_label, mono, theme};

use crate::app::Goto;
use crate::project::Project;

pub enum QuickOpenEvent {
    Open(String, Goto),
    Dismiss,
}

pub struct QuickOpen {
    project: Entity<Project>,
    input: Entity<InputState>,
    selected: usize,
    _sub: Subscription,
}

impl EventEmitter<QuickOpenEvent> for QuickOpen {}

struct Match {
    id: Option<String>,
    label: String,
    path: String,
    goto: Goto,
}

impl QuickOpen {
    pub fn new(project: Entity<Project>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("File name or ID, such as CHECKOUT-5")
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        let sub = cx.subscribe(&input, |this: &mut Self, _, ev: &InputEvent, cx| match ev {
            InputEvent::Change => {
                this.selected = 0;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.confirm(cx),
            _ => {}
        });
        QuickOpen {
            project,
            input,
            selected: 0,
            _sub: sub,
        }
    }

    fn matches(&self, cx: &App) -> Vec<Match> {
        let q = self.input.read(cx).value().trim().to_lowercase();
        let p = self.project.read(cx);
        let mut out: Vec<(u8, Match)> = vec![];
        if !q.is_empty() {
            for n in p.ws.graph().nodes.iter().filter(|n| {
                matches!(
                    n.kind,
                    NodeKind::Spec | NodeKind::Goal | NodeKind::Feature | NodeKind::Rule
                )
            }) {
                let id = n.id.to_lowercase();
                let rank = if id == q {
                    0
                } else if id.starts_with(&q) {
                    1
                } else if id.contains(&q) {
                    3
                } else {
                    continue;
                };
                let text = crate::present::what(n).map_or_else(
                    || n.title.clone().unwrap_or_default().to_string(),
                    |w| w.text.to_string(),
                );
                out.push((
                    rank,
                    Match {
                        id: Some(n.id.to_string()),
                        label: text,
                        path: n.file.to_string(),
                        goto: Goto::Id(n.id.clone()),
                    },
                ));
            }
        }
        for f in &p.files {
            let name = f.rsplit('/').next().unwrap_or(f).to_lowercase();
            let rank = if q.is_empty() || name.starts_with(&q) {
                2
            } else if f.to_lowercase().contains(&q) {
                4
            } else {
                continue;
            };
            out.push((
                rank,
                Match {
                    id: None,
                    label: f.clone(),
                    path: f.clone(),
                    goto: Goto::Top,
                },
            ));
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.label.cmp(&b.1.label)));
        out.into_iter().take(14).map(|(_, m)| m).collect()
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let m = self.matches(cx);
        match m.into_iter().nth(self.selected) {
            Some(m) => cx.emit(QuickOpenEvent::Open(m.path, m.goto)),
            None => cx.emit(QuickOpenEvent::Dismiss),
        }
    }
}

impl Render for QuickOpen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let matches = self.matches(cx);
        let count = matches.len();
        let selected = self.selected.min(count.saturating_sub(1));
        div()
            .id("quick-open")
            .occlude()
            .w(px(580.))
            .flex()
            .flex_col()
            .rounded(px(6.))
            .bg(t.bg_panel)
            .border_1()
            .border_color(t.border_strong)
            .capture_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
                match e.keystroke.key.as_str() {
                    "down" => {
                        this.selected = (this.selected + 1).min(count.saturating_sub(1));
                        cx.stop_propagation();
                        cx.notify();
                    }
                    "up" => {
                        this.selected = this.selected.saturating_sub(1);
                        cx.stop_propagation();
                        cx.notify();
                    }
                    "escape" => {
                        cx.stop_propagation();
                        cx.emit(QuickOpenEvent::Dismiss);
                    }
                    _ => {}
                }
            }))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(QuickOpenEvent::Dismiss)))
            .child(
                div()
                    .p(px(8.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(Input::new(&self.input)),
            )
            .child(
                div()
                    .py(px(4.))
                    .when(count == 0, |d| {
                        d.child(
                            div()
                                .px(px(12.))
                                .py(px(6.))
                                .text_color(t.text_faint)
                                .child("No match"),
                        )
                    })
                    .children(matches.into_iter().enumerate().map(|(i, m)| {
                        let path = m.path.clone();
                        let goto = m.goto.clone();
                        plumb_ui::Row::new(("match", i))
                            .selected(i == selected)
                            .children(m.id.map(|id| id_label(id, cx)))
                            .child(
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(m.label),
                            )
                            .child(
                                mono(path.rsplit('/').next().unwrap_or(&path).to_owned(), cx)
                                    .text_color(t.text_faint),
                            )
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(QuickOpenEvent::Open(path.clone(), goto.clone()))
                            }))
                    })),
            )
    }
}
