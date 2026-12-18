//! Winit owns the monitor DPI and frame. Slint uses the calculator's content
//! scale for drawing, hit testing, native editors and popup placement.
use slint::platform::WindowEvent;
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, LogicalSize, PhysicalSize};

use crate::{content_scale::physical_scale, presentation, AppWindow};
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

        let normal = !window.is_maximized() && !window.is_fullscreen() && !window.is_minimized();
        if normal && last == Some(next) && window.size() != pixels(logical, window.scale_factor()) {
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
        } else {
            minimum
        };
        last = Some(next);
        window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor });

        // Winit caches size limits in physical pixels even when Slint's logical
        // constraints have not changed since the previous monitor.
        let limit = native(pixels(minimum, scale_factor));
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
