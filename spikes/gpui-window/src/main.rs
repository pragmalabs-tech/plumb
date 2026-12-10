//! M1.5 GPUI spike (architecture O1): the pinned stack builds, opens Plumb's layout with the
//! design tokens, and reports the time to the first frame. `SPIKE_EXIT=1` quits after it.

use std::time::Instant;

use gpui_kit::*;
use plumb_ui::tokens::{color, size as sz};

struct Shell {
    started: Instant,
    reported: bool,
}

fn bar(h: f32) -> Div {
    div()
        .h(px(h))
        .flex()
        .items_center()
        .px_3()
        .bg(rgb(color::BG_CHROME))
        .border_color(rgb(color::BORDER))
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if !self.reported {
            self.reported = true;
            println!("first frame after {:?}", self.started.elapsed());
            if std::env::var_os("SPIKE_EXIT").is_some() {
                window.on_next_frame(|_, cx| cx.quit());
            }
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(color::BG_APP))
            .text_color(rgb(color::TEXT))
            .text_size(px(13.))
            .child(bar(sz::TITLE_BAR).border_b_1().child("shopfront  ·  main"))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .child(
                        div()
                            .w(px(sz::PROJECT_PANEL))
                            .p_2()
                            .bg(rgb(color::BG_PANEL))
                            .border_r_1()
                            .border_color(rgb(color::BORDER))
                            .child("intent"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p_4()
                            .bg(rgb(color::BG_EDITOR))
                            .child(div().text_color(rgb(color::ID)).child("CHECKOUT-5"))
                            .child("Only one coupon applies per order."),
                    )
                    .child(
                        div()
                            .w(px(sz::DOCK_MIN))
                            .p_2()
                            .bg(rgb(color::BG_PANEL))
                            .border_l_1()
                            .border_color(rgb(color::BORDER))
                            .child("Terminal"),
                    ),
            )
            .child(
                bar(sz::STATUS_BAR)
                    .border_t_1()
                    .text_color(rgb(color::TEXT_MUTED))
                    .child("9 issues · intent: 4 whys · 4 features · 11 whats"),
            )
    }
}

fn main() {
    let started = Instant::now();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |_, cx| {
                cx.new(|_| Shell {
                    started,
                    reported: false,
                })
            })
            // Opening is async; the doc example's `.expect` no longer compiles.
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
