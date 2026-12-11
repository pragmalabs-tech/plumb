//! Rich text that takes part in the window's text selection (READ-12..15), for rendered
//! Markdown. Dragging, double- and triple-clicking and Shift-clicking are gpui-base's window
//! selection; this element lays the text out, reports it to the selection, paints what is
//! selected, and keeps links working: a click opens a link, a drag that starts on one only
//! selects, and no hover is reported while a button is held.
//!
//! Each run of text has its own [`TextSelectionHandle`] and a place in reading order. What a
//! run has selected is written to a shared map while painting, so the caller can copy the
//! selection in its own format.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::{
    TextSelection, TextSelectionHandle, TextSelectionRegistration, TextSelectionRun,
};
use gpui_kit::{
    App, BorderStyle, Bounds, Corners, CursorStyle, DispatchPhase, Edges, Element, ElementId,
    GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, SharedString,
    StyledText, Window, transparent_black,
};

/// What each run has selected, by its place in reading order: a byte range in its text.
pub type Picked = Rc<RefCell<BTreeMap<u64, Range<usize>>>>;

/// How a run joins the window's selection.
#[derive(Clone)]
pub struct Selectable {
    pub handle: TextSelectionHandle,
    /// The run's place in reading order among the others on the page.
    pub order: u64,
    pub picked: Picked,
    pub color: Hsla,
}

pub(crate) type OnLink = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub(crate) type OnHover = Rc<dyn Fn(Option<usize>, Point<Pixels>, &mut Window, &mut App)>;

pub(crate) struct SelectText {
    pub id: ElementId,
    pub text: SharedString,
    pub styled: StyledText,
    pub sel: Selectable,
    /// Link ranges in the text and the value passed to the handlers.
    pub links: Vec<(Range<usize>, usize)>,
    pub on_click: Option<OnLink>,
    pub on_hover: Option<OnHover>,
}

#[derive(Default, Clone)]
struct Pointer {
    down: Rc<Cell<Option<usize>>>,
    hovered: Rc<Cell<Option<usize>>>,
}

impl SelectText {
    fn link_at(links: &[(Range<usize>, usize)], ix: usize) -> Option<usize> {
        links.iter().find(|l| l.0.contains(&ix)).map(|l| l.1)
    }
}

/// The rectangles that cover a selection from `start` to `end` (the top-left corners of
/// their characters), one per row band: the first row to the right edge, the rows between in
/// full, the last row from the left edge.
pub fn selection_quads(
    start: Point<Pixels>,
    end: Point<Pixels>,
    bounds: Bounds<Pixels>,
    line_height: Pixels,
) -> Vec<Bounds<Pixels>> {
    if start.y == end.y {
        return vec![Bounds::from_corners(
            start,
            Point::new(end.x, end.y + line_height),
        )];
    }
    let mut quads = vec![Bounds::from_corners(
        start,
        Point::new(bounds.right(), start.y + line_height),
    )];
    if end.y > start.y + line_height {
        quads.push(Bounds::from_corners(
            Point::new(bounds.left(), start.y + line_height),
            Point::new(bounds.right(), end.y),
        ));
    }
    quads.push(Bounds::from_corners(
        Point::new(bounds.left(), end.y),
        Point::new(end.x, end.y + line_height),
    ));
    quads
}

impl Element for SelectText {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.styled.request_layout(None, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.styled
            .prepaint(None, inspector_id, bounds, state, window, cx);
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let handle = &self.sel.handle;
        let registration = TextSelectionRegistration::new(hitbox.clone(), bounds)
            .with_document_order(self.sel.order)
            .with_text_bounds(vec![bounds])
            .with_rendered_element(handle, window, cx);
        handle.register(registration, window, cx);
        hitbox
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.styled.layout().clone();
        let projection = self.sel.handle.update_runs(
            &[
                TextSelectionRun::new(self.text.clone(), layout.clone(), bounds)
                    .with_document_order(self.sel.order),
            ],
            cx,
        );
        // Select all (⌘A) marks the run as selected as a whole.
        let range = if self.sel.handle.has_local_selection(cx) && !self.text.is_empty() {
            Some(0..self.text.len())
        } else {
            projection.ranges().first().cloned().flatten()
        };
        {
            let mut picked = self.sel.picked.borrow_mut();
            match &range {
                Some(r) if !r.is_empty() => {
                    picked.insert(self.sel.order, r.clone());
                }
                _ => {
                    picked.remove(&self.sel.order);
                }
            }
        }
        self.styled
            .paint(None, inspector_id, bounds, &mut (), &mut (), window, cx);
        // Over the text, translucent, so code spans with their own background show it too.
        if let Some(r) = range
            && let (Some(start), Some(end)) = (
                layout.position_for_index(r.start),
                layout.position_for_index(r.end),
            )
        {
            for q in selection_quads(start, end, layout.bounds(), layout.line_height()) {
                window.paint_quad(PaintQuad {
                    bounds: q,
                    background: self.sel.color.into(),
                    corner_radii: Corners::default(),
                    border_widths: Edges::default(),
                    border_color: transparent_black(),
                    border_style: BorderStyle::default(),
                });
            }
        }

        let Some(global_id) = global_id else { return };
        let pointer = window.with_element_state(global_id, |p: Option<Pointer>, _| {
            let p = p.unwrap_or_default();
            (p.clone(), p)
        });
        let links = Rc::new(std::mem::take(&mut self.links));
        if let Ok(ix) = layout.index_for_position(window.mouse_position())
            && Self::link_at(&links, ix).is_some()
        {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        if let Some(on_click) = self.on_click.take() {
            let (l, down) = (layout.clone(), pointer.down.clone());
            let hb = hitbox.clone();
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble
                    && e.button == MouseButton::Left
                    && hb.is_hovered(window)
                {
                    down.set(l.index_for_position(e.position).ok());
                }
            });
            let (l, links, down) = (layout.clone(), links.clone(), pointer.down.clone());
            let hb = hitbox.clone();
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || e.button != MouseButton::Left {
                    return;
                }
                let Some(at_down) = down.take() else { return };
                if !hb.is_hovered(window) {
                    return;
                }
                // READ-15: a drag selected text; it opens nothing.
                if TextSelection::has_selection(window, cx) {
                    return;
                }
                let Ok(at_up) = l.index_for_position(e.position) else {
                    return;
                };
                if let Some(link) = Self::link_at(&links, at_down)
                    && Self::link_at(&links, at_up) == Some(link)
                {
                    on_click(link, window, cx);
                }
            });
        }
        if let Some(on_hover) = self.on_hover.take() {
            let hb = hitbox.clone();
            let hovered = pointer.hovered.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                // READ-15: no hover card while a button is held (a drag is selecting).
                let link = (hb.is_hovered(window) && e.pressed_button.is_none())
                    .then(|| layout.index_for_position(e.position).ok())
                    .flatten()
                    .and_then(|ix| Self::link_at(&links, ix));
                if hovered.get() != link {
                    hovered.set(link);
                    on_hover(link, e.position, window, cx);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rich_text::{Look, RichText, Span, TextBase};
    use gpui_kit::base::TextSelectionLayer;
    use gpui_kit::{
        Context, FontWeight, IntoElement, Modifiers, ParentElement as _, Render, Styled as _,
        TestAppContext, div, point, px, size,
    };

    /// Two runs of text in reading order; the first has a link on "REF-1".
    struct Page {
        handles: Vec<TextSelectionHandle>,
        picked: Picked,
        clicks: Rc<Cell<usize>>,
        hovers: Rc<RefCell<Vec<Option<usize>>>>,
    }

    const FIRST: &str = "see REF-1 for the rest";
    const SECOND: &str = "second line here";

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let base = TextBase {
                family: "Menlo".into(),
                size: px(14.),
                color: gpui_kit::black(),
                weight: FontWeight::NORMAL,
                line_height: 1.5,
            };
            let run = |i: usize, text: &str, spans: Vec<Span>| {
                let clicks = self.clicks.clone();
                let hovers = self.hovers.clone();
                RichText::new(("r", i), text.to_owned(), spans, base.clone())
                    .selectable(Selectable {
                        handle: self.handles[i].clone(),
                        order: i as u64,
                        picked: self.picked.clone(),
                        color: gpui_kit::black(),
                    })
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .on_hover(move |l, _, _, _| hovers.borrow_mut().push(l))
            };
            let link = vec![Span {
                range: 4..9,
                look: Look::Link,
                link: Some(7),
                ..Default::default()
            }];
            div()
                .size_full()
                .child(TextSelectionLayer)
                .child(div().w(px(400.)).h(px(30.)).child(run(0, FIRST, link)))
                .child(div().w(px(400.)).h(px(30.)).child(run(1, SECOND, vec![])))
        }
    }

    fn page(cx: &mut TestAppContext) -> (gpui_kit::Entity<Page>, &mut gpui_kit::VisualTestContext) {
        cx.update(|cx| cx.set_global(crate::theme::Theme::dark(&[])));
        let (view, cx) = cx.add_window_view(|_, cx| Page {
            handles: vec![
                TextSelectionHandle::new(FIRST, cx),
                TextSelectionHandle::new(SECOND, cx),
            ],
            picked: Rc::default(),
            clicks: Rc::default(),
            hovers: Rc::default(),
        });
        cx.update(|w, cx| {
            let _ = w.draw(cx);
        });
        (view, cx)
    }

    fn redraw(cx: &mut gpui_kit::VisualTestContext) {
        cx.update(|w, cx| {
            w.refresh();
            let _ = w.draw(cx);
        });
    }

    /// The x of a character in the 14 px Menlo run (about 8.4 px a character).
    fn x(ch: usize) -> Pixels {
        px(ch as f32 * 8.43 + 2.)
    }

    #[gpui_kit::test]
    fn a_drag_across_two_runs_selects_from_one_into_the_other(cx: &mut TestAppContext) {
        let (view, cx) = page(cx);
        cx.simulate_mouse_down(
            point(x(0), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(x(6), px(40.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_up(
            point(x(6), px(40.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        redraw(cx);
        let picked = view.read_with(cx, |p, _| p.picked.borrow().clone());
        assert_eq!(picked.get(&0), Some(&(0..FIRST.len())), "{picked:?}");
        assert_eq!(picked.get(&1).map(|r| r.start), Some(0), "{picked:?}");
        let text = cx.update(TextSelection::selected_text);
        assert!(
            text.starts_with(FIRST) && text.contains("second"),
            "{text:?}"
        );
        // READ-15: nothing was opened by the drag.
        assert_eq!(view.read_with(cx, |p, _| p.clicks.get()), 0);
    }

    #[gpui_kit::test]
    fn a_click_on_a_link_opens_it_and_a_drag_from_it_only_selects(cx: &mut TestAppContext) {
        let (view, cx) = page(cx);
        cx.simulate_click(point(x(6), px(10.)), Modifiers::default());
        assert_eq!(
            view.read_with(cx, |p, _| p.clicks.get()),
            1,
            "a click opens the link"
        );

        cx.simulate_mouse_down(
            point(x(6), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(x(8), px(10.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(x(20), px(10.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_up(
            point(x(20), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        redraw(cx);
        assert_eq!(
            view.read_with(cx, |p, _| p.clicks.get()),
            1,
            "the drag opened nothing"
        );
        assert!(view.read_with(cx, |p, _| p.picked.borrow().contains_key(&0)));
    }

    #[gpui_kit::test]
    fn no_hover_is_reported_while_the_button_is_held(cx: &mut TestAppContext) {
        let (view, cx) = page(cx);
        cx.simulate_mouse_down(
            point(x(15), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.simulate_mouse_move(
            point(x(6), px(10.)),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_up(
            point(x(6), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        let held: Vec<Option<usize>> = view.read_with(cx, |p, _| p.hovers.borrow().clone());
        assert!(!held.contains(&Some(7)), "hover while dragging: {held:?}");
        cx.simulate_mouse_move(point(x(6), px(12.)), None, Modifiers::default());
        let free: Vec<Option<usize>> = view.read_with(cx, |p, _| p.hovers.borrow().clone());
        assert_eq!(free.last(), Some(&Some(7)), "hover once released: {free:?}");
    }

    #[gpui_kit::test]
    fn double_click_selects_a_word(cx: &mut TestAppContext) {
        let (view, cx) = page(cx);
        let at = point(x(18), px(10.));
        cx.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 1,
        });
        cx.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 2,
        });
        redraw(cx);
        let text = cx.update(TextSelection::selected_text);
        assert_eq!(text.trim(), "rest", "{text:?}");
        let _ = view;
    }

    fn press(cx: &mut gpui_kit::VisualTestContext, at: Point<Pixels>, n: usize, m: Modifiers) {
        cx.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: m,
            click_count: n,
            first_mouse: false,
        });
        cx.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: m,
            click_count: n,
        });
    }

    #[gpui_kit::test]
    fn triple_click_selects_the_run_and_shift_click_extends(cx: &mut TestAppContext) {
        let (_view, cx) = page(cx);
        let at = point(x(13), px(10.));
        for n in 1..=3 {
            press(cx, at, n, Modifiers::default());
        }
        redraw(cx);
        let text = cx.update(TextSelection::selected_text);
        assert_eq!(text.trim(), FIRST, "{text:?}");

        press(cx, point(x(0), px(10.)), 1, Modifiers::default());
        press(cx, point(x(6), px(40.)), 1, Modifiers::shift());
        redraw(cx);
        let text = cx.update(TextSelection::selected_text);
        assert!(
            text.starts_with(FIRST) && text.contains("second"),
            "{text:?}"
        );
    }

    #[test]
    fn one_row_is_one_quad_and_three_rows_are_three() {
        let b = Bounds::new(point(px(0.), px(0.)), size(px(100.), px(60.)));
        let one = selection_quads(point(px(10.), px(0.)), point(px(40.), px(0.)), b, px(20.));
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].size.width, px(30.));
        let three = selection_quads(point(px(10.), px(0.)), point(px(40.), px(40.)), b, px(20.));
        assert_eq!(three.len(), 3);
        assert_eq!(three[1].size.height, px(20.));
        assert_eq!(three[2].size.width, px(40.));
    }
}
