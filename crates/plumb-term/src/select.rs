//! Drag-selecting past the view's edge (TERM-10). Pure apart from the `Term` it is
//! given, so it is tested without a window.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::term::Term;

/// The fastest scroll, in lines per step, however far past the edge the pointer is.
const MAX_SPEED: i32 = 8;

/// Lines to scroll for a pointer `y` pixels below the view's top, in a view of `rows`
/// rows of `cell_h` pixels: positive above the top (into the history), negative below
/// the bottom, 0 inside. Further past the edge scrolls faster.
pub fn edge_speed(y: f32, cell_h: f32, rows: usize) -> i32 {
    let h = cell_h.max(1.);
    let bottom = h * rows as f32;
    if y < 0. {
        (1 + (-y / h) as i32).min(MAX_SPEED)
    } else if y >= bottom {
        -(1 + ((y - bottom) / h) as i32).min(MAX_SPEED)
    } else {
        0
    }
}

/// The grid point under a pointer at (`x`, `y`) pixels from the view's top left,
/// clamped to the view, at the current scroll.
pub fn point_at<T>(term: &Term<T>, x: f32, y: f32, cell: (f32, f32)) -> (Point, Side) {
    let (w, h) = (cell.0.max(1.), cell.1.max(1.));
    let (x, y) = (x.max(0.), y.max(0.));
    let cols = term.columns();
    let rows = term.screen_lines();
    let col = ((x / w) as usize).min(cols.saturating_sub(1));
    let row = ((y / h) as usize).min(rows.saturating_sub(1));
    let side = if x % w > w / 2. {
        Side::Right
    } else {
        Side::Left
    };
    let offset = term.grid().display_offset() as i32;
    (Point::new(Line(row as i32 - offset), Column(col)), side)
}

/// One step of a drag held past the edge: scrolls, then moves the selection's end to the
/// pointer. Returns whether the pointer is past an edge, so the caller keeps stepping.
pub fn edge_step<T: EventListener>(term: &mut Term<T>, x: f32, y: f32, cell: (f32, f32)) -> bool {
    let speed = edge_speed(y, cell.1, term.screen_lines());
    if speed == 0 {
        return false;
    }
    term.scroll_display(Scroll::Delta(speed));
    let (point, side) = point_at(term, x, y, cell);
    if let Some(sel) = term.selection.as_mut() {
        sel.update(point, side);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::selection::{Selection, SelectionType};
    use alacritty_terminal::term::Config;
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::vte::ansi::Processor;

    const CELL: (f32, f32) = (8., 16.);

    /// A 20×10 terminal after `seq 1 100`, with the prompt line empty at the bottom.
    fn seq_100() -> Term<VoidListener> {
        let mut term = Term::new(Config::default(), &TermSize::new(20, 10), VoidListener);
        let mut parser: Processor = Processor::new();
        let text: String = (1..=100).map(|n| format!("{n}\r\n")).collect();
        parser.advance(&mut term, text.as_bytes());
        term
    }

    #[test]
    fn speed_is_zero_inside_and_grows_past_the_edge() {
        assert_eq!(edge_speed(0., 16., 10), 0);
        assert_eq!(edge_speed(159., 16., 10), 0);
        assert_eq!(edge_speed(-1., 16., 10), 1);
        assert_eq!(edge_speed(-40., 16., 10), 3);
        assert_eq!(edge_speed(-1000., 16., 10), MAX_SPEED);
        assert_eq!(edge_speed(160., 16., 10), -1);
        assert_eq!(edge_speed(200., 16., 10), -3);
    }

    #[test]
    fn holding_above_the_view_selects_back_to_line_one() {
        let mut term = seq_100();
        // Press on the last line of output ("100"), at the right of the number.
        let (start, _) = point_at(&term, 30., 8. * 16. + 4., CELL);
        term.selection = Some(Selection::new(SelectionType::Simple, start, Side::Right));

        // Hold the pointer above the view, at the first column, without moving it.
        let mut steps = 0;
        while edge_step(&mut term, 0., -10., CELL) {
            steps += 1;
            if term.grid().display_offset() == term.grid().history_size() {
                // One more step at the top extends to the first cell and changes nothing.
                assert!(edge_step(&mut term, 0., -10., CELL));
                break;
            }
            assert!(steps < 1000, "never reached the top");
        }
        assert!(term.grid().display_offset() > 0);
        let text = term.selection_to_string().unwrap_or_default();
        let want: String = (1..=100)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(text.trim_end(), want);

        // Below the bottom edge it scrolls down again.
        let top = term.grid().display_offset();
        assert!(edge_step(&mut term, 0., 10. * 16. + 5., CELL));
        assert!(term.grid().display_offset() < top);

        // Inside the view, nothing scrolls.
        let here = term.grid().display_offset();
        assert!(!edge_step(&mut term, 0., 50., CELL));
        assert_eq!(term.grid().display_offset(), here);
    }
}
