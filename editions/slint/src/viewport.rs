//! Winit owns the monitor DPI and frame. Slint uses the calculator's content
//! scale for drawing, hit testing, native editors and popup placement.
use slint::platform::WindowEvent;
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, LogicalSize, PhysicalSize, Timer, TimerMode, Window};
use std::{rc::Rc, time::Instant};

use crate::{
    classic::{
        self,
        slide::{keypad_right_inset, WidthSlide, FRAME_INTERVAL},
    },
    content_scale::physical_scale,
    presentation, AppWindow,
};
use rustic_calc_app::{engine::Mode, i18n::Lang, startup::ThemeMode};

fn pixels(size: LogicalSize, scale: f32) -> PhysicalSize {
    PhysicalSize::new(
        (size.width * scale).round() as u32,
        (size.height * scale).round() as u32,
    )
}

fn native(size: PhysicalSize) -> winit::dpi::PhysicalSize<u32> {
    winit::dpi::PhysicalSize::new(size.width, size.height)
}

fn normal_window(window: &Window) -> bool {
    !window.is_maximized() && !window.is_fullscreen() && !window.is_minimized()
}

fn set_minimum(window: &Window, size: PhysicalSize) {
    let _ = window.with_winit_window(|w| w.set_min_inner_size(Some(native(size))));
}

fn native_client(window: &Window) -> PhysicalSize {
    // Slint's cached size can lag behind a native resize by one event.
    window
        .with_winit_window(|w| {
            let size = w.inner_size();
            PhysicalSize::new(size.width, size.height)
        })
        .unwrap_or_else(|| window.size())
}

fn switch_size(
    from: Mode,
    to: Mode,
    current: PhysicalSize,
    minimum: LogicalSize,
    scale: f32,
) -> LogicalSize {
    // Both wide modes share the same footprint, including any user-added width.
    if matches!(
        (from, to),
        (Mode::Scientific, Mode::Programmer) | (Mode::Programmer, Mode::Scientific)
    ) && current.width > pixels(minimum, scale).width
    {
        return LogicalSize::new(current.width as f32 / scale, minimum.height);
    }
    minimum
}

fn start_slide(ui: &AppWindow, timer: &Rc<Timer>, from: u32, target: PhysicalSize) {
    let window = ui.window();
    let scale = window.scale_factor();
    let compact = classic::client_size(Mode::Standard, scale).0;
    let mut requested = PhysicalSize::new(from, target.height);
    // Let the window grow past the previous minimum, or shrink to the new one.
    // Apply the target height immediately and animate only the right edge.
    set_minimum(
        window,
        PhysicalSize::new(requested.width.min(target.width), target.height),
    );
    ui.set_slide_width(from as f32 / scale);
    ui.set_sliding(true);
    ui.set_slide_inset(keypad_right_inset(requested.width as f32 / scale, compact));
    if window.size() != requested {
        window.set_size(requested);
    }

    let weak = ui.as_weak();
    let timer_weak = Rc::downgrade(timer);
    let mut slide = None;
    let mut prepared = from;
    timer.start(TimerMode::Repeated, FRAME_INTERVAL, move || {
        let (Some(ui), Some(timer)) = (weak.upgrade(), timer_weak.upgrade()) else {
            return;
        };
        let window = ui.window();
        // Start the clock on the first tick so the initial layout and glyph
        // rasterization cannot consume the whole animation on a slow renderer.
        let now = Instant::now();
        if slide.is_none() {
            slide = WidthSlide::new(from as f32, target.width as f32, now);
        }
        let (width, done) = slide.map_or((target.width as f32, true), |s| {
            s.sample(now + FRAME_INTERVAL)
        });
        let width = width.round() as u32;
        // On collapse paint the next, narrower layout before the native
        // frame clips its right edge. Growth can expose a new strip first.
        let frame = if from > target.width {
            std::mem::replace(&mut prepared, width)
        } else {
            width
        };
        let interrupted = !normal_window(window) || native_client(window) != requested;
        if (done && frame == target.width) || interrupted {
            timer.stop();
            ui.set_sliding(false);
            set_minimum(window, target);
        }
        if !interrupted {
            ui.set_slide_width(width as f32 / scale);
            ui.set_slide_inset(keypad_right_inset(width as f32 / scale, compact));
            if requested.width != frame {
                requested.width = frame;
                window.set_size(requested);
            }
        }
    });
}

pub fn install(
    ui: &AppWindow,
    current: impl Fn(&AppWindow, bool) -> (Mode, Lang, ThemeMode) + 'static,
    mut on_ready: Option<Box<dyn FnOnce()>>,
) {
    use winit::event::WindowEvent as Event;

    let weak = ui.as_weak();
    let mut last = None;
    let mut title_theme = None;
    let mut theme_changed = false;
    let mut minimum = LogicalSize::default();
    let mut logical = LogicalSize::default();
    let timer = Rc::new(Timer::default());
    let screenshot = on_ready.is_some();
    ui.window().on_winit_window_event(move |window, event| {
        match event {
            Event::ThemeChanged(_) => {
                theme_changed = true;
                let _ = window.with_winit_window(|w| w.request_redraw());
                return EventResult::Propagate;
            }
            Event::RedrawRequested | Event::ScaleFactorChanged { .. } => {}
            _ => return EventResult::Propagate,
        }
        let Some(ui) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        let (mode, lang, theme) = current(&ui, std::mem::take(&mut theme_changed));
        #[cfg(windows)]
        if title_theme.is_none() {
            use winit::platform::windows::{IconExtWindows, WindowExtWindows};
            // Reuse the executable's embedded calc.ico (assets/calc.rc).
            if let Ok(icon) = winit::window::Icon::from_resource(1, None) {
                let _ = window.with_winit_window(|w| {
                    w.set_window_icon(Some(icon.clone()));
                    w.set_taskbar_icon(Some(icon));
                });
            }
        }
        if title_theme != Some(theme) {
            title_theme = Some(theme);
            let native_theme = match theme {
                ThemeMode::System => None,
                ThemeMode::White => Some(winit::window::Theme::Light),
                ThemeMode::Dark => Some(winit::window::Theme::Dark),
            };
            let _ = window.with_winit_window(|w| w.set_theme(native_theme));
        }
        let next = (mode, lang);
        // A resize may complete synchronously or in a later event. Queue the
        // snapshot only after Slint has the target size on a redraw.
        let mut capture_if_ready = |logical| {
            if on_ready.is_some() && window.size() == pixels(logical, window.scale_factor()) {
                if let Some(ready) = on_ready.take() {
                    slint::Timer::single_shot(std::time::Duration::ZERO, ready);
                }
            }
        };
        let (scale_factor, writer) = match event {
            // At creation Slint supplies the monitor scale, including its
            // SLINT_SCALE_FACTOR override. Never reapply the curve on a mode switch.
            Event::RedrawRequested if last != Some(next) => {
                let current = window.scale_factor();
                let scale = if last.is_none() {
                    physical_scale(current)
                } else {
                    current
                };
                (scale, None)
            }
            Event::RedrawRequested => {
                capture_if_ready(logical);
                return EventResult::Propagate;
            }
            Event::ScaleFactorChanged {
                scale_factor,
                inner_size_writer,
            } => (
                physical_scale(*scale_factor as f32),
                Some(inner_size_writer.clone()),
            ),
            _ => return EventResult::Propagate,
        };

        let normal = normal_window(window);
        let switch_from = last
            .map(|(previous, _)| previous)
            .filter(|&previous| normal && previous != mode && writer.is_none() && !screenshot);
        let current = native_client(window);
        let moving = timer.running();
        if moving {
            // Retarget from the visible width. A monitor change must never
            // treat an intermediate animation frame as a user resize.
            timer.stop();
            ui.set_sliding(false);
        } else if normal
            && last == Some(next)
            && window.size() != pixels(logical, window.scale_factor())
        {
            // Only a manual resize changes the reference size. Rounded monitor
            // transitions must not feed back into the next calculation.
            logical = window.size().to_logical(window.scale_factor());
        }
        let resized = last.is_some_and(|(previous, _)| previous == mode) && logical != minimum;
        minimum = presentation::layout(&ui, mode, lang, scale_factor);
        logical = if resized {
            LogicalSize::new(
                logical.width.max(minimum.width),
                logical.height.max(minimum.height),
            )
        } else if let Some(previous) = switch_from.filter(|_| !moving) {
            switch_size(previous, mode, current, minimum, scale_factor)
        } else {
            minimum
        };
        last = Some(next);
        window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });

        // Winit caches size limits in physical pixels even when Slint's logical
        // constraints have not changed since the previous monitor.
        let client = pixels(logical, scale_factor);
        if switch_from.is_some() && current.width != client.width && classic::animations_enabled() {
            start_slide(&ui, &timer, current.width, client);
            return EventResult::Propagate;
        }
        set_minimum(window, pixels(minimum, scale_factor));
        if normal {
            if let Some(mut writer) = writer {
                if writer.request_inner_size(native(client)).is_err() {
                    window.set_size(client);
                }
            } else {
                if client != window.size() {
                    window.set_size(client);
                    if client != window.size() {
                        let _ = window.with_winit_window(|w| w.request_redraw());
                        return EventResult::PreventDefault;
                    }
                }
                capture_if_ready(logical);
            }
        }
        if matches!(event, Event::ScaleFactorChanged { .. }) {
            EventResult::PreventDefault
        } else {
            EventResult::Propagate
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_modes_keep_manual_width_and_snap_to_the_new_height() {
        use Mode::{Programmer, Scientific, Standard};
        for dpi in [96., 144., 192.] {
            let scale = physical_scale(dpi / 96.);
            for (from, to) in [(Scientific, Programmer), (Programmer, Scientific)] {
                let (w, h) = classic::client_size(to, scale);
                let minimum = LogicalSize::new(w, h);
                let expected = pixels(minimum, scale);
                let larger = PhysicalSize::new(expected.width + 111, expected.height + 50);
                let switch = |mode| pixels(switch_size(mode, to, larger, minimum, scale), scale);
                assert_eq!(
                    switch(from),
                    PhysicalSize::new(larger.width, expected.height)
                );
                assert_eq!(switch(Standard), expected);
            }
        }
    }

    #[test]
    fn client_sizes_round_once_at_the_content_scale() {
        use crate::classic::{self, metrics};
        use rustic_calc_app::startup::MODES;
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let k = physical_scale(dpi as f32 / 96.);
            for mode in MODES {
                let (w, h) = classic::client_size(mode, k);
                let actual = pixels(LogicalSize::new(w, h), k);
                let (min_w, body) = classic::mode_client_size(mode, 0);
                assert!(actual.width >= (min_w as f32 * k).round() as u32);
                assert_eq!(
                    actual.height,
                    ((body as f32 + classic::menu_height(k).ceil()) * k).round() as u32
                );
                for lang in [Lang::Ru, Lang::En] {
                    let titles = classic::menu_widths(lang, k).iter().sum::<f32>() * k;
                    let gaps = 4. * (metrics::MENU_ITEM_GAP * k).round()
                        + 2. * (metrics::MENU_EDGE_PAD * k).round();
                    assert!(actual.width >= (titles + gaps).round() as u32);
                }
            }
        }
    }
}
