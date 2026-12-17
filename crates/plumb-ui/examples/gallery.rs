//! Every plumb-ui primitive in every state, next to the token values (architecture §7).
//! `cargo run -p plumb-ui --example gallery`

use gpui_kit::*;
use plumb_ui::tokens::{Tone, color, size as sz};
use plumb_ui::{
    Button, Chip, HoverCard, Look, Pill, RichText, Row, Segment, Segmented, Span, TabItem,
    TabStrip, TextBase, board, caption, dotted_link, graph, id_label, mono, status_bar, theme,
    title_bar, title_bar_control,
};

/// Two runs of selectable text share the window's selection (READ-12).
struct Gallery {
    sel: Vec<gpui_kit::base::TextSelectionHandle>,
    picked: plumb_ui::Picked,
}

fn section(name: &str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(caption(name.to_owned(), cx))
}

fn swatch(name: &'static str, value: u32, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .size(px(18.))
                .rounded(px(3.))
                .border_1()
                .border_color(theme(cx).border_strong)
                .bg(rgb(value)),
        )
        .child(mono(format!("{name} #{value:06X}"), cx).text_color(theme(cx).text_muted))
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let prose = "CHECKOUT-5 clashes with REFERRAL-2, follows #RULE-PRICE, see Billing and the coupon-field design (broken).";
        let spans = vec![
            Span {
                range: 0..10,
                look: Look::Id,
                ..Default::default()
            },
            Span {
                range: 25..35,
                look: Look::Link,
                link: Some(0),
                ..Default::default()
            },
            Span {
                range: 45..56,
                look: Look::Link,
                link: Some(1),
                ..Default::default()
            },
            Span {
                range: 62..69,
                look: Look::Link,
                bold: true,
                link: Some(2),
                ..Default::default()
            },
            Span {
                range: 78..90,
                look: Look::Broken,
                link: Some(3),
                ..Default::default()
            },
            Span {
                range: 91..97,
                italic: true,
                highlight: true,
                ..Default::default()
            },
        ];
        div()
            .id("gallery")
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg_app)
            .text_color(t.text)
            .font_family(t.ui_font.clone())
            .text_size(px(13.))
            .child(
                title_bar(cx)
                    .child("Gallery")
                    .child(title_bar_control(
                        Button::new("bar-on", "Board").ghost().bar().on(true),
                    ))
                    .child(title_bar_control(
                        Button::new("bar-off", "Agents").ghost().bar(),
                    ))
                    .child(div().flex_1())
                    .child(title_bar_control(
                        Button::new("bar-outline", "Pause agents")
                            .kind(plumb_ui::ButtonKind::Outline)
                            .bar(),
                    ))
                    .child(title_bar_control(
                        Button::new("bar-call", "3 need you")
                            .kind(plumb_ui::ButtonKind::Call)
                            .bar(),
                    )),
            )
            .child(
                div()
                    .id("body")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(22.))
                    .child(
                        section("Tokens", cx)
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(14.))
                                    .child(swatch("bg.app", color::BG_APP, cx))
                                    .child(swatch("bg.editor", color::BG_EDITOR, cx))
                                    .child(swatch("bg.panel", color::BG_PANEL, cx))
                                    .child(swatch("bg.chrome", color::BG_CHROME, cx))
                                    .child(swatch("bg.selected", color::BG_SELECTED, cx))
                                    .child(swatch("border", color::BORDER, cx))
                                    .child(swatch("text", color::TEXT, cx))
                                    .child(swatch("text.muted", color::TEXT_MUTED, cx))
                                    .child(swatch("accent", color::ACCENT, cx))
                                    .child(swatch("link", color::LINK, cx))
                                    .child(swatch("id", color::ID, cx))
                                    .child(swatch("warn", color::WARN, cx)),
                            )
                            .child(
                                mono(
                                    format!(
                                        "fonts: ui {} · mono {} · prose {}",
                                        t.ui_font, t.mono_font, t.prose_font
                                    ),
                                    cx,
                                )
                                .text_color(t.text_muted),
                            ),
                    )
                    .child(
                        section("Pills", cx).child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(Pill::new("idea", Tone::Idea))
                                .child(Pill::new("agreed", Tone::Agreed))
                                .child(Pill::new("built", Tone::Built))
                                .child(Pill::new("live", Tone::Live))
                                .child(Pill::new("custom", Tone::Neutral))
                                .child(Pill::new("clash", Tone::Warn))
                                .child(Pill::new("built · PR #318", Tone::Built).dot()),
                        ),
                    )
                    .child(
                        section("Buttons", cx).child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    Button::new("b1", "Send to Claude")
                                        .primary()
                                        .on_click(|_, _, _| {}),
                                )
                                .child(Button::new("b2", "Open").keys("↵").on_click(|_, _, _| {}))
                                .child(
                                    Button::new("b3", "Copy prompt")
                                        .ghost()
                                        .on_click(|_, _, _| {}),
                                )
                                .child(Button::new("b4", "Disabled").disabled(true)),
                        ),
                    )
                    .child(section("Segmented", cx).child(Segmented::new(
                        "seg",
                        vec![Segment::new("Rendered"), Segment::new("Source")],
                        1,
                    )))
                    .child(
                        section("Tab strip", cx).child(
                            TabStrip::new(
                                "tabs",
                                vec![
                                    TabItem::new("checkout.md").closable(),
                                    TabItem::new("referral-credit.md").closable().dirty(true),
                                    TabItem::new("rules.md").closable(),
                                ],
                                Some(1),
                            )
                            .trailing(Button::new("plus", "+").ghost()),
                        ),
                    )
                    .child(
                        section("Rows", cx).child(
                            div()
                                .w(px(sz::PROJECT_PANEL))
                                .bg(t.bg_panel)
                                .flex()
                                .flex_col()
                                .child(Row::new("r1").child("intent"))
                                .child(Row::new("r2").depth(1).child("checkout.md").badge(
                                    div().text_color(t.warn).text_size(px(11.)).child("⚠ 2"),
                                ))
                                .child(
                                    Row::new("r3")
                                        .depth(1)
                                        .selected(true)
                                        .child("referral-credit.md"),
                                )
                                .child(
                                    Row::new("r4")
                                        .depth(1)
                                        .accent(true)
                                        .child(id_label("CHECKOUT-5", cx))
                                        .child("clash"),
                                )
                                .child(
                                    Row::new("r6")
                                        .depth(1)
                                        .child(dotted_link("CHECKOUT", cx))
                                        .child("a link"),
                                )
                                .child(
                                    Row::new("r5").depth(1).child("status.md").badge(
                                        div()
                                            .text_color(t.text_faint)
                                            .text_size(px(11.))
                                            .child("ledger"),
                                    ),
                                ),
                        ),
                    )
                    .child(
                        section("Chips", cx).child(
                            div()
                                .flex()
                                .gap(px(6.))
                                .child(
                                    Chip::new("c1", "intent/features/checkout.md")
                                        .on_remove(|_, _, _| {}),
                                )
                                .child(Chip::new("c2", "CHECKOUT-5 · checkout.md:25")),
                        ),
                    )
                    .child(
                        section("Rich text", cx)
                            .child(div().max_w(px(640.)).child(RichText::new(
                                "rt",
                                prose,
                                spans.clone(),
                                TextBase::prose(cx),
                            )))
                            .child(RichText::new(
                                "rt2",
                                "ui text with REFERRAL-2",
                                vec![Span {
                                    range: 13..23,
                                    look: Look::Link,
                                    link: Some(0),
                                    ..Default::default()
                                }],
                                TextBase::ui(cx),
                            ))
                            // Selectable: drag across both lines; ⌘C copies.
                            .children((0..2).map(|i| {
                                let color = t.selection;
                                RichText::new(
                                    ("sel", i),
                                    if i == 0 {
                                        "Selectable text: drag across this line"
                                    } else {
                                        "and into this one."
                                    },
                                    vec![],
                                    TextBase::prose(cx),
                                )
                                .selectable(plumb_ui::Selectable {
                                    handle: self.sel[i].clone(),
                                    order: i as u64,
                                    picked: self.picked.clone(),
                                    color,
                                })
                            })),
                    )
                    .child(
                        section("Hover card", cx).child(
                            HoverCard::new()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(id_label("REFERRAL-2", cx))
                                        .child(Pill::new("agreed", Tone::Agreed))
                                        .child(div().flex_1())
                                        .child(
                                            mono("referral-credit.md:17", cx)
                                                .text_color(t.text_muted),
                                        ),
                                )
                                .child("Credit can be used together with one coupon.")
                                .child(
                                    div()
                                        .text_color(t.warn)
                                        .text_size(px(12.))
                                        .child("Clashes with CHECKOUT-5"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(6.))
                                        .child(Button::new("o", "Open").keys("↵"))
                                        .child(Button::new("s", "Show in Project"))
                                        .child(Button::new("t", "Send to terminal")),
                                ),
                        ),
                    )
                    .child(
                        section("Checks", cx).child(
                            div()
                                .flex()
                                .flex_col()
                                .w(px(320.))
                                .child(plumb_ui::Select::new("Model", "Opus"))
                                .child(plumb_ui::Check::new("c3", "Read", true))
                                .child(
                                    plumb_ui::Check::new("c4", "release", false)
                                        .note("Cut a release. Use when asked to ship."),
                                ),
                        ),
                    )
                    .child(
                        section("Board", cx)
                            .child(div().w(px(560.)).child(board::says(
                                "Master agent",
                                "SIGNUP can run now.",
                                cx,
                            )))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.))
                                    .w(px(560.))
                                    .h(px(330.))
                                    .child(
                                        board::Column::new(
                                            "Ready",
                                            "Builder can pick it",
                                            Tone::Busy,
                                            1,
                                        )
                                        .child(
                                            board::Card::new(
                                                "SIGNUP",
                                                plumb_ui::Hue::Green,
                                                "Sign in",
                                                "Next to build",
                                            ),
                                        ),
                                    )
                                    .child(
                                        board::Column::new("Accept", "You", Tone::Call, 7)
                                            .child(
                                                board::Card::new(
                                                    "RETRY",
                                                    plumb_ui::Hue::Green,
                                                    "Retry failed cards",
                                                    "Built, waits for you",
                                                )
                                                .call(true)
                                                .chosen(true)
                                                .on_click(|_, _, _| {}),
                                            )
                                            .more("… 6 more", |_, _, _| {}),
                                    )
                                    .child(board::Column::new("Done", "Merged", Tone::Good, 0)),
                            )
                            .child(board::work(
                                "CHECKOUT",
                                plumb_ui::Hue::Green,
                                "Checkout",
                                "Building · Edit cart.ts · 12 min",
                                false,
                                cx,
                            )),
                    )
                    .child(section("Graph", cx).child({
                        use graph::{Line, Node, Part};
                        use plumb_ui::Hue;
                        const PAID: &str = "Every cart ends in a paid order, whatever goes wrong.";
                        let at = |x: f32, y: f32, w: f32, h: f32, n: AnyElement| {
                            let place = div().absolute().left(px(x)).top(px(y));
                            place.w(px(w)).h(px(h)).child(n)
                        };
                        let part = |id: &'static str, text: &'static str, good: bool| Part {
                            id: id.into(),
                            text: text.into(),
                            state: Some((if good { "proven" } else { "not yet" }.into(), good)),
                        };
                        let row = |id: &'static str, title: &'static str, stage, tone| {
                            Node::new(id, title, Hue::Green)
                                .pill(stage, tone)
                                .part(part("PART-1", "The first thing it has to do", true))
                        };
                        let tall = graph::height_of(graph::serif_lines(220., PAID, cx));
                        let box_h = graph::height_of(3);
                        let lines = vec![
                            Line::Holds {
                                from: (220., 102.),
                                to: (262., 43.),
                            },
                            Line::Holds {
                                from: (220., 102.),
                                to: (262., 217.),
                            },
                            Line::Arrow {
                                from: (652., 43.),
                                to: (652., 120.),
                                out: 26.,
                            },
                        ];
                        div()
                            .relative()
                            .w(px(720.))
                            .h(px(350.))
                            .child(graph::lines(lines, 1., cx))
                            .child(at(
                                0.,
                                102. - tall / 2.,
                                220.,
                                tall,
                                Node::new("MISSION-PAID", PAID, Hue::Purple)
                                    .serif()
                                    .pill("1 of 4 done", Tone::Rest)
                                    .into_any_element(),
                            ))
                            .child(at(
                                262.,
                                0.,
                                390.,
                                box_h,
                                row("RETRY", "Retry failed cards", "Discussion", Tone::Call)
                                    .into_any_element(),
                            ))
                            .child(at(
                                262.,
                                98.,
                                390.,
                                box_h,
                                row("CHECKOUT", "Checkout", "Executing", Tone::Busy)
                                    .chosen(true)
                                    .into_any_element(),
                            ))
                            .child(at(
                                262.,
                                196.,
                                390.,
                                48.,
                                graph::more_box(
                                    "more".into(),
                                    "… 14 more".into(),
                                    "3 ready, 11 done".into(),
                                    Hue::Green,
                                    false,
                                    1.,
                                    cx,
                                )
                                .into_any_element(),
                            ))
                            .child(at(
                                262.,
                                256.,
                                390.,
                                box_h,
                                row("GIFT", "Gift wrapping", "Decided", Tone::Rest)
                                    .faint(true)
                                    .into_any_element(),
                            ))
                            .child(at(
                                0.,
                                256.,
                                117.,
                                box_h * 0.3,
                                row("SMALL", "Too small for words", "Done", Tone::Good)
                                    .zoom(0.3)
                                    .into_any_element(),
                            ))
                    }))
                    .child(
                        section("Page beside a view", cx).child(
                            div().w(px(420.)).child(
                                plumb_ui::PanelHead::new(
                                    "GROW-ORDERS",
                                    plumb_ui::Hue::Blue,
                                    "Grow paid orders",
                                    "intent/goals/grow-orders.md",
                                )
                                .pill("2 of 5 done", Tone::Rest)
                                .on_file(|_, _, _| {})
                                .on_source(|_, _, _| {})
                                .on_close(|_, _, _| {}),
                            ),
                        ),
                    )
                    .child(section("Parts of a page", cx).child({
                        use plumb_ui::page::{
                            ask_box, before_and_now, fact, outcome, part_head, point,
                        };
                        use plumb_ui::{Choice, Went};
                        let button = |id: &'static str, label: &'static str| {
                            Button::new(id, label).tall(40.)
                        };
                        let outline = plumb_ui::ButtonKind::Outline;
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .w(px(488.))
                            .text_size(px(14.))
                            .child(
                                ask_box("How long should the cart wait?", cx)
                                    .child(
                                        Choice::new("c-30", "30 minutes", true)
                                            .tag("Recommended")
                                            .note("Enough time to fetch another card."),
                                    )
                                    .child(Choice::new("c-no", "Something else", false))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(10.))
                                            .child(button("p-answer", "Answer").primary())
                                            .child(
                                                button("p-off", "Accept").primary().disabled(true),
                                            )
                                            .child(button("p-back", "Send back").kind(outline)),
                                    ),
                            )
                            .child(point("What is merged stays as it is."))
                            .child(part_head("Changed in this discussion"))
                            .child(before_and_now(
                                "",
                                "Credit works with every coupon",
                                "Credit works with one coupon",
                                cx,
                            ))
                            .child(part_head("What the Validator found"))
                            .child(outcome("Passed", Went::Good, 70., "It works.", cx))
                            .child(outcome("Failed", Went::Bad, 70., "It doesn't.", cx))
                            .child(outcome("Now", Went::Now, 70., "Edit cart.ts", cx))
                            .child(outcome("Next", Went::Later, 70., "Hand over", cx))
                            .child(fact("Needs first", "Nothing", cx))
                    }))
                    .child(
                        section("Whose turn", cx).child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(22.))
                                .child(plumb_ui::legend("Your turn", Tone::Call))
                                .child(plumb_ui::legend("Agents’ turn", Tone::Busy))
                                .child(plumb_ui::legend("Waiting", Tone::Rest))
                                .child(plumb_ui::legend("Done", Tone::Good))
                                .child(Pill::new("Accept", Tone::Call).strong())
                                .child(Pill::new("Checking", Tone::Busy).strong())
                                .child(Pill::new("Idea", Tone::Rest).strong())
                                .child(Pill::new("Done", Tone::Good).strong())
                                .child(Button::new("tall-sign", "+").tall(34.))
                                .child(Button::new("tall-send", "Send").tall(42.))
                                .child(
                                    Button::new("tall-on", "All")
                                        .kind(plumb_ui::ButtonKind::Outline)
                                        .tall(32.)
                                        .on(true),
                                )
                                .child(
                                    Button::new("tall-off", "Done 11")
                                        .kind(plumb_ui::ButtonKind::Outline)
                                        .tall(32.),
                                ),
                        ),
                    )
                    .child(
                        section("Menu", cx).child(
                            div().w(px(220.)).child(
                                plumb_ui::Menu::new(
                                    "menu",
                                    vec![
                                        plumb_ui::MenuItem::new("Open"),
                                        plumb_ui::MenuItem::new("Show in Project"),
                                        plumb_ui::MenuItem::new("Copy ID").separated(),
                                        plumb_ui::MenuItem::new("Send to terminal"),
                                    ],
                                )
                                .highlight(Some(1)),
                            ),
                        ),
                    )
                    .child(section("Diagram", cx).child({
                        use plumb_ui::{Diagram, DiagramEdge, DiagramNode, Flow, Line, NodeShape};
                        let node = |label: &str, shape| DiagramNode {
                            label: label.to_owned().into(),
                            shape,
                        };
                        let edge = |from, to, label: Option<&str>, line| DiagramEdge {
                            from,
                            to,
                            label: label.map(|l| l.to_owned().into()),
                            line,
                            arrow: true,
                        };
                        Diagram::new(
                            vec![
                                node("Start", NodeShape::Circle),
                                node("Read intent", NodeShape::Box),
                                node("Issues?", NodeShape::Diamond),
                                node("Fix with Claude", NodeShape::Box),
                                node("Ship", NodeShape::Round),
                            ],
                            vec![
                                edge(0, 1, Some("open repo"), Line::Solid),
                                edge(1, 2, None, Line::Solid),
                                edge(2, 3, Some("yes"), Line::Solid),
                                edge(2, 4, Some("no"), Line::Dotted),
                                edge(3, 1, None, Line::Thick),
                            ],
                            Flow::Down,
                        )
                    }))
                    .child(
                        section("Status bar", cx).child(
                            status_bar(cx)
                                .child(div().text_color(t.warn).child("⚠ 9 issues"))
                                .child("intent: 4 goals · 4 features · 11 specs · 5 rules")
                                .child(div().flex_1())
                                .child("parsed 2 s ago"),
                        ),
                    ),
            )
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            plumb_ui::theme::init(cx);
            let bounds = Bounds::centered(None, size(px(1100.), px(860.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("plumb-ui gallery".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(12.), px(11.))),
                }),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |_, cx| {
                cx.new(|cx| Gallery {
                    sel: vec![
                        gpui_kit::base::TextSelectionHandle::new("", cx),
                        gpui_kit::base::TextSelectionHandle::new("", cx),
                    ],
                    picked: Default::default(),
                })
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
