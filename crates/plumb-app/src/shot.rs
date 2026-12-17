//! Dev only (feature `shot`): play `PLUMB_STEPS` and save frames to `PLUMB_SHOT` (a folder).
//! Steps are separated by `|`: `open PATH`, `goto ID`, `view read|project|board|agents`, `source`,
//! `hover LABEL`, `choose ID`, `feature ID`, `press card-ID|node-ID` or a button or field of the page by its name (the mouse, where it was drawn), `expect page ID|none`, `expect source PATH`, `expect file PATH` (open, not in Source), `expect view NAME`, `expect terminal`, `expect no terminal`, `expect issues N` (the list shows, with that many) `expect button NAME` (of the page also `NAME is on|off`: whether it can be pressed) and `expect no button NAME` (no picture unless it's so), `until` with the same words (waits for it, at most 20 s), `keep` (this frame shows small under the picture) or `keep page` (the open page shows there as large as it is), `more GOAL`, `fit`, `fold KEY`, `dock WIDTH`, `save`, `link LABEL N`, `menu WHAT ARG`, `focus panel`, `mainmenu ITEM` (what that item of the app's own menus does, such as Terminal), `closedock`, `scroll X Y BY`, `key NAME`, `issue N`, `type TEXT`, `wait MS`, `ready`, `move X Y`, `drag X1 Y1 X2 Y2`, `click X Y [N|s]`, `rclick X Y`, `page JS` (prints what the
//! design's page gives), `pstate N`, `width N`, `shot NAME`, `quit`.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::*;

use crate::app::{DockTab, Goto, HoverKey, Mode, Plumb, View};
use crate::sheet::{self, Frame};
use crate::spot;

/// Draws a frame now, without waiting for macOS to ask for one. `render_to_image` gives the last
/// frame drawn, which in a covered window is the first one the app ever drew.
fn draw(window: &mut Window, cx: &mut App) {
    spot::forget();
    window.refresh();
    window.draw(cx).clear(cx);
}

/// No picture may be taken of something else than it says.
fn give_up(why: String) -> ! {
    eprintln!("plumb: {why}");
    std::process::exit(1);
}

/// Whether the screen is what a step says, as a person would see it.
fn is_so(what: &str, view: &Entity<Plumb>, cx: &App) -> bool {
    let this = view.read(cx);
    let open = this.page.open.as_deref();
    let shows = |id| spot::at(&format!("page-{id}")).is_some();
    let terminal = this.terminal_shows && this.dock_tab == DockTab::Terminal;
    match what.split_once(' ') {
        Some(("page", "none")) => !open.is_some_and(shows),
        Some(("page", id)) => open == Some(id) && shows(id),
        Some(("button", name)) => spot::at(name).is_some(),
        Some(("view", name)) => format!("{:?}", this.view).to_lowercase() == name,
        Some(("no", "terminal")) => !terminal,
        Some(("no", what)) if what.starts_with("button ") => !is_so(what, view, cx),
        Some(("issues", n)) => {
            let g = this.project(cx).map(|p| p.ws.graph());
            let all = g.map_or(0, |g| g.issues.iter().filter(|i| !i.ignored).count());
            this.dock_tab == DockTab::Issues && this.fix.is_none() && all.to_string() == n
        }
        Some(("file", path)) => {
            let tab = this.tabs.get(this.active);
            this.view == View::Read
                && tab.is_some_and(|t| t.path == path && t.mode == Mode::Rendered)
        }
        None if what == "terminal" => terminal,
        Some(("source", path)) => {
            let tab = this.tabs.get(this.active);
            this.view == View::Read && tab.is_some_and(|t| t.path == path && t.mode == Mode::Source)
        }
        _ => give_up(format!("can't tell whether {what:?}")),
    }
}

/// Whether the page of an open design is still missing from what GPUI draws.
fn lacks_still(this: &Plumb) -> bool {
    this.view == View::Read
        && this.tabs.get(this.active).is_some_and(|t| {
            t.preview.web.is_some() && t.mode == Mode::Rendered && t.preview.still.is_none()
        })
}

/// Gets the screen ready for a frame. A Preview's page is a native view, which `render_to_image`
/// can't see, so it's drawn as its picture until `live` (PREVIEW-1). `always` draws the later
/// frames also when no design is open.
async fn settle(view: &Entity<Plumb>, always: bool, cx: &mut AsyncWindowContext) {
    let wait =
        |cx: &AsyncWindowContext, ms| cx.background_executor().timer(Duration::from_millis(ms));
    let _ = cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.still_all = true;
            cx.notify();
        })
    });
    for _ in 0..40 {
        // A covered window draws nothing by itself, and the picture is asked for as it draws.
        let _ = cx.update(draw);
        wait(cx, 100).await;
        if !cx
            .update(|_, cx| lacks_still(view.read(cx)))
            .unwrap_or(false)
        {
            break;
        }
    }
    if cx
        .update(|_, cx| lacks_still(view.read(cx)))
        .unwrap_or(false)
    {
        give_up("the open design gave no picture of its page".into());
    }
    let page = cx.update(|_, cx| {
        let this = view.read(cx);
        let tab = this.tabs.get(this.active);
        tab.is_some_and(|t| t.preview.still.is_some())
    });
    let page = page.unwrap_or(false);
    // Some places are known only once a frame is drawn (the graph, a list that scrolls to its
    // row, a design's picture), so the frame is a later one.
    for _ in 0..if always || page { 5 } else { 0 } {
        let _ = cx.update(draw);
        wait(cx, 50).await;
    }
}

/// The page itself again, after `settle`.
fn live(view: &Entity<Plumb>, cx: &mut AsyncWindowContext) {
    let _ = cx.update(|_, cx| {
        view.update(cx, |this, cx| {
            this.still_all = false;
            cx.notify();
        })
    });
}

pub fn run(view: Entity<Plumb>, window: &mut Window, cx: &mut App) {
    let Some(steps) = std::env::var("PLUMB_STEPS").ok() else {
        return;
    };
    let dir = PathBuf::from(std::env::var("PLUMB_SHOT").unwrap_or_else(|_| ".".into()));
    let steps: Vec<String> = steps
        .split('|')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    // macOS asks for no frames while a window is covered or the screen is off, so `draw` makes
    // them. In front, the window also shows what the steps do.
    cx.activate(true);
    window.activate_window();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor()
                .timer(Duration::from_millis(600))
                .await;
            let mut kept: Vec<Frame> = Vec::new();
            for step in steps {
                // Each step acts on what the one before it left on screen.
                let _ = cx.update(draw);
                let (mut cmd, arg) = step.split_once(' ').unwrap_or((step.as_str(), ""));
                let mut arg = arg.to_owned();
                if cmd == "press" {
                    let Some(b) = spot::at(&arg) else {
                        give_up(format!("{arg:?} isn't on the screen"));
                    };
                    let p = b.center();
                    (cmd, arg) = ("click", format!("{} {}", p.x.as_f32(), p.y.as_f32()));
                }
                if cmd == "until" {
                    for _ in 0..200 {
                        if cx.update(|_, cx| is_so(&arg, &view, cx)).unwrap_or(false) {
                            break;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                        let _ = cx.update(draw);
                    }
                }
                if matches!(cmd, "expect" | "until") {
                    if !cx.update(|_, cx| is_so(&arg, &view, cx)).unwrap_or(false) {
                        give_up(format!(
                            "expected {arg}, and the screen shows something else"
                        ));
                    }
                    continue;
                }
                if cmd == "keep" {
                    settle(&view, false, cx).await;
                    let _ = cx.update(draw);
                    let frame = cx.update(|window, _| {
                        (window.viewport_size().width, window.render_to_image())
                    });
                    let (wide, frame) = match frame {
                        Ok((wide, Ok(img))) => {
                            let frame = Frame {
                                width: img.width() as usize,
                                height: img.height() as usize,
                                rgba: img.into_raw(),
                            };
                            (wide, frame)
                        }
                        e => give_up(format!("no frame to keep: {e:?}")),
                    };
                    live(&view, cx);
                    kept.push(if arg == "page" {
                        let Some(b) = spot::at("panel") else {
                            give_up("there is no page to keep".into());
                        };
                        let px = |p: Pixels| (p / wide * frame.width as f32).round() as usize;
                        frame.right_part(px(b.left()), px(b.top()), px(b.size.height))
                    } else {
                        frame.small()
                    });
                    continue;
                }
                if cmd == "wait" {
                    let ms = arg.parse().unwrap_or(300);
                    cx.background_executor()
                        .timer(Duration::from_millis(ms))
                        .await;
                    continue;
                }
                if cmd == "key" {
                    // One named key, such as `down` or `enter`.
                    // `cmd-a` and the like parse with their modifiers.
                    let mut k = Keystroke::default();
                    let mut parts: Vec<&str> = arg.split('-').collect();
                    k.key = parts.pop().unwrap_or("").to_owned();
                    for m in parts {
                        match m {
                            "cmd" => k.modifiers.platform = true,
                            "shift" => k.modifiers.shift = true,
                            "alt" => k.modifiers.alt = true,
                            "ctrl" => k.modifiers.control = true,
                            _ => {}
                        }
                    }
                    let _ = cx.update(|window, cx| {
                        window.dispatch_keystroke(k, cx);
                    });
                    cx.background_executor()
                        .timer(Duration::from_millis(150))
                        .await;
                    continue;
                }
                if cmd == "page" {
                    // `page JS`: run JS in the active Preview and print its string result.
                    let (tx, rx) = async_channel::bounded::<Option<String>>(1);
                    let ran = cx
                        .update(|_, cx| {
                            view.read(cx).preview_eval(
                                &arg,
                                Box::new(move |v| {
                                    let _ = tx.try_send(v);
                                }),
                            )
                        })
                        .unwrap_or(false);
                    let got = if ran {
                        rx.recv().await.ok().flatten()
                    } else {
                        None
                    };
                    let ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis());
                    eprintln!("plumb: page {arg} => {got:?} @{ms}");
                    continue;
                }
                if cmd == "ready" {
                    // `ready`: wait (up to 10 s) until the project has loaded, so the steps
                    // after it don't race the first parse.
                    for _ in 0..100 {
                        let loaded = cx
                            .update(|_, cx| view.read(cx).project(cx).is_some())
                            .unwrap_or(false);
                        if loaded {
                            break;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(300))
                        .await;
                    continue;
                }
                if cmd == "move" {
                    // `move X Y`: the pointer, with no button, so hover depends on the steps
                    // and not on where the real pointer happens to be.
                    let n: Vec<f32> = arg.split(' ').filter_map(|s| s.parse().ok()).collect();
                    let p = point(px(*n.first().unwrap_or(&0.)), px(*n.get(1).unwrap_or(&0.)));
                    let _ = cx.update(|window, cx| {
                        window.dispatch_event(
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position: p,
                                pressed_button: None,
                                modifiers: Modifiers::default(),
                            }),
                            cx,
                        );
                    });
                    continue;
                }
                if cmd == "mainmenu" {
                    // macOS draws that menu, so no mouse of ours reaches it. This sends the
                    // action the item carries, as macOS does when it's chosen.
                    let mut items = crate::app::menus().into_iter().flat_map(|m| m.items);
                    let action = items.find_map(|i| match i {
                        MenuItem::Action { name, action, .. } if *name == *arg => Some(action),
                        _ => None,
                    });
                    let Some(action) = action else {
                        give_up(format!("there is no {arg:?} in the app's menus"));
                    };
                    let _ = cx.update(|window, cx| window.dispatch_action(action, cx));
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    continue;
                }
                if cmd == "scroll" {
                    // `scroll X Y BY`: the wheel over a point, up when BY is above 0.
                    let n: Vec<f32> = arg.split(' ').filter_map(|s| s.parse().ok()).collect();
                    let at = |i: usize| px(*n.get(i).unwrap_or(&0.));
                    let _ = cx.update(|window, cx| {
                        window.dispatch_event(
                            PlatformInput::Scroll(ScrollEvent {
                                position: point(at(0), at(1)),
                                delta: ScrollDelta::Pixels(point(px(0.), at(2))),
                                ..Default::default()
                            }),
                            cx,
                        );
                    });
                    continue;
                }
                if cmd == "drag" || cmd == "click" || cmd == "rclick" {
                    // `drag X1 Y1 X2 Y2` with the left button; `click X Y [N]` (N clicks, shift
                    // if N is `s`); `rclick X Y`. Window coordinates in points.
                    let n: Vec<f32> = arg.split(' ').filter_map(|s| s.parse().ok()).collect();
                    let shift = arg.ends_with(" s");
                    let at = |i: usize| {
                        point(
                            px(*n.get(i).unwrap_or(&0.)),
                            px(*n.get(i + 1).unwrap_or(&0.)),
                        )
                    };
                    let mods = Modifiers {
                        shift,
                        ..Default::default()
                    };
                    let (button, from, to, clicks) = match cmd {
                        "drag" => (MouseButton::Left, at(0), at(2), 1),
                        "rclick" => (MouseButton::Right, at(0), at(0), 1),
                        _ => (
                            MouseButton::Left,
                            at(0),
                            at(0),
                            n.get(2).map_or(1, |c| *c as usize),
                        ),
                    };
                    for c in 1..=clicks {
                        let _ = cx.update(|window, cx| {
                            window.dispatch_event(
                                PlatformInput::MouseDown(MouseDownEvent {
                                    position: from,
                                    button,
                                    modifiers: mods,
                                    click_count: c,
                                    first_mouse: false,
                                }),
                                cx,
                            );
                        });
                        if from != to {
                            for step in 1..=8 {
                                let f = step as f32 / 8.;
                                let p = point(
                                    from.x + (to.x - from.x) * f,
                                    from.y + (to.y - from.y) * f,
                                );
                                let _ = cx.update(|window, cx| {
                                    window.dispatch_event(
                                        PlatformInput::MouseMove(MouseMoveEvent {
                                            position: p,
                                            pressed_button: Some(button),
                                            modifiers: mods,
                                        }),
                                        cx,
                                    );
                                });
                                cx.background_executor()
                                    .timer(Duration::from_millis(16))
                                    .await;
                            }
                        }
                        let _ = cx.update(|window, cx| {
                            window.dispatch_event(
                                PlatformInput::MouseUp(MouseUpEvent {
                                    position: to,
                                    button,
                                    modifiers: mods,
                                    click_count: c,
                                }),
                                cx,
                            );
                        });
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    continue;
                }
                if cmd == "keys" {
                    // Real keystrokes, one per char; `⏎` is Enter. Outside the view's update,
                    // since dispatching re-enters it.
                    let _ = cx.update(|window, cx| {
                        for c in arg.chars() {
                            let (key, ch) = match c {
                                '⏎' => ("enter".to_owned(), None),
                                ' ' => ("space".to_owned(), Some(" ".to_owned())),
                                c => (c.to_lowercase().to_string(), Some(c.to_string())),
                            };
                            let mut k = Keystroke {
                                key,
                                key_char: ch,
                                ..Default::default()
                            };
                            k.modifiers.shift = c.is_uppercase();
                            window.dispatch_keystroke(k, cx);
                        }
                    });
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    continue;
                }
                let dir = dir.clone();
                let cmd = cmd.to_owned();
                let _ = cx.update(|window, cx| {
                    view.update(cx, |this, cx| match cmd.as_str() {
                        // `open PATH` or `open PATH:LINE`.
                        "open" => match arg
                            .rsplit_once(':')
                            .and_then(|(p, l)| Some((p, l.parse().ok()?)))
                        {
                            Some((p, l)) => this.open(p, Goto::Line(l), window, cx),
                            None => this.open(&arg, Goto::Top, window, cx),
                        },
                        // `link LABEL N`: follow the Nth (from 0) link with that label in the
                        // open tab, as a click would.
                        "link" => {
                            let (label, n) = arg.rsplit_once(' ').unwrap_or((arg.as_str(), "0"));
                            let n: usize = n.parse().unwrap_or(0);
                            let ix = this.active;
                            let to = this.doc(ix, cx).and_then(|d| {
                                d.links
                                    .iter()
                                    .filter(|l| l.label == label)
                                    .nth(n)
                                    .map(|l| l.to.clone())
                            });
                            if let Some(to) = to {
                                this.go_to(&to, window, cx);
                            }
                        }
                        "goto" => {
                            let file = this
                                .project(cx)
                                .and_then(|p| p.ws.graph().node(&arg))
                                .map(|n| n.file.to_string());
                            if let Some(f) = file {
                                this.open(&f, Goto::Id(arg.as_str().into()), window, cx);
                            }
                        }
                        // `selected`: print what Read has selected, for checking a drag.
                        "selected" => {
                            let text = gpui_kit::base::TextSelection::selected_text(window, cx);
                            let picked = this
                                .tabs
                                .get(this.active)
                                .map(|t| t.sel.picked.borrow().clone())
                                .unwrap_or_default();
                            let tab = this.tabs.get(this.active).map(|t| t.path.clone());
                            eprintln!("plumb: selected in {tab:?} {picked:?} {text:?}");
                        }
                        "view" => this.set_view(
                            match arg.as_str() {
                                "project" => View::Project,
                                "board" => View::Board,
                                "agents" => View::Agents,
                                "read" => View::Read,
                                _ => {
                                    // A picture of another view would be taken for this one.
                                    eprintln!("plumb: there is no view {arg:?}");
                                    std::process::exit(1);
                                }
                            },
                            cx,
                        ),
                        "source" => this.toggle_source(window, cx),
                        "save" => this.save(window, cx),
                        // `newdesign ID`: press New design on a spec (DESIGNS-7).
                        "newdesign" => {
                            let text = this
                                .project(cx)
                                .and_then(|p| {
                                    p.ws.graph().node(&arg).and_then(crate::present::what)
                                })
                                .map(|w| w.text.to_string())
                                .unwrap_or_default();
                            this.new_design(&arg, &text, window, cx);
                        }
                        // `ideas GOAL`: press Ask Claude for ideas (IDEAS-3).
                        "ideas" => this.ask_for_ideas(&arg, window, cx),
                        // `copy N`: click Copy on block N of the open tab (READ-9).
                        "copy" => {
                            let tab = this.tabs.get(this.active).map(|t| t.path.clone());
                            let doc = this.doc(this.active, cx);
                            if let (Some(path), Some(doc), Ok(bi)) =
                                (tab, doc, arg.parse::<usize>())
                                && let Some(b) = doc.blocks.get(bi)
                            {
                                let text = b.text.strip_suffix('\n').unwrap_or(&b.text).to_owned();
                                this.copy_code(text, (path, bi), cx);
                            }
                        }
                        "hover" => {
                            let ix = this.active;
                            if let Some(doc) = this.doc(ix, cx)
                                && let Some(li) = doc.links.iter().position(|l| l.label == arg)
                                && let Some(path) = this.tabs.get(ix).map(|t| t.path.clone())
                            {
                                this.hover.shown =
                                    Some((HoverKey::Link(path, li), point(px(520.), px(300.))));
                                cx.notify();
                            } else if this
                                .project(cx)
                                .is_some_and(|p| p.ws.graph().node(&arg).is_some())
                            {
                                // An ID with no link in the tab: a Preview's state links.
                                this.hover.shown =
                                    Some((HoverKey::Id(arg.clone()), point(px(520.), px(120.))));
                                cx.notify();
                            }
                        }
                        "focus" if arg == "panel" => {
                            window.focus(&this.panel_focus, cx);
                            cx.notify();
                        }
                        "fold" => {
                            if !this.folded.remove(&arg) {
                                this.folded.insert(arg.clone());
                            }
                            cx.notify();
                        }
                        // `menu tab 0`, `menu file PATH` or `menu node ID`, opened at 600,300.
                        "menu" => {
                            let (what, rest) = arg.split_once(' ').unwrap_or((arg.as_str(), ""));
                            let items = match what {
                                "tab" => rest.parse::<usize>().ok().and_then(|i| {
                                    let path = this.tabs.get(i)?.path.clone();
                                    Some(crate::menus::for_tab(i, &path))
                                }),
                                "file" => Some(crate::menus::for_file(rest)),
                                "node" => Some(this.node_items(&rest.into(), cx)),
                                _ => None,
                            };
                            if let Some(items) = items {
                                this.show_menu(point(px(600.), px(300.)), items, window, cx);
                            }
                        }
                        "dock" => {
                            if let Ok(w) = arg.parse() {
                                this.dock_width = w;
                                cx.notify();
                            }
                        }
                        // `choose ID` and `more GOAL`: a click on a node, or on a goal's
                        // "… more", in Project (PROJECT-3, PROJECT-4).
                        // `feature ID`: a click on a feature's card or node (PAGE-1).
                        "feature" => {
                            let id = arg.as_str().into();
                            if !this.is_feature(&arg, cx) {
                                // The view without its page would be taken for it.
                                eprintln!("plumb: there is no feature {arg:?}");
                                std::process::exit(1);
                            }
                            this.open_page(&id, window, cx);
                        }
                        "choose" => this.choose_node(&arg, cx),
                        // `fit`: all of Project in view, as with its button.
                        "fit" => this.fit_project(cx),
                        "more" => this.open_list(Some(arg.as_str().into()), window, cx),
                        "issue" => {
                            if let Ok(n) = arg.parse() {
                                this.select_issue(n, window, cx);
                            }
                        }
                        "type" => this.type_in_terminal(&arg, window, cx),
                        // The ✕ on the dock's tab.
                        "closedock" => this.close_dock_tab(this.dock_tab, cx),
                        "ignore" => this.ignore_selected(cx),
                        "shot" => {}
                        "pstate" => {
                            let ix = this.active;
                            if let Ok(i) = arg.parse() {
                                this.pick_state(ix, i, cx);
                            }
                        }
                        "width" => {
                            let ix = this.active;
                            if let (Some(tab), Ok(i)) = (this.tabs.get_mut(ix), arg.parse()) {
                                tab.preview.width = i;
                            }
                            cx.notify();
                        }
                        "quit" => cx.quit(),
                        _ => eprintln!("plumb: unknown step {cmd}"),
                    });
                });
                if step.starts_with("shot ") {
                    settle(&view, true, cx).await;
                    let name = step.trim_start_matches("shot ").to_owned();
                    let _ = cx.update(|window, cx| {
                        draw(window, cx);
                        match window.render_to_image() {
                            Ok(img) => {
                                let path = dir.join(format!("{name}.png"));
                                let saved = if kept.is_empty() {
                                    img.save(&path).map_err(|e| e.to_string())
                                } else {
                                    let last = Frame {
                                        width: img.width() as usize,
                                        height: img.height() as usize,
                                        rgba: img.into_raw(),
                                    };
                                    let (w, h, rgb) = sheet::sheet(&last, &kept);
                                    std::fs::write(&path, sheet::png(w, h, &rgb))
                                        .map_err(|e| e.to_string())
                                };
                                match saved {
                                    Ok(()) => eprintln!("plumb: saved {}", path.display()),
                                    Err(e) => eprintln!("plumb: {e}"),
                                }
                            }
                            Err(e) => eprintln!("plumb: render_to_image: {e}"),
                        }
                    });
                    live(&view, cx);
                }
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
            }
        })
        .detach();
}
