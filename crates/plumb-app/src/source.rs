//! The Source view (SOURCE-1..6): gpui-component's editor with status inlays after each what,
//! lint underlines, ⌘S, the Problems panel, and the Intent tab.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::input::{Diagnostic, DiagnosticSeverity};
use gpui_kit::component::input::{
    Editor, EditorState, InlayHintProvider, InputEvent, Position, Rope,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lsp_types::{InlayHint, InlayHintLabel};
use plumb_core::Severity;
use plumb_ui::{Pill, caption, id_label, mono, theme};

use crate::app::Plumb;
use crate::present;
use crate::project::Project;

/// `(ID, "● built · PR #318")` for each what in the file.
#[derive(Default)]
struct StatusInlays(RefCell<Vec<(String, String)>>);

impl InlayHintProvider for StatusInlays {
    fn inlay_hints(
        &self,
        text: &Rope,
        _: Range<usize>,
        _: &mut Window,
        _: &mut App,
    ) -> Task<Result<Vec<InlayHint>>> {
        let text = text.to_string();
        let mut hints = vec![];
        for (id, label) in self.0.borrow().iter() {
            let needle = format!("**{id}**");
            for (line, l) in text.lines().enumerate() {
                if l.contains(&needle) {
                    hints.push(InlayHint {
                        position: Position {
                            line: line as u32,
                            character: l.chars().count() as u32,
                        },
                        label: InlayHintLabel::String(format!("   {label}")),
                        kind: None,
                        text_edits: None,
                        tooltip: None,
                        padding_left: Some(true),
                        padding_right: None,
                        data: None,
                    });
                    break;
                }
            }
        }
        Task::ready(Ok(hints))
    }
}

pub struct SourceTab {
    pub path: String,
    project: Entity<Project>,
    pub editor: Entity<EditorState>,
    inlays: Rc<StatusInlays>,
    saved: String,
    pub dirty: bool,
    _sub: Subscription,
}

impl SourceTab {
    pub fn new(
        project: Entity<Project>,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let p = project.read(cx);
        let text =
            p.ws.text(&path)
                .map(str::to_owned)
                .or_else(|| std::fs::read_to_string(p.abs(&path)).ok())
                .unwrap_or_default();
        let inlays = Rc::new(StatusInlays::default());
        let provider: Rc<dyn InlayHintProvider> = inlays.clone();
        let lang = if path.ends_with(".md") {
            "markdown"
        } else if path.ends_with(".toml") {
            "toml"
        } else {
            "text"
        };
        let editor = cx.new(|cx| {
            let mut s = EditorState::new(window, cx).language(lang);
            s.lsp_mut().inlay_hint_provider = Some(provider);
            s.set_value(text.clone(), window, cx);
            s
        });
        let sub = cx.subscribe(&editor, |this: &mut Self, editor, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let dirty = editor.read(cx).value().as_ref() != this.saved;
                if dirty != this.dirty {
                    this.dirty = dirty;
                    cx.notify();
                }
            }
        });
        let mut me = SourceTab {
            path,
            project,
            editor,
            inlays,
            saved: text,
            dirty: false,
            _sub: sub,
        };
        me.refresh(cx);
        me
    }

    /// Status inlays and underlines from the current graph.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let p = self.project.read(cx);
        let g = p.ws.graph();
        let inlays: Vec<(String, String)> = g
            .nodes
            .iter()
            .filter(|n| *n.file == *self.path)
            .filter_map(|n| Some((n.id.to_string(), present::status_line(present::what(n)?))))
            .collect();
        *self.inlays.0.borrow_mut() = inlays;
        let text = p.ws.text(&self.path).unwrap_or("").to_owned();
        let issues: Vec<(u32, u32, String, Severity)> = g
            .issues
            .iter()
            .filter(|i| *i.file == *self.path && !i.ignored)
            .map(|i| {
                (
                    i.pos.line,
                    i.pos.col,
                    format!("{}: {}", i.code.as_str(), i.message),
                    i.severity,
                )
            })
            .collect();
        self.editor.update(cx, |e, _| {
            let rope = e.text().clone();
            if let Some(d) = e.diagnostics_mut() {
                d.reset(&rope);
                for (line, col, msg, sev) in issues {
                    let l = text
                        .lines()
                        .nth(line.saturating_sub(1) as usize)
                        .unwrap_or("");
                    let start = col.saturating_sub(1);
                    let rest: String = l.chars().skip(start as usize).collect();
                    let len = rest
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || "-_./#".contains(*c))
                        .count()
                        .max(1) as u32;
                    let sev = if sev == Severity::Error {
                        DiagnosticSeverity::Error
                    } else {
                        DiagnosticSeverity::Warning
                    };
                    d.push(
                        Diagnostic::new(
                            Position {
                                line: line.saturating_sub(1),
                                character: start,
                            }..Position {
                                line: line.saturating_sub(1),
                                character: start + len,
                            },
                            msg,
                        )
                        .with_severity(sev),
                    );
                }
                if std::env::var_os("PLUMB_TRACE").is_some() {
                    eprintln!(
                        "plumb: {} diagnostics, rope {} bytes",
                        d.len(),
                        rope.to_string().len()
                    );
                }
            } else if std::env::var_os("PLUMB_TRACE").is_some() {
                eprintln!("plumb: editor has no diagnostics");
            }
        });
        cx.notify();
    }

    /// The project changed: reload the text if the person has no unsaved edits, then refresh.
    pub fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let disk = self.project.read(cx).ws.text(&self.path).map(str::to_owned);
        if let Some(disk) = disk
            && !self.dirty
            && disk != self.saved
        {
            let pos = self.editor.read(cx).cursor_position();
            let focused = self.editor.read(cx).focus_handle(cx).is_focused(window);
            self.editor.update(cx, |e, cx| {
                e.set_value(disk.clone(), window, cx);
                if focused {
                    e.set_cursor_position(pos, window, cx);
                }
            });
            self.saved = disk;
        }
        self.refresh(cx);
    }

    pub fn save(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let path = self.path.clone();
        // DOCS-2: ⌘S on a file outside the intent folder writes nothing.
        if !self.project.read(cx).is_intent(&path) {
            return Ok(());
        }
        let text = self.editor.read(cx).value().to_string();
        self.project
            .update(cx, |p, cx| p.save(&path, text.clone(), cx))?;
        self.saved = text;
        self.dirty = false;
        cx.notify();
        Ok(())
    }

    /// Puts the cursor at a 1-based line and column and focuses the editor.
    pub fn goto(&mut self, line: u32, col: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |e, cx| {
            e.set_cursor_position(
                Position {
                    line: line.saturating_sub(1),
                    character: col.saturating_sub(1),
                },
                window,
                cx,
            );
        });
    }

    /// 1-based line of the cursor.
    pub fn cursor_line(&self, cx: &App) -> u32 {
        self.editor.read(cx).cursor_position().line + 1
    }
}

impl Plumb {
    pub fn render_source(
        &mut self,
        ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = theme(cx).clone();
        let Some(tab) = self.tabs.get(ix) else {
            return div();
        };
        let Some(source) = tab.source.clone() else {
            return div();
        };
        let path = tab.path.clone();
        let editor = source.read(cx).editor.clone();
        let issues: Vec<(usize, String, String, u32, u32)> = self
            .project(cx)
            .map(|p| {
                p.ws.graph()
                    .issues
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| *i.file == *path && !i.ignored)
                    .map(|(n, i)| {
                        (
                            n,
                            i.code.as_str().to_owned(),
                            i.message.clone(),
                            i.pos.line,
                            i.pos.col,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let count = issues.len();
        // DOCS-2: only intent files can be changed here; docs and the rest are shown as is.
        let readonly = self.project(cx).is_some_and(|p| !p.is_intent(&path));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div().flex_1().min_h_0().child(
                    Editor::new(&editor)
                        .bordered(false)
                        .readonly(readonly)
                        .h_full(),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .max_h(px(170.))
                    .border_t_1()
                    .border_color(t.border)
                    .bg(t.bg_panel)
                    .child(
                        div()
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .px(px(10.))
                            .child(caption(format!("Problems {count}"), cx)),
                    )
                    .child(
                        div()
                            .id("problems")
                            .overflow_y_scroll()
                            .when(count == 0, |d| {
                                d.child(
                                    div()
                                        .px(px(10.))
                                        .pb(px(8.))
                                        .text_color(t.text_faint)
                                        .child("No problems in this file."),
                                )
                            })
                            .children(issues.into_iter().map(|(n, code, msg, line, col)| {
                                let s = source.clone();
                                plumb_ui::Row::new(("problem", n))
                                    .child(div().text_color(t.warn).child("⚠"))
                                    .child(mono(code, cx).text_color(t.text_muted))
                                    .child(
                                        div()
                                            .flex_1()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .child(msg),
                                    )
                                    .child(
                                        mono(format!("{line}:{col}"), cx).text_color(t.text_faint),
                                    )
                                    .on_click(move |_, w, cx| {
                                        s.update(cx, |s, cx| s.goto(line, col, w, cx))
                                    })
                            })),
                    ),
            )
    }

    /// The Intent tab: what the parser read for the what under the cursor (SOURCE-6).
    pub fn render_intent_panel(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let Some(tab) = self.tabs.get(self.active) else {
            return div().into_any_element();
        };
        let Some(line) = tab.source.as_ref().map(|s| s.read(cx).cursor_line(cx)) else {
            return div().into_any_element();
        };
        let path = tab.path.clone();
        let Some(g) = self.project(cx).map(|p| p.ws.graph()) else {
            return div().into_any_element();
        };
        let node = g
            .nodes
            .iter()
            .filter(|n| {
                *n.file == *path
                    && matches!(
                        n.kind,
                        plumb_core::NodeKind::Spec | plumb_core::NodeKind::Rule
                    )
            })
            .find(|n| {
                n.span
                    .is_some_and(|s| crate::present::span_has_line(&s, line))
            })
            .or_else(|| {
                g.nodes.iter().find(|n| {
                    *n.file == *path
                        && matches!(
                            n.kind,
                            plumb_core::NodeKind::Feature | plumb_core::NodeKind::Goal
                        )
                })
            });
        let Some(n) = node else {
            return div()
                .p(px(12.))
                .text_color(t.text_muted)
                .child("Put the cursor on a spec to see what the parser read.")
                .into_any_element();
        };
        let json = serde_json::to_string_pretty(n).unwrap_or_default();
        let what = present::what(n);
        let mut fields: Vec<(String, String)> = vec![];
        if let Some(w) = what {
            fields.push((
                "Done when".into(),
                w.done_when
                    .clone()
                    .map(|d| d.to_string())
                    .unwrap_or_else(|| "—".into()),
            ));
            for c in &w.checks {
                fields.push(("Checked by".into(), c.to_string()));
            }
            fields.push(("Status".into(), present::evidence(w)));
            if let Some(m) = &w.milestone {
                fields.push(("Milestone".into(), m.clone()));
            }
            for (k, v) in &w.fields {
                fields.push((k.clone(), v.clone()));
            }
        }
        let edges: Vec<(String, String)> = g
            .edges
            .iter()
            .filter(|e| *e.from == *n.id && e.kind != plumb_core::EdgeKind::Contains)
            .map(|e| (crate::read::kind_name(e.kind), e.to.to_string()))
            .collect();
        div()
            .id("intent-panel")
            .flex_1()
            .overflow_y_scroll()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(id_label(n.id.to_string(), cx))
                    .children(
                        what.map(|w| Pill::new(w.status.to_string(), present::tone(&w.status))),
                    )
                    .child(div().flex_1())
                    .child(mono(present::place(n), cx).text_color(t.text_faint)),
            )
            .children(what.map(|w| {
                div()
                    .font_family(t.prose_font.clone())
                    .text_size(px(14.))
                    .child(w.text.to_string())
            }))
            .children(fields.into_iter().map(|(k, v)| {
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(80.))
                            .flex_none()
                            .text_color(t.text_muted)
                            .text_size(px(12.))
                            .child(k),
                    )
                    .child(div().flex_1().text_size(px(12.)).child(v))
            }))
            .children(edges.into_iter().map(|(k, v)| {
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(80.))
                            .flex_none()
                            .text_color(t.text_muted)
                            .text_size(px(12.))
                            .child(k),
                    )
                    .child(id_label(v, cx))
            }))
            .child(caption("JSON", cx))
            .child(
                div()
                    .p(px(8.))
                    .rounded(px(4.))
                    .bg(t.bg_editor)
                    .child(mono(json, cx).text_color(t.text_muted)),
            )
            .into_any_element()
    }
}
