//! One terminal: a PTY running a login shell, alacritty's grid, and a GPUI view that draws it.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use alacritty_terminal::event::{Event as AlacEvent, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Point as AlacPoint, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, NamedColor};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::keys::Click;
use crate::{InputFilter, LinkDetector};

actions!(terminal, [Copy, Paste]);

/// Key bindings for the terminal's own actions, in the "Terminal" context.
pub fn keymap() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("cmd-c", Copy, Some("Terminal")),
        KeyBinding::new("cmd-v", Paste, Some("Terminal")),
    ]
}

/// How the terminal looks. The app passes its theme in; this crate has no tokens of its own.
#[derive(Clone)]
pub struct TerminalStyle {
    pub font_family: SharedString,
    pub font_size: Pixels,
    pub line_height: f32,
    pub foreground: Hsla,
    pub background: Hsla,
    pub cursor: Hsla,
    pub selection: Hsla,
    pub link: Hsla,
    /// The 16 ANSI colours: black, red, green, yellow, blue, magenta, cyan, white, then bright.
    pub ansi: [Hsla; 16],
}

pub struct TerminalOptions {
    pub cwd: PathBuf,
    /// `None` runs `$SHELL -l`.
    pub program: Option<(String, Vec<String>)>,
    pub env: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub enum TerminalEvent {
    Title(String),
    /// The shell (or program) ended. The grid stays readable.
    Exited(Option<i32>),
    /// ⌘-click on something a [`LinkDetector`] found.
    OpenLink(String),
}

#[derive(Clone)]
struct Listener(async_channel::Sender<AlacEvent>);

impl EventListener for Listener {
    fn send_event(&self, event: AlacEvent) {
        let _ = self.0.try_send(event);
    }
}

pub struct Terminal {
    term: Arc<FairMutex<Term<Listener>>>,
    pty: EventLoopSender,
    focus: FocusHandle,
    style: TerminalStyle,
    title: String,
    exited: Option<Option<i32>>,
    size: (usize, usize),
    cell: Size<Pixels>,
    origin: Point<Pixels>,
    filter: Option<Rc<dyn InputFilter>>,
    links: Option<Rc<dyn LinkDetector>>,
    /// The word typed since the last whitespace, for the input filter.
    word: String,
    selecting: bool,
    /// A left-button drag is being reported to the program, and the last cell sent
    /// (TERM-11).
    reporting: Option<(usize, usize)>,
    /// The link under the mouse while ⌘ is held: row and column range.
    hover_link: Option<(usize, std::ops::Range<usize>)>,
    mouse: Point<Pixels>,
    scroll_rest: f32,
    /// The history scrollbar is being dragged (TERM-9).
    dragging_bar: bool,
    /// Scrolls while a selection drag is held past the top or bottom edge (TERM-10).
    edge_task: Option<Task<()>>,
    _events: Task<()>,
}

impl EventEmitter<TerminalEvent> for Terminal {}

/// What the running program asked of the mouse, from its terminal modes.
fn mouse_modes(mode: TermMode) -> crate::keys::MouseModes {
    crate::keys::MouseModes {
        report: mode.intersects(TermMode::MOUSE_MODE),
        motion: mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION),
        sgr: mode.contains(TermMode::SGR_MOUSE),
        alt_screen: mode.contains(TermMode::ALT_SCREEN),
        alternate_scroll: mode.contains(TermMode::ALTERNATE_SCROLL),
        app_cursor: mode.contains(TermMode::APP_CURSOR),
    }
}

impl Focusable for Terminal {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Terminal {
    /// Starts the shell, then makes the view. A shell that can't start is an error, not a view.
    pub fn spawn(
        opts: TerminalOptions,
        style: TerminalStyle,
        cx: &mut App,
    ) -> std::io::Result<Entity<Self>> {
        let (tx, rx) = async_channel::unbounded();
        let listener = Listener(tx);
        let grid = (80usize, 24usize);
        let term = Term::new(
            Config::default(),
            &TermSize::new(grid.0, grid.1),
            listener.clone(),
        );
        let term = Arc::new(FairMutex::new(term));

        let mut env = opts.env;
        env.insert("TERM".into(), "xterm-256color".into());
        env.insert("COLORTERM".into(), "truecolor".into());
        env.insert("TERM_PROGRAM".into(), "Plumb".into());
        let shell = match opts.program {
            Some((program, args)) => tty::Shell::new(program, args),
            None => {
                let sh = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
                tty::Shell::new(sh, vec!["-l".into()])
            }
        };
        let options = tty::Options {
            shell: Some(shell),
            working_directory: Some(opts.cwd),
            drain_on_exit: true,
            env,
        };
        let window = WindowSize {
            num_lines: grid.1 as u16,
            num_cols: grid.0 as u16,
            cell_width: 8,
            cell_height: 16,
        };
        let pty = tty::new(&options, window, 0)?;
        let event_loop = EventLoop::new(term.clone(), listener, pty, true, false)?;
        let sender = event_loop.channel();
        event_loop.spawn();
        Ok(cx.new(|cx| Self::with_parts(term, sender, rx, grid, style, cx)))
    }

    fn with_parts(
        term: Arc<FairMutex<Term<Listener>>>,
        sender: EventLoopSender,
        rx: async_channel::Receiver<AlacEvent>,
        grid: (usize, usize),
        style: TerminalStyle,
        cx: &mut Context<Self>,
    ) -> Self {
        let events = cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                let alive = this.update(cx, |t, cx| t.on_event(event, cx)).is_ok();
                if !alive {
                    break;
                }
            }
        });

        Self {
            term,
            pty: sender,
            focus: cx.focus_handle(),
            style,
            title: String::new(),
            exited: None,
            size: grid,
            cell: size(px(8.), px(16.)),
            origin: Point::default(),
            filter: None,
            links: None,
            word: String::new(),
            selecting: false,
            reporting: None,
            hover_link: None,
            mouse: Point::default(),
            scroll_rest: 0.,
            dragging_bar: false,
            edge_task: None,
            _events: events,
        }
    }

    /// The app's two hooks: `@ID` expansion and links in output.
    pub fn set_hooks(&mut self, filter: Rc<dyn InputFilter>, links: Rc<dyn LinkDetector>) {
        self.filter = Some(filter);
        self.links = Some(links);
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn exited(&self) -> Option<Option<i32>> {
        self.exited
    }

    pub fn set_style(&mut self, style: TerminalStyle, cx: &mut Context<Self>) {
        self.style = style;
        cx.notify();
    }

    /// Sends text as if typed, without the input filter.
    pub fn write(&mut self, text: &str) {
        self.send(text.as_bytes().to_vec());
    }

    /// Sends text as a paste: bracketed when the program asked for it.
    pub fn paste(&mut self, text: &str) {
        let bracketed = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        if bracketed {
            let clean = text.replace('\x1b', "");
            self.send(format!("\x1b[200~{clean}\x1b[201~").into_bytes());
        } else {
            self.send(text.replace("\r\n", "\r").replace('\n', "\r").into_bytes());
        }
        self.word.clear();
    }

    /// The visible text, one line per row, trailing spaces trimmed. For tests and screenshots.
    pub fn visible_text(&self) -> String {
        let term = self.term.lock();
        let rows = visible_rows(&term);
        rows.into_iter()
            .map(|r| r.text.trim_end().to_owned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn send(&self, bytes: Vec<u8>) {
        if self.exited.is_some() || bytes.is_empty() {
            return;
        }
        let _ = self.pty.send(Msg::Input(Cow::Owned(bytes)));
    }

    fn on_event(&mut self, event: AlacEvent, cx: &mut Context<Self>) {
        match event {
            AlacEvent::Wakeup => cx.notify(),
            AlacEvent::Title(t) => {
                self.title = t.clone();
                cx.emit(TerminalEvent::Title(t));
                cx.notify();
            }
            AlacEvent::ResetTitle => self.title.clear(),
            AlacEvent::PtyWrite(s) => self.send(s.into_bytes()),
            AlacEvent::ClipboardStore(_, s) => cx.write_to_clipboard(ClipboardItem::new_string(s)),
            AlacEvent::ChildExit(status) => {
                let code = status.code();
                self.exited = Some(code);
                cx.emit(TerminalEvent::Exited(code));
                cx.notify();
            }
            AlacEvent::Exit => {
                if self.exited.is_none() {
                    self.exited = Some(None);
                    cx.emit(TerminalEvent::Exited(None));
                }
                cx.notify();
            }
            _ => {}
        }
    }

    fn resize(&mut self, cols: usize, rows: usize, cell: Size<Pixels>) {
        self.cell = cell;
        if (cols, rows) == self.size || cols < 2 || rows < 1 {
            return;
        }
        self.size = (cols, rows);
        self.term.lock().resize(TermSize::new(cols, rows));
        let _ = self.pty.send(Msg::Resize(WindowSize {
            num_lines: rows as u16,
            num_cols: cols as u16,
            cell_width: f32::from(cell.width) as u16,
            cell_height: f32::from(cell.height) as u16,
        }));
    }

    fn key_down(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let app_cursor = self.term.lock().mode().contains(TermMode::APP_CURSOR);
        let Some(bytes) = crate::to_bytes(k, app_cursor) else {
            return;
        };
        cx.stop_propagation();
        // Typing returns to the bottom, as every terminal does.
        {
            let mut term = self.term.lock();
            term.scroll_display(Scroll::Bottom);
            term.selection = None;
        }
        let printable = !k.modifiers.control && !k.modifiers.alt && k.key_char.is_some();
        let terminator = match k.key.as_str() {
            "enter" => Some('\r'),
            "space" => Some(' '),
            _ if printable && k.key_char.as_deref() == Some(" ") => Some(' '),
            _ => None,
        };
        if let Some(term_char) = terminator {
            let word = std::mem::take(&mut self.word);
            if let Some(filter) = &self.filter
                && let Some(new) = filter.on_word(&word, term_char)
            {
                // Erase what the shell has echoed, then send the expansion.
                let mut out = vec![0x7f; word.chars().count()];
                out.extend(new.into_bytes());
                out.extend(bytes);
                self.send(out);
                cx.notify();
                return;
            }
        } else if k.key == "backspace" && !k.modifiers.alt {
            self.word.pop();
        } else if printable {
            if let Some(t) = &k.key_char {
                self.word.push_str(t);
            }
        } else {
            self.word.clear();
        }
        self.send(bytes);
        cx.notify();
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.term.lock().selection_to_string();
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn paste_action(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
            self.term.lock().scroll_display(Scroll::Bottom);
            self.paste(&text);
        }
    }

    /// Scrolls so the scrollbar thumb's middle is at window position `y`.
    fn drag_bar_to(&mut self, y: Pixels) {
        let track = f32::from(self.cell.height) * self.size.1 as f32;
        let mut term = self.term.lock();
        let history = term.grid().history_size();
        let want =
            crate::scrollbar::offset_at(f32::from(y - self.origin.y), history, self.size.1, track);
        let now = term.grid().display_offset();
        term.scroll_display(Scroll::Delta(want as i32 - now as i32));
    }

    fn cell_at(&self, pos: Point<Pixels>) -> (AlacPoint, Side) {
        let (x, y) = self.local(pos);
        crate::select::point_at(&self.term.lock(), x, y, self.cell_px())
    }

    /// A window position, in pixels from the view's top left.
    fn local(&self, pos: Point<Pixels>) -> (f32, f32) {
        (
            f32::from(pos.x - self.origin.x),
            f32::from(pos.y - self.origin.y),
        )
    }

    /// The 0-based screen cell under a window position, clamped to the screen, as a
    /// program sees it: past the top is row 0, past the bottom the last row.
    fn screen_cell(&self, pos: Point<Pixels>) -> (usize, usize) {
        let (x, y) = self.local(pos);
        let (w, h) = self.cell_px();
        let col = (x.max(0.) / w.max(1.)) as usize;
        let row = (y.max(0.) / h.max(1.)) as usize;
        (
            col.min(self.size.0.saturating_sub(1)),
            row.min(self.size.1.saturating_sub(1)),
        )
    }

    fn cell_px(&self) -> (f32, f32) {
        (f32::from(self.cell.width), f32::from(self.cell.height))
    }

    /// TERM-10: while the pointer stays past an edge, scroll and extend the selection
    /// every 50 ms, even when the mouse doesn't move.
    fn follow_edge(&mut self, cx: &mut Context<Self>) {
        let (_, y) = self.local(self.mouse);
        if self.edge_task.is_some()
            || crate::select::edge_speed(y, self.cell_px().1, self.size.1) == 0
        {
            return;
        }
        self.edge_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(50))
                    .await;
                let more = this
                    .update(cx, |t, cx| {
                        let (x, y) = t.local(t.mouse);
                        let more = t.selecting
                            && crate::select::edge_step(&mut t.term.lock(), x, y, t.cell_px());
                        if !more {
                            t.edge_task = None;
                        }
                        cx.notify();
                        more
                    })
                    .unwrap_or(false);
                if !more {
                    break;
                }
            }
        }));
    }

    fn mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let (point, side) = self.cell_at(ev.position);
        if ev.modifiers.platform {
            if let Some(target) = self.link_at(ev.position) {
                cx.emit(TerminalEvent::OpenLink(target));
            }
            return;
        }
        let modes = mouse_modes(*self.term.lock().mode());
        if !ev.modifiers.shift {
            let (col, row) = self.screen_cell(ev.position);
            let (alt, ctrl) = (ev.modifiers.alt, ev.modifiers.control);
            if let Some(bytes) = crate::keys::click(modes, Click::Press, col, row, alt, ctrl) {
                self.term.lock().selection = None;
                self.reporting = Some((col, row));
                self.send(bytes);
                cx.notify();
                return;
            }
        }
        let ty = match ev.click_count {
            2 => SelectionType::Semantic,
            3 => SelectionType::Lines,
            _ => SelectionType::Simple,
        };
        self.term.lock().selection = Some(Selection::new(ty, point, side));
        self.selecting = true;
        cx.notify();
    }

    /// Over the terminal with no button held: ⌘-hover links. A drag is followed by
    /// `drag_move`, which hears the whole window.
    fn mouse_move(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.selecting || self.dragging_bar || self.reporting.is_some() {
            return;
        }
        self.mouse = ev.position;
        self.update_hover_link(ev.modifiers.platform, cx);
    }

    /// A selection or scrollbar drag, wherever the pointer is in the window: GPUI only
    /// sends an element the moves over it, and TERM-10 needs the ones above and below.
    fn drag_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.mouse = ev.position;
        if let Some(last) = self.reporting {
            let cell = self.screen_cell(ev.position);
            if cell != last && ev.pressed_button == Some(MouseButton::Left) {
                self.reporting = Some(cell);
                let modes = mouse_modes(*self.term.lock().mode());
                let (alt, ctrl) = (ev.modifiers.alt, ev.modifiers.control);
                if let Some(bytes) =
                    crate::keys::click(modes, Click::Drag, cell.0, cell.1, alt, ctrl)
                {
                    self.send(bytes);
                }
            }
            return;
        }
        if self.dragging_bar && ev.pressed_button == Some(MouseButton::Left) {
            self.drag_bar_to(ev.position.y);
            cx.notify();
            return;
        }
        if !self.selecting || ev.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let (point, side) = self.cell_at(ev.position);
        if let Some(sel) = self.term.lock().selection.as_mut() {
            sel.update(point, side);
        }
        self.follow_edge(cx);
        cx.notify();
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.release(cx);
    }

    /// Ends a drag; also heard when the button is let go outside the terminal.
    fn release(&mut self, cx: &mut Context<Self>) {
        if let Some((col, row)) = self.reporting.take() {
            let modes = mouse_modes(*self.term.lock().mode());
            if let Some(bytes) = crate::keys::click(modes, Click::Release, col, row, false, false) {
                self.send(bytes);
            }
        }
        self.selecting = false;
        self.dragging_bar = false;
        self.edge_task = None;
        let mut term = self.term.lock();
        if term.selection.as_ref().is_some_and(|s| s.is_empty()) {
            term.selection = None;
        }
        cx.notify();
    }

    fn scroll(&mut self, ev: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let lines = match ev.delta {
            ScrollDelta::Lines(p) => p.y,
            ScrollDelta::Pixels(p) => f32::from(p.y) / f32::from(self.cell.height).max(1.),
        } + self.scroll_rest;
        let whole = lines.trunc();
        self.scroll_rest = lines - whole;
        if whole == 0. {
            return;
        }
        let w = f32::from(self.cell.width).max(1.);
        let h = f32::from(self.cell.height).max(1.);
        let col = (f32::from(ev.position.x - self.origin.x) / w).max(0.) as usize;
        let row = (f32::from(ev.position.y - self.origin.y) / h).max(0.) as usize;
        let mut term = self.term.lock();
        let mode = *term.mode();
        let modes = mouse_modes(mode);
        match crate::keys::wheel(modes, whole as i32, col, row, ev.modifiers.shift) {
            crate::keys::Wheel::Send(bytes) => {
                drop(term);
                self.send(bytes);
            }
            crate::keys::Wheel::History => term.scroll_display(Scroll::Delta(whole as i32)),
        }
        cx.notify();
    }

    fn modifiers_changed(
        &mut self,
        ev: &ModifiersChangedEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_hover_link(ev.modifiers.platform, cx);
    }

    fn update_hover_link(&mut self, cmd: bool, cx: &mut Context<Self>) {
        let found = if cmd {
            self.link_span_at(self.mouse)
        } else {
            None
        };
        if found != self.hover_link {
            self.hover_link = found;
            cx.notify();
        }
    }

    /// The row and column range of the link under `pos`.
    fn link_span_at(&self, pos: Point<Pixels>) -> Option<(usize, std::ops::Range<usize>)> {
        let detector = self.links.as_ref()?;
        let w = f32::from(self.cell.width).max(1.);
        let h = f32::from(self.cell.height).max(1.);
        let row = (f32::from(pos.y - self.origin.y) / h).max(0.) as usize;
        let col = (f32::from(pos.x - self.origin.x) / w).max(0.) as usize;
        let term = self.term.lock();
        let line = visible_rows(&term).into_iter().nth(row)?;
        let byte = line.byte_of_col(col);
        let f = detector
            .find(&line.text)
            .into_iter()
            .find(|f| f.range.contains(&byte))?;
        let col_of = |b: usize| {
            let i = line
                .bytes
                .iter()
                .position(|x| *x >= b)
                .unwrap_or(line.cells.len());
            line.cells.get(i).map_or(line.cells.len(), |(c, _)| *c)
        };
        Some((row, col_of(f.range.start)..col_of(f.range.end)))
    }

    fn link_at(&self, pos: Point<Pixels>) -> Option<String> {
        let detector = self.links.as_ref()?;
        let w = f32::from(self.cell.width).max(1.);
        let h = f32::from(self.cell.height).max(1.);
        let row = (f32::from(pos.y - self.origin.y) / h).max(0.) as usize;
        let col = (f32::from(pos.x - self.origin.x) / w).max(0.) as usize;
        let term = self.term.lock();
        let line = visible_rows(&term).into_iter().nth(row)?;
        let byte = line.byte_of_col(col);
        detector
            .find(&line.text)
            .into_iter()
            .find(|f| f.range.contains(&byte))
            .map(|f| f.target)
    }
}

/// One visible row: its text and, per char, its column and cell.
struct VisibleRow {
    text: String,
    cells: Vec<(usize, alacritty_terminal::term::cell::Cell)>,
    /// Byte offset of each char in `text`, same order as `cells`.
    bytes: Vec<usize>,
}

impl VisibleRow {
    fn byte_of_col(&self, col: usize) -> usize {
        let i = self
            .cells
            .iter()
            .position(|(c, _)| *c >= col)
            .unwrap_or(self.cells.len());
        self.bytes.get(i).copied().unwrap_or(self.text.len())
    }
}

fn visible_rows(term: &Term<Listener>) -> Vec<VisibleRow> {
    let content = term.renderable_content();
    let offset = content.display_offset as i32;
    let rows = term.screen_lines();
    let mut out: Vec<VisibleRow> = (0..rows)
        .map(|_| VisibleRow {
            text: String::new(),
            cells: Vec::new(),
            bytes: Vec::new(),
        })
        .collect();
    for indexed in content.display_iter {
        let row = indexed.point.line.0 + offset;
        let Some(r) = usize::try_from(row).ok().and_then(|r| out.get_mut(r)) else {
            continue;
        };
        if indexed
            .cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            continue;
        }
        r.bytes.push(r.text.len());
        let c = if indexed.cell.c == '\0' || indexed.cell.flags.contains(Flags::HIDDEN) {
            ' '
        } else {
            indexed.cell.c
        };
        r.text.push(c);
        r.cells.push((indexed.point.column.0, indexed.cell.clone()));
    }
    out
}

impl TerminalStyle {
    fn color(
        &self,
        c: &AnsiColor,
        overrides: &alacritty_terminal::term::color::Colors,
        fg: bool,
    ) -> Hsla {
        match c {
            AnsiColor::Spec(rgb) => rgb_hsla(rgb.r, rgb.g, rgb.b),
            AnsiColor::Indexed(i) => self.indexed(*i, overrides),
            AnsiColor::Named(n) => {
                let ix = *n as usize;
                if let Some(Some(rgb)) = (ix < 269).then(|| overrides[ix]) {
                    return rgb_hsla(rgb.r, rgb.g, rgb.b);
                }
                match n {
                    NamedColor::Foreground | NamedColor::BrightForeground => self.foreground,
                    NamedColor::DimForeground => self.foreground.opacity(0.7),
                    NamedColor::Background => self.background,
                    NamedColor::Cursor => self.cursor,
                    _ if ix < 16 => self.ansi.get(ix).copied().unwrap_or(self.foreground),
                    _ => {
                        // Dim colours follow Foreground in the enum: DimBlack is 259.
                        let dim = ix.saturating_sub(259);
                        let base = self.ansi.get(dim).copied().unwrap_or(self.foreground);
                        if fg { base.opacity(0.7) } else { base }
                    }
                }
            }
        }
    }

    fn indexed(&self, i: u8, overrides: &alacritty_terminal::term::color::Colors) -> Hsla {
        if let Some(rgb) = overrides[i as usize] {
            return rgb_hsla(rgb.r, rgb.g, rgb.b);
        }
        match i {
            0..=15 => self
                .ansi
                .get(i as usize)
                .copied()
                .unwrap_or(self.foreground),
            16..=231 => {
                let i = i - 16;
                let step = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
                rgb_hsla(step(i / 36), step((i / 6) % 6), step(i % 6))
            }
            _ => {
                let v = 8 + (i - 232) * 10;
                rgb_hsla(v, v, v)
            }
        }
    }
}

fn rgb_hsla(r: u8, g: u8, b: u8) -> Hsla {
    rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)).into()
}

/// Background runs of one row: from column, to column, colour.
type Backgrounds = Vec<(usize, usize, Hsla)>;

struct Frame {
    lines: Vec<(ShapedLine, Backgrounds)>,
    cursor: Option<(usize, usize, bool)>,
    selection: Vec<(usize, usize, usize)>,
    link: Option<(usize, std::ops::Range<usize>)>,
    cell: Size<Pixels>,
}

impl Render for Terminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let style = self.style.clone();
        let paint_style = self.style.clone();
        let hover_link = self.hover_link.clone();
        let focused = self.focus.is_focused(window);
        let exited = self.exited;
        let held = self.selecting || self.dragging_bar || self.reporting.is_some();
        let drag_view = this.clone();
        let track = f32::from(self.cell.height) * self.size.1 as f32;
        let bar = {
            let term = self.term.lock();
            crate::scrollbar::thumb(
                term.grid().history_size(),
                self.size.1,
                term.grid().display_offset(),
                track,
            )
        };
        let thumb_color =
            self.style
                .foreground
                .opacity(if self.dragging_bar { 0.45 } else { 0.25 });
        div()
            .id("terminal")
            .relative()
            .key_context("Terminal")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::paste_action))
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_modifiers_changed(cx.listener(Self::modifiers_changed))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_scroll(cx.listener(Self::scroll))
            .size_full()
            .bg(paint_style.background)
            .px_2()
            .py_1()
            .cursor(if self.hover_link.is_some() {
                CursorStyle::PointingHand
            } else {
                CursorStyle::IBeam
            })
            .when_some(bar, |d, (top, h)| {
                // TERM-9: a thin thumb on the right edge; drag it to move through the history.
                d.child(
                    div()
                        .id("terminal-scrollbar")
                        .absolute()
                        .top(px(4.))
                        .right(px(1.))
                        .w(px(8.))
                        .h(px(track))
                        .cursor(CursorStyle::Arrow)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.dragging_bar = true;
                                this.drag_bar_to(ev.position.y);
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .absolute()
                                .top(px(top))
                                .right(px(1.))
                                .w(px(5.))
                                .h(px(h))
                                .rounded(px(3.))
                                .bg(thumb_color),
                        ),
                )
            })
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let font = font(style.font_family.clone());
                        let ts = window.text_system();
                        let id = ts.resolve_font(&font);
                        let w = ts
                            .advance(id, style.font_size, 'm')
                            .map(|s| s.width)
                            .unwrap_or(px(8.));
                        let h = (style.font_size * style.line_height).round();
                        let cell = size(w, h);
                        let cols = (f32::from(bounds.size.width) / f32::from(w).max(1.)) as usize;
                        let rows = (f32::from(bounds.size.height) / f32::from(h).max(1.)) as usize;
                        let term = this.update(cx, |t, _| {
                            t.origin = bounds.origin;
                            t.resize(cols, rows, cell);
                            t.term.clone()
                        });
                        let term = term.lock();
                        let content_sel = term.renderable_content().selection;
                        let content_cursor = term.renderable_content().cursor;
                        let offset = term.grid().display_offset() as i32;
                        let show_cursor =
                            term.mode().contains(TermMode::SHOW_CURSOR) && offset == 0;
                        let colors = *term.renderable_content().colors;
                        let rows_data = visible_rows(&term);
                        let screen_cols = term.columns();
                        drop(term);

                        let mut lines = Vec::with_capacity(rows_data.len());
                        for row in &rows_data {
                            let mut runs: Vec<TextRun> = Vec::new();
                            let mut bgs: Vec<(usize, usize, Hsla)> = Vec::new();
                            for (i, (col, c)) in row.cells.iter().enumerate() {
                                let mut fg = style.color(&c.fg, &colors, true);
                                let mut bg = style.color(&c.bg, &colors, false);
                                if c.flags.contains(Flags::INVERSE) {
                                    std::mem::swap(&mut fg, &mut bg);
                                }
                                if c.flags.contains(Flags::DIM) {
                                    fg = fg.opacity(0.7);
                                }
                                if bg != style.background {
                                    let wide = usize::from(c.flags.contains(Flags::WIDE_CHAR)) + 1;
                                    match bgs.last_mut() {
                                        Some(last) if last.2 == bg && last.1 == *col => {
                                            last.1 = col + wide
                                        }
                                        _ => bgs.push((*col, col + wide, bg)),
                                    }
                                }
                                let mut f = font.clone();
                                if c.flags.contains(Flags::BOLD) {
                                    f.weight = FontWeight::BOLD;
                                }
                                if c.flags.contains(Flags::ITALIC) {
                                    f.style = FontStyle::Italic;
                                }
                                let len = row.text[row.bytes.get(i).copied().unwrap_or(0)..]
                                    .chars()
                                    .next()
                                    .map_or(1, char::len_utf8);
                                let underline =
                                    c.flags.intersects(Flags::ALL_UNDERLINES).then(|| {
                                        UnderlineStyle {
                                            color: Some(fg),
                                            thickness: px(1.),
                                            wavy: false,
                                        }
                                    });
                                match runs.last_mut() {
                                    Some(last)
                                        if last.color == fg
                                            && last.font == f
                                            && last.underline == underline =>
                                    {
                                        last.len += len
                                    }
                                    _ => runs.push(TextRun {
                                        len,
                                        font: f,
                                        color: fg,
                                        background_color: None,
                                        underline,
                                        strikethrough: None,
                                    }),
                                }
                            }
                            let shaped = window.text_system().shape_line(
                                SharedString::from(row.text.clone()),
                                style.font_size,
                                &runs,
                                Some(w),
                            );
                            lines.push((shaped, bgs));
                        }

                        let cursor = (show_cursor && exited.is_none()).then(|| {
                            let r = (content_cursor.point.line.0 + offset).max(0) as usize;
                            (r, content_cursor.point.column.0, focused)
                        });
                        let mut selection = Vec::new();
                        if let Some(sel) = content_sel {
                            let start = sel.start.line.0 + offset;
                            let end = sel.end.line.0 + offset;
                            for line in start.max(0)..=end.min(rows as i32 - 1) {
                                let from = if line == start { sel.start.column.0 } else { 0 };
                                let to = if line == end {
                                    sel.end.column.0 + 1
                                } else {
                                    screen_cols
                                };
                                selection.push((line as usize, from, to));
                            }
                        }
                        Frame {
                            lines,
                            cursor,
                            selection,
                            cell,
                            link: hover_link,
                        }
                    },
                    move |bounds, frame, window, cx| {
                        if held {
                            let v = drag_view.clone();
                            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _, cx| {
                                if phase == DispatchPhase::Bubble {
                                    v.update(cx, |t, cx| t.drag_move(ev, cx));
                                }
                            });
                            let v = drag_view.clone();
                            window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, cx| {
                                if phase == DispatchPhase::Bubble && ev.button == MouseButton::Left
                                {
                                    v.update(cx, |t, cx| t.release(cx));
                                }
                            });
                        }
                        let Frame {
                            lines,
                            cursor,
                            selection,
                            cell,
                            link,
                        } = frame;
                        let at = |row: usize, col: usize| {
                            point(
                                bounds.origin.x + cell.width * col as f32,
                                bounds.origin.y + cell.height * row as f32,
                            )
                        };
                        for (row, (_, bgs)) in lines.iter().enumerate() {
                            for (from, to, color) in bgs {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        at(row, *from),
                                        size(cell.width * (to - from) as f32, cell.height),
                                    ),
                                    *color,
                                ));
                            }
                        }
                        for (row, from, to) in selection {
                            window.paint_quad(fill(
                                Bounds::new(
                                    at(row, from),
                                    size(cell.width * to.saturating_sub(from) as f32, cell.height),
                                ),
                                paint_style.selection,
                            ));
                        }
                        if let Some((row, col, focused)) = cursor {
                            let b = Bounds::new(at(row, col), cell);
                            if focused {
                                window.paint_quad(fill(b, paint_style.cursor));
                            } else {
                                window.paint_quad(outline(
                                    b,
                                    paint_style.cursor,
                                    BorderStyle::Solid,
                                ));
                            }
                        }
                        for (row, (line, _)) in lines.iter().enumerate() {
                            let _ = line.paint(
                                at(row, 0),
                                cell.height,
                                TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        }
                        if let Some((row, cols)) = link {
                            let o = at(row, cols.start);
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(o.x, o.y + cell.height - px(2.)),
                                    size(cell.width * cols.len() as f32, px(1.)),
                                ),
                                paint_style.link,
                            ));
                        }
                    },
                )
                .size_full(),
            )
    }
}
