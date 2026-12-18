//! Winit owns the monitor DPI and frame. Slint uses the calculator's content
//! scale for drawing, hit testing, native editors and popup placement.
use slint::platform::WindowEvent;
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, LogicalSize, PhysicalSize};

use crate::{content_scale::physical_scale, AppWindow};

fn pixels(size: LogicalSize, scale: f32) -> PhysicalSize {
    PhysicalSize::new(
        (size.width * scale).round() as u32,
        (size.height * scale).round() as u32,
    )
}

fn native(size: PhysicalSize) -> winit::dpi::PhysicalSize<u32> {
    winit::dpi::PhysicalSize::new(size.width, size.height)
}

pub fn install(ui: &AppWindow, mut on_ready: Option<Box<dyn FnOnce()>>) {
    use winit::event::WindowEvent as Event;

    let weak = ui.as_weak();
    let mut compact = None;
    let mut logical = LogicalSize::default();
    ui.window().on_winit_window_event(move |window, event| {
        match event {
            Event::RedrawRequested | Event::ScaleFactorChanged { .. } => {}
            _ => return EventResult::Propagate,
        }
        let Some(ui) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        let next = ui.get_compact();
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
            Event::RedrawRequested if compact != Some(next) => {
                let current = window.scale_factor();
                let scale = if compact.is_none() {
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

        let normal = !window.is_maximized() && !window.is_fullscreen() && !window.is_minimized();
        if compact != Some(next) {
            logical = LogicalSize::new(ui.get_client_width(), ui.get_client_height());
            compact = Some(next);
        } else if normal && window.size() != pixels(logical, window.scale_factor()) {
            // Only a manual resize changes the reference size. Rounded monitor
            // transitions must not feed back into the next calculation.
            logical = window.size().to_logical(window.scale_factor());
        }
        window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });

        // Winit caches size limits in physical pixels even when Slint's logical
        // constraints have not changed since the previous monitor.
        let min = LogicalSize::new(ui.get_client_min_width(), ui.get_client_min_height());
        let limit = native(pixels(min, scale_factor));
        let _ = window.with_winit_window(|w| w.set_min_inner_size(Some(limit)));
        if normal {
            let client = pixels(logical, scale_factor);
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
    fn client_sizes_round_once_at_the_content_scale() {
        let standard = LogicalSize::new(400., 532.);
        let full = LogicalSize::new(760., 760.);
        for (size, monitor, width, height) in [
            (standard, 0.75, 300, 399),
            (standard, 1.5, 458, 609),
            (full, 1.5, 870, 870),
            (standard, 1.0, 400, 532),
        ] {
            let client = pixels(size, physical_scale(monitor));
            assert_eq!(client, PhysicalSize::new(width, height));
        }
    }
}
