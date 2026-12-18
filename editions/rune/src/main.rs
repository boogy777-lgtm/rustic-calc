#![cfg_attr(windows, windows_subsystem = "windows")]

mod calculator;
#[allow(dead_code)]
#[path = "../../../src/ui/classic.rs"]
mod classic;
#[path = "../../../src/ui/content_scale.rs"]
mod content_scale;
mod forms;
mod menu;
mod platform;
mod widgets;

use std::cell::Cell;

use rune::{App, AppSpec, ColorScheme, Cx, El, Env, Key, KeyEvent, Tx, col, el, row};
use rustic_calc_app::actions::Action;
use rustic_calc_app::engine::Mode;
use rustic_calc_app::i18n::Lang;
use rustic_calc_app::keypad::{KeyInput, action_for_char, action_for_key};
use rustic_calc_app::startup::{self, LaunchOptions, ThemeMode};
use rustic_calc_app::units::Date;

use calculator::Calculator;
use classic::{Command, color, metrics, palette};
use forms::Forms;
use menu::Panel;
use metrics::{COLUMN_GAP, MARGIN};
use widgets::Ui;

struct State {
    mode: Mode,
    lang: Lang,
    theme: ThemeMode,
    panel: Panel,
    grouping: bool,
    history: bool,
    can_paste: bool,
    calculator: Calculator,
    forms: Forms,
    monitor: Option<f32>,
    requested_size: Option<(f32, f32)>,
    // Immediate input builds a view before the host receives the new viewport.
    // Only that build needs the requested client dimensions.
    first_layout: Cell<Option<(f32, f32)>>,
    // Tx::scale includes the *last committed* view zoom, even if multiple
    // events and polls are processed before Rune commits another view.
    drawn_zoom: Cell<f32>,
}

impl State {
    fn new(options: LaunchOptions, today: Date) -> Self {
        Self {
            mode: options.mode,
            lang: options.lang,
            theme: options.theme,
            panel: Panel::Main,
            grouping: classic::DEFAULT_GROUPING,
            history: classic::DEFAULT_HISTORY,
            can_paste: false,
            calculator: Calculator::new(),
            forms: Forms::new(today),
            monitor: None,
            requested_size: None,
            first_layout: Cell::new(None),
            drawn_zoom: Cell::new(1.0),
        }
    }

    fn set_mode(&mut self, mode: Mode, tx: &mut Tx) {
        // The native window jump and Rune's layout animation are independent.
        // End any running tracks (including an opening menu) in this commit.
        tx.settle();
        self.forms.dismiss();
        self.panel = Panel::Main;
        self.history = false;
        self.mode = mode;
        self.sync_window(tx, true);
    }

    fn sync_window(&mut self, tx: &mut Tx, switching: bool) -> bool {
        let measured = tx.scale() / self.drawn_zoom.get();
        let same_monitor = self
            .monitor
            .filter(|scale| (scale - measured).abs() < 0.0001);
        if !switching && same_monitor.is_some() {
            return false;
        }
        let monitor = same_monitor.unwrap_or(measured);
        let size = window_size(self.mode, monitor);
        // Keep the user's size when moving between units, dates and worksheets.
        if same_monitor.is_some() && self.requested_size == Some(size) {
            return false;
        }
        self.monitor = Some(monitor);
        self.requested_size = Some(size);
        if switching {
            // Mirror Rune's Windows client rounding before laying out controls.
            let zoom = content_scale::logical_scale(monitor);
            let points = |n: f32| (n * monitor).round() / monitor / zoom;
            self.first_layout
                .set(Some((points(size.0), points(size.1))));
        } else {
            self.first_layout.set(None);
        }
        tx.set_window_size_limits(Some(size), None);
        tx.resize_window_instant(size);
        true
    }

    fn apply(&mut self, action: Action) {
        if Calculator::supports(self.mode) {
            self.calculator.apply(self.mode, self.lang, action);
        } else {
            self.forms.apply(self.mode, action);
        }
    }

    fn copy_text(&self) -> String {
        if Calculator::supports(self.mode) {
            self.calculator.display(self.mode, self.lang, self.grouping)
        } else {
            self.forms.result_text(self.mode, self.lang, self.grouping)
        }
    }

    fn paste(&mut self, value: &str) {
        if self.panel != Panel::Main || value.is_empty() {
            return;
        }
        if Calculator::supports(self.mode) {
            self.calculator.paste(self.mode, value);
        } else {
            self.forms.paste(self.mode, value);
        }
    }
}

fn window_size(mode: Mode, monitor: f32) -> (f32, f32) {
    let (w, h) = classic::client_size(mode, content_scale::physical_scale(monitor));
    let zoom = content_scale::logical_scale(monitor);
    (w * zoom, h * zoom)
}

fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    // Initial placement and changes of monitor DPI.
    s.sync_window(tx, false)
}

// Mode and menu shortcuts precede focused editors. Rune keeps IME composition,
// navigation, text selection and editing keys inside the actual input.
fn capture(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    match event.key {
        Key::Command(c) if c.is_ascii() && !event.mods.shift && !event.mods.alt => {
            if let Some(mode) = startup::mode_shortcut(c as u8) {
                s.command(Command::Mode(mode), tx);
            } else if c == 'c' && !tx.text_focused() && s.panel == Panel::Main {
                tx.copy(s.copy_text());
            } else if c == 'h' && classic::has_history_popup(s.mode) {
                s.command(Command::History, tx);
            } else {
                return false;
            }
        }
        Key::Function(1) => s.command(Command::Help, tx),
        Key::Function(10) => s.open_menu(0, tx),
        _ if s.panel != Panel::Main => return s.panel_key(&event.key, tx),
        Key::Escape if s.history => s.history = false,
        Key::Escape if s.forms.dismiss() => {}
        Key::Function(2) if s.mode == Mode::Coordinates => s.apply(Action::CoordinateInfo),
        _ => return false,
    }
    true
}

fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.panel != Panel::Main || tx.text_focused() || event.mods.cmd || event.mods.alt {
        return false;
    }
    let action = match &event.key {
        Key::Enter if !Calculator::supports(s.mode) => Some(Action::Calculate),
        Key::Enter => action_for_key(s.mode, KeyInput::Enter),
        Key::Backspace => action_for_key(s.mode, KeyInput::Backspace),
        Key::Escape => action_for_key(s.mode, KeyInput::Escape),
        Key::Delete => action_for_key(s.mode, KeyInput::Delete),
        Key::Text(value) if value.len() == 1 => {
            action_for_char(s.mode, value.as_bytes()[0] as char)
        }
        _ => None,
    };
    if let Some(action) = action {
        s.apply(action);
        true
    } else {
        false
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let monitor = s.monitor.unwrap_or(1.0);
    let zoom = content_scale::logical_scale(monitor);
    cx.zoom(zoom);
    s.drawn_zoom.set(zoom);
    let scale = content_scale::physical_scale(monitor);
    // Always observe the actual viewport so manual resizing, DPI changes and
    // Windows' pixel rounding take effect as soon as the host reports them.
    let (width, height) = s.first_layout.take().unwrap_or(cx.window_size());
    let ui = Ui {
        palette: palette::resolve(s.theme, cx.system_dark()),
        width,
        height,
        menu_height: classic::menu_height(scale),
        scale,
    };
    let p = ui.palette;
    let mut body = row()
        .grow(1.0)
        .min_h(0.0)
        .padding(MARGIN)
        .gradient(Ui::color(p.bg_top), Ui::color(p.bg_bottom));
    if Calculator::supports(s.mode) {
        body = body.child(s.calculator.view(s.mode, s.lang, s.grouping, ui));
    } else {
        if classic::has_sidebar(s.mode) {
            body = body
                .gap(COLUMN_GAP)
                .child(s.calculator.sidebar(s.mode, s.lang, ui));
        }
        body = body.child(
            s.forms
                .view(s.mode, s.lang, ui, s.grouping)
                .grow(1.0)
                .min_w(0.0),
        );
    }
    if s.panel != Panel::Main || s.history {
        body = body.child(
            el().key("dismiss-panel")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut State| {
                    s.panel = Panel::Main;
                    s.history = false;
                }),
        );
    }
    let root = col()
        .key("calculator")
        .size(width, height)
        .fill(Ui::color(p.panel))
        .on_paste(|s: &mut State, value, _| s.paste(value))
        .child(ui.menu_bar(s))
        .child(body);
    // Rune always constrains the outermost element to the current viewport.
    el().w_full()
        .h_full()
        .child(ui.overlay(root, s).absolute(0.0, 0.0))
}

fn color_scheme(theme: ThemeMode) -> ColorScheme {
    match theme {
        ThemeMode::System => ColorScheme::System,
        ThemeMode::White => ColorScheme::Light,
        ThemeMode::Dark => ColorScheme::Dark,
    }
}

fn app(state: State, size: (f32, f32)) -> App<State> {
    let scheme = color_scheme(state.theme);
    AppSpec {
        min_size: Some(size),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::without_init(state.lang.text().app_title, size, view)
    }
    .with_state(state)
    .color_scheme(scheme)
    // Drain both mode shortcuts and menu presses before drawable acquisition.
    // The host can apply the pending window size before presenting the new UI.
    .keyboard_dispatch(rune::KeyboardDispatch::Immediate)
    .pointer_dispatch(rune::PointerDispatch::Immediate)
    .on_key_capture(capture)
    .args([])
}

fn main() -> Result<(), String> {
    let mut options = LaunchOptions::parse(std::env::args().skip(1));
    let screenshot = options.screenshot.take();
    let scale = platform::initial_scale();
    let size = window_size(options.mode, scale);
    let app = app(State::new(options, platform::today()), size);
    if let Some(path) = screenshot {
        let mut runtime =
            app.headless_runtime(size, Env::new(platform::system_prefers_dark(), scale));
        runtime.frame(0.0);
        let pixels = runtime.capture_subtree_pixels("calculator")?;
        let (w, h, rgba) = pixels.to_rgba().ok_or("Rune returned no RGBA pixels")?;
        rune::render::write_png(path.as_ref(), w, h, &rgba).map_err(|e| e.to_string())?;
    } else {
        #[cfg(windows)]
        rune::set_app_icon_resource(1);
        app.run();
    }
    Ok(())
}

#[cfg(test)]
mod tests;
