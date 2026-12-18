//! One horizontal window transition for all four native hosts.
//! Each host supplies widths in its own window units and owns frame scheduling.

use std::time::{Duration, Instant};

use super::metrics::{KEYPAD_W, MARGIN, WIDE_CONTENT_W};

pub const FRAME_INTERVAL: Duration = Duration::from_millis(16);
pub const DURATION: Duration = Duration::from_millis(120);

/// Right inset in design coordinates while the numeric keypad travels as
/// one block. The measured menu can give the compact keypad extra space.
pub fn keypad_right_inset(width: f32, compact_width: f32) -> f32 {
    let wide = WIDE_CONTENT_W + 2.0 * MARGIN;
    let extra = ((compact_width - KEYPAD_W) * 0.5 - MARGIN).max(0.0);
    let remaining = (wide - width) / (wide - compact_width).max(1.0);
    MARGIN + extra * remaining.clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug)]
pub struct WidthSlide {
    from: f32,
    to: f32,
    started: Instant,
}

impl WidthSlide {
    pub fn new(from: f32, to: f32, now: Instant) -> Option<Self> {
        if !from.is_finite()
            || !to.is_finite()
            || from <= 0.0
            || to <= 0.0
            || (to - from).abs() < 1.0
        {
            return None;
        }
        Some(Self {
            from,
            to,
            started: now,
        })
    }

    /// Smoothstep has zero speed at both ends. Elapsed time keeps slow frames
    /// from prolonging a slide and lets a new command start at the current width.
    pub fn sample(self, now: Instant) -> (f32, bool) {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed >= DURATION {
            return (self.to, true);
        }
        let t = elapsed.as_secs_f32() / DURATION.as_secs_f32();
        let eased = t * t * (3.0 - 2.0 * t);
        (self.from + (self.to - self.from) * eased, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_block_is_centered_when_compact_and_tracks_the_right_edge() {
        let wide = WIDE_CONTENT_W + 2.0 * MARGIN;
        for compact in [KEYPAD_W + 2.0 * MARGIN, 318.0, 331.0] {
            let right = |w| keypad_right_inset(w, compact);
            assert_eq!(right(compact), (compact - KEYPAD_W) / 2.0);
            assert_eq!(right(wide), MARGIN);
            let x = |w| w - right(w) - KEYPAD_W;
            assert!(x(compact) < x(400.0) && x(400.0) < x(wide));
        }
    }

    #[test]
    fn both_directions_are_monotonic_and_land_exactly_even_after_a_slow_frame() {
        let start = Instant::now();
        for (from, to) in [(318., 604.), (604., 318.), (374.5, 1030.)] {
            let slide = WidthSlide::new(from, to, start).unwrap();
            assert_eq!(slide.sample(start), (from, false));
            let mut last = from;
            for frame in 1..8 {
                let (width, done) = slide.sample(start + FRAME_INTERVAL * frame);
                assert_eq!(done, FRAME_INTERVAL * frame >= DURATION);
                assert!((width - last) * (to - from) > 0.);
                assert!((width - to).abs() < (last - to).abs());
                last = width;
            }
            assert_eq!(slide.sample(start + DURATION), (to, true));
            assert_eq!(slide.sample(start + Duration::from_secs(2)), (to, true));
        }
    }

    #[test]
    fn interrupted_slide_reverses_at_current_width_without_restarting_at_an_endpoint() {
        let now = Instant::now();
        let midway = now + DURATION / 2;
        let (width, _) = WidthSlide::new(318., 604., now).unwrap().sample(midway);
        assert_eq!(width, 461.);
        let back = WidthSlide::new(width, 318., midway).unwrap();
        assert_eq!(back.sample(midway), (width, false));
        assert_eq!(back.sample(midway + DURATION), (318., true));
        for other in [604., 604.25, f32::NAN, f32::INFINITY, 0.] {
            assert!(WidthSlide::new(604., other, now).is_none());
        }
    }
}
