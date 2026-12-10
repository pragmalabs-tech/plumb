//! The history scrollbar's geometry (TERM-9). Pure, so it is tested without a window.
//! `history` is the number of lines above the screen, `rows` the screen's lines, `offset`
//! how many lines the view is scrolled up (0 = at the prompt), `track` the bar's height.

/// The thumb's top and height in pixels, or `None` when there is no history to show.
pub fn thumb(history: usize, rows: usize, offset: usize, track: f32) -> Option<(f32, f32)> {
    if history == 0 || rows == 0 || track <= 0. {
        return None;
    }
    let total = (history + rows) as f32;
    let h = (track * rows as f32 / total).max(16_f32.min(track));
    let room = track - h;
    // offset = history at the top, 0 at the bottom.
    let top = room * (1. - offset.min(history) as f32 / history as f32);
    Some((top, h))
}

/// The offset that puts the thumb's middle at `y` (pixels from the top of the track).
pub fn offset_at(y: f32, history: usize, rows: usize, track: f32) -> usize {
    let Some((_, h)) = thumb(history, rows, 0, track) else {
        return 0;
    };
    let room = (track - h).max(1.);
    let frac = ((y - h / 2.) / room).clamp(0., 1.);
    ((1. - frac) * history as f32).round() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_history_no_thumb() {
        assert_eq!(thumb(0, 40, 0, 400.), None);
    }

    #[test]
    fn the_thumb_sits_at_the_bottom_at_the_prompt_and_at_the_top_at_line_one() {
        let (top, h) = thumb(4960, 40, 0, 400.).unwrap();
        assert_eq!(h, 16.); // 400 * 40 / 5000 = 3.2, raised to the 16 px minimum
        assert_eq!(top, 384.);
        assert_eq!(thumb(4960, 40, 4960, 400.).unwrap().0, 0.);
        let (top, h) = thumb(40, 40, 20, 400.).unwrap();
        assert_eq!((top, h), (100., 200.));
    }

    #[test]
    fn dragging_to_the_top_shows_line_one_and_to_the_bottom_the_prompt() {
        assert_eq!(offset_at(0., 4960, 40, 400.), 4960);
        assert_eq!(offset_at(400., 4960, 40, 400.), 0);
        assert_eq!(offset_at(200., 40, 40, 400.), 20);
    }
}
