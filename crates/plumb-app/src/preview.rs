//! The Preview tab: an HTML design rendered by the system web view (PREVIEW-1..8,
//! DEC-WEBVIEW). The page itself is a native view drawn above the window; everything around
//! it (the states bar, the width buttons) is GPUI.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use plumb_core::NodeKind;
use plumb_core::model::NodeData;
use plumb_ui::{Segment, Segmented, id_label, theme};
use plumb_web::{Frame, WebView};

use crate::app::{HoverKey, Mode, Plumb, View};
use crate::present;

/// The page widths a Preview can show (PREVIEW-5): Fit, then Desktop, Tablet and Mobile.
pub const WIDTHS: [(&str, Option<f32>); 4] = [
    ("Fit", None),
    ("Desktop", Some(1280.)),
    ("Tablet", Some(768.)),
    ("Mobile", Some(375.)),
];

/// A Preview tab's page and what the tab remembers about it.
#[derive(Default)]
pub struct Preview {
    /// Made the first time the tab is drawn, so the web engine starts only when a Preview
    /// opens (PREVIEW-1).
    pub web: Option<Rc<WebView>>,
    /// Index into [`WIDTHS`], kept per tab.
    pub width: usize,
    /// The state last clicked in the bar.
    pub state: Option<usize>,
    /// A picture of the page, drawn in its place while something must draw above it
    /// (PREVIEW-7), and for screenshots.
    pub still: Option<Arc<Image>>,
    /// A picture has been asked for and hasn't come yet.
    pub asked: bool,
    /// When the page and the design-system files were last loaded (PREVIEW-3).
    stamp: Vec<(PathBuf, Option<SystemTime>)>,
    /// Where the page was placed in the last frame.
    pub frame: Rc<Cell<Option<Frame>>>,
}

/// The files a design's look depends on: itself and everything in `designs/system/`.
fn stamp(file: &Path, system: &Path) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let mut out = vec![(file.to_owned(), mtime(file))];
    let mut dirs = vec![system.to_owned()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else {
                out.push((p.clone(), mtime(&p)));
            }
        }
    }
    out.sort();
    out
}

/// Where the page goes inside `area`, for a width choice: the whole area for Fit, else
/// centred and no wider than the area (PREVIEW-5).
pub fn place(area: Bounds<Pixels>, width: Option<f32>) -> Frame {
    let aw = f32::from(area.size.width);
    let w = width.map_or(aw, |w| w.min(aw));
    Frame {
        x: f64::from(f32::from(area.origin.x) + (aw - w) / 2.),
        y: f64::from(f32::from(area.origin.y)),
        w: f64::from(w),
        h: f64::from(f32::from(area.size.height)),
    }
}

/// The JavaScript that scrolls a `data-state` section to the top (PREVIEW-4).
pub fn scroll_to_state(name: &str) -> String {
    let quoted = serde_json::to_string(name).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(function(){{var n={quoted};var e=Array.prototype.find.call(\
         document.querySelectorAll('[data-state]'),function(x){{return x.getAttribute('data-state')===n}});\
         if(e)e.scrollIntoView({{block:'start'}});return String(!!e)}})()"
    )
}

impl Plumb {
    /// The intent folder's `designs/` folder, absolute.
    fn designs_dir(&self, cx: &App) -> Option<PathBuf> {
        let p = self.project(cx)?;
        Some(p.abs(&format!("{}/designs", p.ws.config().root)))
    }

    /// Whether `path` opens in a Preview tab: an HTML design, where the web view exists
    /// (PREVIEW-1, PREVIEW-8).
    pub fn previewable(&self, path: &str, cx: &App) -> bool {
        let Some(p) = self.project(cx) else {
            return false;
        };
        let html = path.ends_with(".html") || path.ends_with(".htm");
        let designs = format!("{}/designs/", p.ws.config().root);
        plumb_web::available() && html && path.starts_with(&designs)
    }

    /// Opens a file in the system browser: designs where there is no web view, and the
    /// Designs view's double-click everywhere (PREVIEW-8).
    pub fn open_in_browser(&self, path: &str, cx: &App) {
        if let Some(p) = self.project(cx) {
            cx.open_with_system(&p.abs(path));
        }
    }

    /// Whether something is open that must draw above the page (PREVIEW-7).
    pub fn overlay_open(&self) -> bool {
        self.quick.is_some() || self.hover.shown.is_some() || self.menu.is_some() || self.still_all
    }

    /// Each frame: only the active Preview of the Read view is on screen, and while an
    /// overlay is open it is a picture, so the overlay draws above it (PREVIEW-7).
    pub fn sync_previews(&mut self, cx: &mut Context<Self>) {
        let overlay = self.overlay_open();
        let active = self.active;
        let read = self.view == View::Read;
        for (ix, tab) in self.tabs.iter_mut().enumerate() {
            let Some(web) = tab.preview.web.clone() else {
                continue;
            };
            let shown = read && ix == active && tab.mode == Mode::Rendered;
            if !shown {
                web.set_visible(false);
                tab.preview.still = None;
                continue;
            }
            if !overlay {
                tab.preview.still = None;
                continue;
            }
            if tab.preview.still.is_none() && !tab.preview.asked {
                tab.preview.asked = true;
                let (tx, rx) = async_channel::bounded::<Option<Vec<u8>>>(1);
                web.snapshot(Box::new(move |png| {
                    let _ = tx.try_send(png);
                }));
                let path = tab.path.clone();
                cx.spawn(async move |this, cx| {
                    let png = rx.recv().await.ok().flatten();
                    let _ = this.update(cx, |this, cx| {
                        if let Some(tab) = this.tabs.iter_mut().find(|t| t.path == path) {
                            tab.preview.asked = false;
                            tab.preview.still =
                                png.map(|b| Arc::new(Image::from_bytes(ImageFormat::Png, b)));
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    /// After files change: reload each Preview whose design or design system changed, at
    /// the same scroll position (PREVIEW-3).
    pub fn reload_previews(&mut self, cx: &App) {
        let Some(system) = self.designs_dir(cx).map(|d| d.join("system")) else {
            return;
        };
        let Some(p) = self.project(cx) else { return };
        let files: Vec<PathBuf> = self.tabs.iter().map(|t| p.abs(&t.path)).collect();
        for (tab, file) in self.tabs.iter_mut().zip(files) {
            let Some(web) = &tab.preview.web else {
                continue;
            };
            let now = stamp(&file, &system);
            if now != tab.preview.stamp {
                tab.preview.stamp = now;
                web.reload();
            }
        }
    }

    /// The Preview tab's body: the states and widths bar, then the page.
    pub fn render_preview(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = theme(cx).clone();
        let Some(path) = self.tabs.get(ix).map(|t| t.path.clone()) else {
            return div().into_any_element();
        };
        let file = self.project(cx).map(|p| p.abs(&path));
        let dir = self.designs_dir(cx);
        if let (Some(tab), Some(file), Some(dir)) = (self.tabs.get_mut(ix), file, dir)
            && tab.preview.web.is_none()
        {
            match WebView::new(window, &dir) {
                Some(web) => {
                    web.load(&file);
                    tab.preview.stamp = stamp(&file, &dir.join("system"));
                    tab.preview.web = Some(Rc::new(web));
                }
                None => eprintln!("plumb: no web view for {path}"),
            }
        }
        let Some(tab) = self.tabs.get(ix) else {
            return div().into_any_element();
        };
        let width = tab.preview.width;
        let picked = tab.preview.state;
        let web = tab.preview.web.clone();
        let still = tab.preview.still.clone();
        let frame = tab.preview.frame.clone();

        // The design's states, from its `data-state` sections (PREVIEW-4).
        let states: Vec<(String, Vec<String>)> = self
            .project(cx)
            .and_then(|p| {
                let mut nodes = p.ws.graph().nodes.iter();
                nodes.find_map(|n| match &n.data {
                    NodeData::Design(d) if *n.file == *path => Some(&d.states),
                    _ => None,
                })
            })
            .map(|states| {
                let links = |s: &plumb_core::model::DesignState| {
                    let all = s.specs.iter().chain(&s.rules);
                    (s.name.clone(), all.map(|x| x.to_string()).collect())
                };
                states.iter().map(links).collect()
            })
            .unwrap_or_default();

        let mut bar = div()
            .h(px(32.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(14.))
            .border_b_1()
            .border_color(t.border);
        if states.is_empty() {
            bar = bar.child(div().text_color(t.text_faint).child("No states"));
        } else {
            let names: Vec<String> = states.iter().map(|s| s.0.clone()).collect();
            let me = cx.entity().downgrade();
            bar = bar.child(
                Segmented::new(
                    "preview-states",
                    names.iter().map(|n| Segment::new(n.clone())).collect(),
                    picked.unwrap_or(usize::MAX),
                )
                .on_select(move |i, _, cx| {
                    let _ = me.update(cx, |this, cx| this.pick_state(ix, i, cx));
                }),
            );
            if let Some((_, ids)) = picked.and_then(|i| states.get(i)) {
                for (n, id) in ids.iter().enumerate() {
                    bar = bar.child(self.state_link(n, id, cx));
                }
            }
        }
        let me = cx.entity().downgrade();
        bar = bar.child(div().flex_1()).child(
            Segmented::new(
                "preview-width",
                WIDTHS.iter().map(|(n, _)| Segment::new(*n)).collect(),
                width,
            )
            .on_select(move |i, _, cx| {
                let _ = me.update(cx, |this, cx| {
                    if let Some(tab) = this.tabs.get_mut(ix) {
                        tab.preview.width = i;
                    }
                    cx.notify();
                });
            }),
        );

        let want = WIDTHS.get(width).and_then(|w| w.1);
        let shown_still = still.clone();
        let page = div()
            .flex_1()
            .min_h_0()
            .relative()
            .bg(t.bg_app)
            .child(
                canvas(
                    move |bounds, _, _| {
                        let f = place(bounds, want);
                        frame.set(Some(f));
                        if let Some(web) = &web {
                            web.set_frame(f);
                            web.set_visible(shown_still.is_none());
                        }
                        f
                    },
                    |_, _, _, _| {},
                )
                .size_full(),
            )
            .when_some(still.zip(tab.preview.frame.get()), |d, (pic, f)| {
                // The picture of the page, placed as the page is, while an overlay is open.
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .flex()
                        .justify_center()
                        .child(img(pic).w(px(f.w as f32)).h(px(f.h as f32))),
                )
            });
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(bar)
            .child(page)
            .into_any_element()
    }

    fn state_link(&self, n: usize, id: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let to = self
            .project(cx)
            .and_then(|p| p.ws.graph().node(id).map(present::link_to));
        let key = HoverKey::Id(id.to_owned());
        let me = cx.entity().downgrade();
        div()
            .id(("preview-link", n))
            .px(px(5.))
            .rounded(px(3.))
            .bg(t.bg_chrome)
            .hover(|s| s.bg(t.bg_hover_row))
            .child(id_label(id.to_owned(), cx))
            .on_hover(move |over, w, cx| {
                let pos = w.mouse_position();
                let key = over.then(|| key.clone());
                let _ = me.update(cx, |this, cx| this.hover_at(key, pos, cx));
            })
            .on_click(cx.listener(move |this, _, w, cx| {
                if let Some(to) = &to {
                    this.go_to(to, w, cx);
                }
            }))
    }

    /// Clicking a state scrolls the page to it and lists what it proves (PREVIEW-4).
    pub fn pick_state(&mut self, ix: usize, i: usize, cx: &mut Context<Self>) {
        let name = self.project(cx).and_then(|p| {
            let path = self.tabs.get(ix)?.path.as_str();
            let g = p.ws.graph();
            let n = g
                .nodes
                .iter()
                .find(|n| n.kind == NodeKind::Design && *n.file == *path)?;
            let NodeData::Design(d) = &n.data else {
                return None;
            };
            d.states.get(i).map(|s| s.name.clone())
        });
        let Some(tab) = self.tabs.get_mut(ix) else {
            return;
        };
        tab.preview.state = Some(i);
        if let (Some(web), Some(name)) = (&tab.preview.web, name) {
            web.eval(&scroll_to_state(&name), None);
        }
        cx.notify();
    }

    /// Runs `js` in the active tab's page, for screenshot-run checks. False with no page.
    #[cfg(feature = "shot")]
    pub fn preview_eval(&self, js: &str, done: plumb_web::Done<String>) -> bool {
        match self
            .tabs
            .get(self.active)
            .and_then(|t| t.preview.web.clone())
        {
            Some(web) => {
                web.eval(js, Some(done));
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Frame, place, scroll_to_state};
    use gpui_kit::{Bounds, Pixels, point, px, size};

    fn area(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn widths_centre_the_page_and_never_overflow() {
        let a = area(200., 60., 900., 700.);
        assert_eq!(
            place(a, None),
            Frame {
                x: 200.,
                y: 60.,
                w: 900.,
                h: 700.
            }
        );
        assert_eq!(
            place(a, Some(375.)),
            Frame {
                x: 462.5,
                y: 60.,
                w: 375.,
                h: 700.
            }
        );
        assert_eq!(
            place(a, Some(1280.)),
            Frame {
                x: 200.,
                y: 60.,
                w: 900.,
                h: 700.
            }
        );
    }

    #[test]
    fn state_names_are_quoted() {
        let js = scroll_to_state("in\"valid");
        assert!(js.contains(r#"var n="in\"valid";"#), "{js}");
    }
}
