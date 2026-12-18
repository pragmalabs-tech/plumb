//! Discussing on a page (SHAPE-1..5): the box where you talk to the Shaper, its question, what it
//! changed, Agree and Drop, and what depends on a feature before it's opened again. It looks like
//! `design/factory/page-discuss.png`, `page-change.png` and `page-no-fit.png`.

use crate::spot::spot;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::model::{Id, NodeData, Stage};
use plumb_core::stage::depends;
use plumb_run::shape::{Agreeing, Asks, Change, Talk};
use plumb_run::{Run, State};
use plumb_ui::page::{ask_box, before_and_now, part_head, point};
use plumb_ui::{ButtonKind, Choice, PanelHead, mono, theme};

use super::{Act, Page, Seen, recommendation, said};
use crate::app::Plumb;
use crate::present::{FEATURE, turn, turn_tone};

pub(super) const MESSAGE: &str = "Discuss or change this";

/// What the owner can do with a talk beside answering it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// It began as an idea and isn't agreed: the idea is kept with the reason.
    Drop,
    /// It was agreed before, so what it was comes back.
    Leave,
    None,
}

fn end(talk: Option<&Talk>) -> End {
    match talk {
        Some(t) if t.idea.is_some() => End::Drop,
        Some(t) if t.reopened => End::Leave,
        _ => End::None,
    }
}

impl Page {
    /// The question on the page, and the answer that is picked: one of its choices, or None for
    /// the owner's own words.
    fn picked(&self, q: &Asks) -> Option<usize> {
        (!self.own_words).then(|| self.picked.unwrap_or(q.recommended))
    }

    /// Nothing that lint calls an error is in it (SHAPE-4).
    pub(super) fn may_agree(&self) -> bool {
        let seen = self.seen.as_ref().and_then(|s| s.agreeing.as_ref());
        matches!(seen, Some(Ok(a)) if a.errors.is_empty())
    }
}

impl Plumb {
    /// The owner has seen what changed once they go away from the page (SHAPE-3).
    pub(super) fn looked_at_page(&mut self, cx: &mut Context<Self>) {
        let talk = self.page.seen.as_ref().and_then(|s| s.talk.as_ref());
        if talk.is_none_or(|t| t.changes.is_empty()) {
            return;
        }
        let (Some(id), Some(store)) = (self.page.open.clone(), self.board.store()) else {
            return;
        };
        cx.background_executor()
            .spawn(async move { plumb_run::shape::looked(&store, &id) })
            .detach();
    }

    /// What the Shaper wrote is on screen at once, without waiting for the file watcher. An idea's
    /// page becomes the page of the feature it became.
    pub(super) fn follow_talk(&mut self, cx: &mut Context<Self>) {
        let Some(seen) = self.page.seen.clone() else {
            return;
        };
        let (Some(talk), Some(project)) = (&seen.talk, self.project.clone()) else {
            return;
        };
        if seen.run.as_ref().is_some_and(Run::is_going) {
            return;
        }
        project.update(cx, |p, cx| {
            for f in talk_files(talk, &p.ws) {
                p.reread(&f, cx);
            }
        });
        let Some(id) = talk.feature.as_deref().filter(|f| self.is_feature(f, cx)) else {
            return;
        };
        let id = Id::from(id);
        if self.page.open.as_ref() != Some(&id) {
            let seen = Seen {
                feature: id.clone(),
                ..(*seen).clone()
            };
            self.page = Page {
                open: Some(id),
                seen: Some(seen.into()),
                busy: self.page.busy,
                ..Page::default()
            };
            self.show_open_page(cx);
        }
    }

    pub fn is_idea(&self, id: &str, cx: &App) -> bool {
        let node = self.project(cx).and_then(|p| p.ws.graph().node(id));
        node.is_some_and(|n| matches!(n.data, NodeData::Idea(_)))
    }

    /// What the talk is at, from the top of the page. Without a talk it's what the owner can
    /// decide about a feature that isn't agreed.
    pub(super) fn talk_parts(
        &mut self,
        seen: Option<&Seen>,
        stage: Stage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let talk = seen.and_then(|s| s.talk.clone());
        let run = seen.and_then(|s| s.run.clone()).filter(|_| talk.is_some());
        if self.page.dropping {
            return vec![self.why_drop(window, cx)];
        }
        let mut out = Vec::new();
        match (seen, &run, &talk) {
            (Some(seen), Some(run), Some(t)) => match &run.state {
                State::Working | State::Paused { .. } if seen.live => {
                    out.push(self.steps(seen, run, cx));
                }
                State::Working | State::Paused { .. } => out.push(self.go_on(
                    "It broke off",
                    "The Shaper is gone, as after a restart of the Mac. It goes on from what you said.",
                    cx,
                )),
                State::Broke { why } => out.push(self.go_on("It broke off", why, cx)),
                State::TimeUp => out.push(self.go_on(
                    "Its time ran out",
                    "Going on gives it the same time again.",
                    cx,
                )),
                State::Stopped => out.push(self.go_on(
                    "You stopped the Shaper",
                    "What you said is kept. Go on, or say something else below.",
                    cx,
                )),
                _ => match &t.asks {
                    Some(q) => out.push(self.question(q, t, window, cx)),
                    None => out.push(self.agree_box(seen, Some(t), cx)),
                },
            },
            (Some(seen), None, _) if stage == Stage::Discussion && seen.agreeing.is_some() => {
                out.push(self.agree_box(seen, None, cx));
            }
            _ => {}
        }
        if let Some(t) = talk.filter(|t| !t.changes.is_empty()) {
            out.push(changed(&t.changes, cx));
        }
        out
    }

    /// The last thing the Shaper said, beside its question.
    fn shaper_says(talk: Option<&Talk>) -> Option<Div> {
        let last = talk?.said.last().filter(|s| !s.by_owner)?;
        Some(said(&last.words))
    }

    /// One question, its choices with the recommended one marked, and room for any other answer
    /// (SHAPE-2).
    fn question(
        &mut self,
        q: &Asks,
        talk: &Talk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let field = self.field("Your answer", window, cx);
        let picked = self.page.picked(q);
        let can = picked.is_some() || !self.page.typed(cx).trim().is_empty();
        let pick = |to: Option<usize>| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, w, cx| {
                this.page.own_words = to.is_none();
                this.page.picked = to;
                match &this.page.words {
                    Some(f) if to.is_none() => f.input.update(cx, |i, cx| i.focus(w, cx)),
                    _ => this.focus.focus(w, cx),
                }
                cx.notify();
            })
        };
        let mut choices: Vec<Choice> = Vec::new();
        for (i, c) in q.choices.iter().enumerate() {
            let id = format!("choice-{}", i + 1);
            let choice = Choice::new(id, c.label.clone(), picked == Some(i))
                .when(!c.note.is_empty(), |ch| ch.note(c.note.clone()))
                .when(i == q.recommended, |ch| ch.tag("Recommended"));
            choices.push(choice.on_click(pick(Some(i))));
        }
        choices.push(
            Choice::new("own-answer", "Something else", picked.is_none())
                .note("In your own words")
                .on_click(pick(None)),
        );
        let of = q.clone();
        let decide = self.button("decide", "Decide", ButtonKind::Primary, can, cx, {
            move |this, _, cx| {
                let choice = this.page.picked(&of).and_then(|i| of.choices.get(i));
                let words = choice.map_or_else(|| this.page.typed(cx), |c| c.label.clone());
                this.act(Act::Discuss(words), cx)
            }
        });
        let would = q.choices.get(q.recommended).map_or("", |c| &c.label);
        let advice = format!("{}. {}", would.trim_end_matches('.'), q.why);
        let shown = format!("recommends: {advice}");
        let asks = format!("asks: {}", q.question);
        ask_box(q.question.clone(), cx)
            .debug_selector(move || asks)
            .children(Self::shaper_says(Some(talk)))
            .children(choices)
            .child(field)
            .child(recommendation(advice, cx).debug_selector(move || shown))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(decide)
                    .children(self.end_button(end(Some(talk)), cx)),
            )
            .into_any_element()
    }

    fn end_button(&self, end: End, cx: &mut Context<Self>) -> Option<Div> {
        match end {
            End::Drop => Some(self.button(
                "drop",
                "Drop it",
                ButtonKind::Outline,
                true,
                cx,
                |this, _, cx| {
                    this.page.dropping = true;
                    cx.notify();
                },
            )),
            End::Leave => Some(self.button(
                "leave",
                "Leave it as it was",
                ButtonKind::Outline,
                true,
                cx,
                |this, _, cx| this.act(Act::Leave, cx),
            )),
            End::None => None,
        }
    }

    /// Agree, when nothing stands in its way, and what does (SHAPE-4).
    fn agree_box(&self, seen: &Seen, talk: Option<&Talk>, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let none = Agreeing::default();
        let (a, unread) = match &seen.agreeing {
            Some(Ok(a)) => (a, None),
            Some(Err(e)) => (&none, Some(e.clone())),
            None => (&none, None),
        };
        let what = match a.specs.as_slice() {
            [] => "No spec is new or changed.".to_owned(),
            [one] => format!("Agree commits it on main, with {one} as agreed."),
            all => format!(
                "Agree commits it on main, with all {} specs as agreed.",
                all.len()
            ),
        };
        let wrong = (!a.errors.is_empty()).then(|| {
            let all = a.errors.iter().map(|e| {
                let says = format!("error: {e}");
                div().debug_selector(move || says).child(e.clone())
            });
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .text_color(t.warn_text)
                .child("It can’t be agreed while lint has an error in it:")
                .children(all.collect::<Vec<_>>())
        });
        let agree = self.button(
            "agree",
            "Agree",
            ButtonKind::Primary,
            self.page.may_agree(),
            cx,
            |this, _, cx| this.act(Act::Agree, cx),
        );
        ask_box("Is this what you want?", cx)
            .children(Self::shaper_says(talk))
            .child(div().text_color(t.text_aside).child(what))
            .children(wrong)
            .children(unread.map(|e| div().text_color(t.warn_text).child(e)))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(agree)
                    .children(self.end_button(end(talk), cx)),
            )
            .into_any_element()
    }

    fn why_drop(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let field = self.field("Your reason", window, cx);
        let can = !self.page.typed(cx).trim().is_empty();
        let drop = self.button("drop-it", "Drop it", ButtonKind::Primary, can, cx, {
            |this, _, cx| this.act(Act::Drop(this.page.typed(cx)), cx)
        });
        let keep = self.button("keep", "Keep it", ButtonKind::Outline, true, cx, {
            |this, _, cx| {
                this.page.dropping = false;
                cx.notify();
            }
        });
        ask_box("Why drop it?", cx)
            .child(said("The idea is kept with your reason."))
            .child(field)
            .child(div().flex().gap(px(10.)).child(drop).child(keep))
            .into_any_element()
    }

    /// What depends on a feature, before it's opened again (SHAPE-5).
    pub(super) fn reopen_box(&self, id: &Id, stage: Stage, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx).clone();
        let on = self.project(cx).map(|p| depends(p.ws.graph(), id));
        let on = on.unwrap_or_default();
        let list = |ids: &[Id]| {
            ids.iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let stays = if stage == Stage::Done {
            "What is merged stays as it is until you accept the new version."
        } else {
            "Nothing of it is built yet, and nothing starts while you discuss it."
        };
        let mut lines = vec![stays.to_owned()];
        if !on.features.is_empty() {
            lines.push(format!(
                "These features need it: {}. The ones not started yet will wait.",
                list(&on.features)
            ));
        }
        if !on.specs.is_empty() {
            lines.push(format!(
                "These specs are linked to its specs: {}.",
                list(&on.specs)
            ));
        }
        if on.features.is_empty() && on.specs.is_empty() {
            lines.push("Nothing else depends on it.".into());
        }
        lines.push("Each spec that changes comes back to you to agree again.".into());
        let lines = lines.into_iter().map(|l| {
            let says = format!("says: {l}");
            point(div().debug_selector(move || says).child(l))
        });
        let lines = lines.collect::<Vec<_>>();
        let reopen = self.button(
            "reopen",
            "Reopen discussion",
            ButtonKind::Primary,
            !self.page.typed(cx).trim().is_empty(),
            cx,
            |this, _, cx| this.act(Act::Discuss(this.page.typed(cx)), cx),
        );
        let leave = self.button(
            "leave",
            "Leave it as it is",
            ButtonKind::Outline,
            true,
            cx,
            |this, _, cx| {
                this.page.reopening = false;
                this.page.words = None;
                cx.notify();
            },
        );
        ask_box(format!("If you change {id}"), cx)
            .border_color(t.accent)
            .debug_selector(|| "if-you-change".into())
            .gap(px(8.))
            .children(lines)
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .mt(px(4.))
                    .child(reopen)
                    .child(leave),
            )
            .into_any_element()
    }

    /// The box at the bottom of the page. What is agreed isn't opened by one press: first it says
    /// what depends on it.
    pub(super) fn message(
        &mut self,
        agreed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let field = self.field(MESSAGE, window, cx);
        let can = !self.page.typed(cx).trim().is_empty() && !self.page.reopening;
        let send = self.button("send", "Send", ButtonKind::Default, can, cx, {
            move |this, _, cx| {
                if agreed {
                    this.page.reopening = true;
                    cx.notify();
                } else {
                    this.act(Act::Discuss(this.page.typed(cx)), cx);
                }
            }
        });
        div()
            .flex()
            .flex_none()
            .items_end()
            .gap(px(8.))
            .pb(px(18.))
            .child(field)
            .child(send)
            .into_any_element()
    }

    /// Whether the owner can say something now: nobody is building it, the Shaper isn't at work,
    /// and no question has a field of its own.
    pub(super) fn may_talk(&self) -> bool {
        let Some(seen) = &self.page.seen else {
            return false;
        };
        if self.page.dropping {
            return false;
        }
        match (&seen.talk, &seen.run) {
            (Some(t), Some(r)) => {
                let rests = matches!(r.state, State::Waiting | State::Asks(_));
                !(seen.live && r.is_going()) && (t.asks.is_none() || !rests)
            }
            (_, run) => run.is_none(),
        }
    }

    /// An idea's page: its words, and what can come of it.
    pub(super) fn render_idea(
        &mut self,
        id: &Id,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let t = theme(cx).clone();
        let node = self.project(cx)?.ws.graph().node(id)?.clone();
        let NodeData::Idea(idea) = node.data else {
            return None;
        };
        let file = node.file.to_string();
        let seen = self.page.seen();
        let asks = self.board.card(id).is_some_and(|c| c.asks);
        let label = if asks { "Idea · asks you" } else { "Idea" };
        let first = idea.said.lines().find(|l| !l.trim().is_empty());
        let title = first.unwrap_or("").trim_start_matches('#').trim();
        let head = PanelHead::new(id.to_string(), FEATURE, title.to_owned(), file)
            .pill(label, turn_tone(turn(Stage::Idea, asks)))
            .on_file(cx.listener(|this, _, w, cx| this.page_file(w, cx)))
            .on_source(cx.listener(|this, _, w, cx| this.page_source(w, cx)))
            .source_mark(spot(|| "page-source".into()))
            .file_mark(spot(|| "page-file".into()))
            .on_close(cx.listener(|this, _, w, cx| {
                this.close_page(cx);
                this.focus_view(w, cx);
            }));
        let mut parts = self.refused_part(cx);
        let begun = seen.as_ref().is_some_and(|s| s.talk.is_some());
        parts.extend(self.talk_parts(seen.as_deref(), Stage::Idea, window, cx));
        if !begun && !self.page.dropping && idea.stage.is_some() {
            let drop = self.end_button(End::Drop, cx);
            let says = "Say below what you want and why. The Shaper makes it a feature with specs, and asks what is still open.";
            parts.push(
                ask_box("What should come of it?", cx)
                    .border_color(t.border_strong)
                    .child(said(says))
                    .child(div().flex().children(drop))
                    .into_any_element(),
            );
        }
        let whole = self.whole(cx)?;
        parts.push(self.facts(id, Stage::Idea, &whole, None, cx));
        let heading = |text: &str| {
            div()
                .mt(px(8.))
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_strong)
                .child(text.to_owned())
        };
        let goal = match &idea.goal {
            Some(g) => {
                let to = g.clone();
                plumb_ui::dotted_link(g.to_string(), cx)
                    .id("idea-goal")
                    .text_size(px(13.))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_node(&to, w, cx)))
                    .into_any_element()
            }
            None => div()
                .child("Not known yet. The Shaper looks for the goal it serves.")
                .into_any_element(),
        };
        parts.push(
            div()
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
                .text_color(t.text_prose)
                .child(heading("Purpose"))
                .child(said(&format!("Your idea, in your words: “{}”", idea.said)))
                .child(heading("Goal"))
                .child(div().flex().child(goal))
                .child(heading("Specs"))
                .child(said(
                    "None yet. The Shaper writes them with you in Discussion.",
                ))
                .into_any_element(),
        );
        let message =
            (idea.stage.is_some() && self.may_talk()).then(|| self.message(false, window, cx));
        Some(self.page_frame(id, head, parts, message))
    }
}

/// What a talk writes: the feature, and the idea it came from.
pub(super) fn talk_files(talk: &Talk, ws: &plumb_core::Workspace) -> Vec<String> {
    let idea = talk.idea.as_ref().and_then(|i| ws.graph().node(i));
    let idea = idea.map(|n| n.file.to_string());
    talk.file.clone().into_iter().chain(idea).collect()
}

/// Each spec that isn't as the owner last saw it: before, now and why (SHAPE-3).
fn changed(all: &[Change], cx: &mut Context<Plumb>) -> AnyElement {
    let t = theme(cx).clone();
    let rows = all.iter().map(|c| {
        let name = format!("changed-{}", c.spec);
        let parts = c.parts.iter().map(|p| {
            let of = match &*p.name {
                "Text" => String::new(),
                name => format!("{name}: "),
            };
            let now = match (&*p.name, &*p.now) {
                ("Text", "") => "not in it any more",
                (_, now) => now,
            };
            before_and_now(&of, &p.before, now, cx)
        });
        let why = c.why.clone();
        div()
            .debug_selector(move || name)
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(3.))
            .child(
                mono(c.spec.clone(), cx)
                    .text_size(px(12.))
                    .text_color(t.text_quiet),
            )
            .children(parts.collect::<Vec<_>>())
            .when(!why.is_empty(), |d| {
                d.child(said(&why).text_color(t.text_aside))
            })
    });
    div()
        .debug_selector(|| "changed".into())
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(8.))
        .child(part_head("Changed in this discussion"))
        .children(rows.collect::<Vec<_>>())
        .into_any_element()
}

#[cfg(test)]
mod tests;
