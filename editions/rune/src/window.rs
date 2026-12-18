//! Resize only the native frame. Rune's layout springs stay out of mode switches.
use super::{Mode, State, classic, content_scale};
use classic::slide::WidthSlide;
use rune::{Cx, Tx};
use std::cell::Cell;
use std::time::{Duration, Instant};

type Size = (f32, f32);

pub(super) fn window_size(mode: Mode, monitor: f32) -> Size {
    let (w, h) = classic::client_size(mode, content_scale::physical_scale(monitor));
    let zoom = content_scale::logical_scale(monitor);
    (w * zoom, h * zoom)
}

struct Slide {
    from: Mode,
    motion: WidthSlide,
    epoch: Instant,
    last_width: f32,
    start: Size,
}

#[derive(Default)]
pub(super) struct Viewport {
    pub animations_enabled: Option<fn() -> bool>,
    monitor: Option<f32>,
    target: Size,
    // Tx::scale includes the *last committed* zoom, even if several events
    // arrive before the next view. Store actual frame sizes in host points.
    drawn_zoom: Cell<Option<f32>>,
    observed: Cell<Size>,
    first_layout: Cell<Option<Size>>,
    slide: Option<Slide>,
}

impl Viewport {
    fn monitor(&self, tx: &Tx) -> f32 {
        let measured = tx.scale() / self.drawn_zoom.get().unwrap_or(1.0);
        self.monitor
            .filter(|scale| (scale - measured).abs() < 0.0001)
            .unwrap_or(measured)
    }

    pub fn switch(&mut self, from: Mode, mode: Mode, tx: &mut Tx) {
        let monitor = self.monitor(tx);
        let same_monitor = self.monitor == Some(monitor);
        let size = window_size(mode, monitor);
        // Keep a manually enlarged window when switching between equal forms.
        if same_monitor && self.target == size {
            return;
        }
        let start = self.observed.get();
        let wide = |m| matches!(m, Mode::Scientific | Mode::Programmer);
        let keep_width = same_monitor && self.slide.is_none() && wide(from) && wide(mode);
        self.monitor = Some(monitor);
        self.target = size;
        if tx.window_maximized() {
            self.slide = None;
            self.first_layout.set(None);
            tx.set_window_size_limits(Some(size), None);
            return;
        }
        let size = if keep_width {
            (start.0.max(size.0), size.1)
        } else {
            size
        };
        // Match Windows client rounding even in the immediate input pass,
        // before the host has had a chance to change the viewport.
        let zoom = content_scale::logical_scale(monitor);
        let points = |n: f32| (n * monitor).round() / monitor / zoom;
        self.first_layout
            .set(Some((points(size.0), points(size.1))));
        self.slide = None;
        if same_monitor && !keep_width && self.animations_enabled.is_some_and(|f| f()) {
            // Rune advances its clock in both native frames and headless tests.
            let epoch = Instant::now();
            let now = epoch + Duration::from_secs_f64(tx.clock());
            if let Some(motion) = WidthSlide::new(start.0, size.0, now) {
                self.slide = Some(Slide {
                    from,
                    motion,
                    epoch,
                    last_width: start.0,
                    start,
                });
                // Allow intermediate widths. The height changes just once.
                tx.set_window_size_limits(Some((start.0.min(size.0), size.1)), None);
                tx.resize_window_instant((start.0, size.1));
                tx.wake_after(Duration::ZERO);
                return;
            }
        }
        tx.set_window_size_limits(Some(self.target), None);
        tx.resize_window_instant(size);
    }

    pub fn poll(&mut self, mode: Mode, tx: &mut Tx) -> bool {
        let monitor = self.monitor(tx);
        if self.monitor != Some(monitor) {
            // Initial placement and changes of monitor DPI always land at once.
            self.monitor = Some(monitor);
            self.target = window_size(mode, monitor);
            self.slide = None;
            self.first_layout.set(None);
            tx.set_window_size_limits(Some(self.target), None);
            tx.resize_window_instant(self.target);
            return true;
        }
        let Some(slide) = &mut self.slide else {
            return false;
        };
        let (w, h) = self.observed.get();
        // A delayed resize acknowledgement may trail the last request. Yield
        // to an external resize outside the range of frames we've sent.
        let near = |a: f32, b: f32| (a - b).abs() * monitor <= 1.0;
        if tx.window_maximized()
            || w < slide.start.0.min(slide.last_width) - 1.0 / monitor
            || w > slide.start.0.max(slide.last_width) + 1.0 / monitor
            || !(near(h, slide.start.1) || near(h, self.target.1))
        {
            self.slide = None;
            self.first_layout.set(None);
            tx.set_window_size_limits(Some(self.target), None);
            return true;
        }
        let now = slide.epoch + Duration::from_secs_f64(tx.clock());
        let (width, finished) = slide.motion.sample(now);
        if finished {
            self.slide = None;
            tx.set_window_size_limits(Some(self.target), None);
        } else {
            // Rune schedules the next display refresh without a timer thread.
            tx.wake_after(Duration::ZERO);
            if near(width, slide.last_width) {
                return false;
            }
            slide.last_width = width;
        }
        tx.instant();
        tx.resize_window_instant((width, self.target.1));
        true
    }

    pub fn layout(&self, mode: Mode, cx: &mut Cx<State>) -> (f32, f32, Option<Mode>, f32) {
        let monitor = self.monitor.unwrap_or(1.0);
        let zoom = content_scale::logical_scale(monitor);
        cx.zoom(zoom);
        self.drawn_zoom.set(Some(zoom));
        let scale = content_scale::physical_scale(monitor);
        let actual = cx.window_size();
        self.observed.set((actual.0 * zoom, actual.1 * zoom));
        let (mut width, height) = if self.slide.is_some() {
            self.first_layout.get()
        } else {
            self.first_layout.take()
        }
        .unwrap_or(actual);
        // The display follows the visible window. The keypad travels as a
        // rigid block. Forms retain their destination layout throughout.
        if self.slide.is_some()
            && matches!(mode, Mode::Standard | Mode::Scientific | Mode::Programmer)
        {
            width = actual.0;
        }
        (
            width,
            height,
            self.slide.as_ref().map(|slide| slide.from),
            scale,
        )
    }
}
