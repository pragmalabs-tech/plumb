//! Plumb: a desktop app for the why and what of a product (docs/v1-scope.md).
//! `Plumb [PATH]` opens the repo at PATH, else the current folder if it has `intent/`.

mod agents;
mod app;
mod board;
mod designs;
mod issues;
mod menus;
mod overview;
mod page;
mod panel;
mod present;
mod preview;
mod project;
mod quick_open;
mod read;
mod selection;
#[cfg(any(feature = "shot", test))]
mod sheet;
mod shell;
#[cfg(feature = "shot")]
mod shot;
mod source;
mod spot;
mod state;
mod terminal;
#[cfg(test)]
mod testing;
mod thumbs;
mod tree;

use std::path::PathBuf;
use std::time::Instant;

use gpui_kit::*;

fn start_root() -> Option<PathBuf> {
    if let Some(arg) = std::env::args_os().nth(1) {
        return Some(PathBuf::from(arg));
    }
    let cwd = std::env::current_dir().ok()?;
    cwd.join("intent").is_dir().then_some(cwd)
}

/// gpui-component's widgets (the editor, inputs) in Plumb's colours.
fn style_components(cx: &mut App) {
    use gpui_kit::component::theme::{Theme as CTheme, ThemeMode};
    CTheme::change(ThemeMode::Dark, None, cx);
    let p = plumb_ui::theme(cx).clone();
    let c = CTheme::global_mut(cx);
    c.font_family = p.ui_font.clone();
    c.mono_font_family = p.mono_font.clone();
    c.font_size = px(13.);
    c.mono_font_size = px(12.);
    c.radius = px(4.);
    let k = &mut c.colors;
    k.background = p.bg_editor;
    k.foreground = p.text;
    k.border = p.border;
    k.input = p.border_strong;
    k.muted = p.bg_chrome;
    k.muted_foreground = p.text_muted;
    k.popover = p.bg_panel;
    k.popover_foreground = p.text;
    k.selection = p.bg_selected;
    k.caret = p.accent;
    k.ring = p.accent;
    k.accent = p.bg_hover_row;
    k.accent_foreground = p.text;
    k.primary = p.accent;
    k.primary_foreground = p.bg_app;
    k.warning = p.warn;
    k.link = p.link;
    k.list_active = p.bg_selected;
    k.list_hover = p.bg_hover_row;

    // The editor's own colours: Plumb's editor background, and issues underlined in warn.
    let mut ht = (*c.highlight_theme).clone();
    ht.style.editor_background = Some(p.bg_editor);
    ht.style.editor_gutter_background = Some(p.bg_editor);
    ht.style.editor_active_line = Some(p.bg_chrome);
    ht.style.editor_line_number = Some(p.text_faint);
    ht.style.editor_active_line_number = Some(p.text_muted);
    let warn = format!("#{:06x}", plumb_ui::tokens::color::WARN);
    if let Ok(status) =
        serde_json::from_value(serde_json::json!({ "error": warn, "warning": warn }))
    {
        ht.style.status = status;
    }
    c.highlight_theme = std::sync::Arc::new(ht);
}

/// `plumb-app run-worker RUN REPO`: the background process of a build that was started from a
/// feature's page. It isn't for people, as in the CLI.
fn worker() -> Option<Result<(), String>> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "run-worker" {
        return None;
    }
    let (name, repo) = (args.next()?, PathBuf::from(args.next()?));
    if let Some(path) = shell_path() {
        use std::os::unix::process::CommandExt;
        let me = std::env::current_exe();
        // The same process goes on, with the same number, so that the run still knows it.
        let failed = me.map(|me| {
            let mut again = std::process::Command::new(me);
            again.args(std::env::args_os().skip(1));
            again.env("PATH", path).env(ASKED, "1").exec()
        });
        return Some(Err(format!("the worker can't start: {failed:?}")));
    }
    let store = plumb_run::Store::open(&repo);
    Some(store.and_then(|s| plumb_run::work(&s, &name.to_string_lossy())))
}

/// Set once the shell was asked for its PATH.
const ASKED: &str = "PLUMB_PATH_ASKED";

/// The PATH of the person's own shell, when `claude` isn't on this one's. An app opened from the
/// Finder has only the system's folders.
fn shell_path() -> Option<String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let known = std::env::split_paths(&path).any(|d| d.join("claude").is_file());
    if known || std::env::var_os(ASKED).is_some() {
        return None;
    }
    let shell = std::env::var_os("SHELL")?;
    let out = std::process::Command::new(shell)
        .args(["-lic", "echo; echo \"PLUMB_PATH=$PATH\""])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    // What the shell's own files print comes first.
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let path = said
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix("PLUMB_PATH="));
    path.map(str::to_owned)
}

fn main() {
    if let Some(done) = worker() {
        if let Err(e) = done {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let started = Instant::now();
    let root = start_root();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            plumb_ui::theme::init(cx);
            style_components(cx);
            cx.bind_keys(app::keymap());
            cx.bind_keys(plumb_term::keymap());
            cx.on_action(|_: &app::Quit, cx| cx.quit());
            cx.set_menus(vec![Menu {
                name: "Plumb".into(),
                items: vec![
                    MenuItem::action("Open Folder…", app::OpenFolder),
                    MenuItem::action("Quick Open", app::QuickOpenFile),
                    MenuItem::separator(),
                    MenuItem::action("Quit Plumb", app::Quit),
                ],
                disabled: false,
            }]);
            let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Plumb".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(12.), px(11.))),
                }),
                window_min_size: Some(size(px(900.), px(560.))),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                let view = cx.new(|cx| app::Plumb::new(root.clone(), window, cx));
                #[cfg(feature = "shot")]
                shot::run(view.clone(), window, cx);
                if std::env::var_os("PLUMB_TRACE").is_some() {
                    window.on_next_frame(move |_, _| {
                        eprintln!("plumb: first frame after {:?}", started.elapsed())
                    });
                }
                view
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
