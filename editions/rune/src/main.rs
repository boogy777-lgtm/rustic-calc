#![cfg_attr(windows, windows_subsystem = "windows")]

mod calculator;
#[path = "../../../src/ui/content_scale.rs"]
mod content_scale;
mod forms;
#[allow(dead_code)]
#[path = "../../../src/ui/metrics.rs"]
mod metrics;
mod platform;

use std::cell::Cell;

use rune::tok::{self, type_};
use rune::{App, AppSpec, Color, Cx, El, Env, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text};
use rustic_calc_app::actions::Action;
use rustic_calc_app::engine::Mode;
use rustic_calc_app::i18n::Lang;
use rustic_calc_app::keypad::{KeyInput, action_for_char, action_for_key};
use rustic_calc_app::startup::{self, LaunchOptions, MODES, ThemeMode};
use rustic_calc_app::units::Date;

use calculator::Calculator;
use forms::Forms;
use metrics::{GAP, GAP_HAIRLINE, MARGIN, RADIUS_PANEL};

const HEADER: f32 = 30.0;
const MENU_GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Main,
    Modes,
    Options,
    History,
}

struct State {
    mode: Mode,
    lang: Lang,
    theme: ThemeMode,
    panel: Panel,
    grouping: bool,
    calculator: Calculator,
    forms: Forms,
    sizing: Option<(Mode, f32)>,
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
            grouping: false,
            calculator: Calculator::new(),
            forms: Forms::new(today),
            sizing: None,
            drawn_zoom: Cell::new(1.0),
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        self.forms.dismiss();
        self.panel = Panel::Main;
        self.mode = mode;
    }

    fn toggle(&mut self, panel: Panel) {
        self.panel = if self.panel == panel {
            Panel::Main
        } else {
            panel
        };
    }

    fn apply(&mut self, action: Action) {
        if Calculator::supports(self.mode) {
            self.calculator.apply(self.mode, self.lang, action);
        } else {
            self.forms.apply(self.mode, action);
        }
    }
}

fn base_size(mode: Mode) -> (f32, f32) {
    use metrics::*;
    let (width, height) = match mode {
        Mode::Standard | Mode::Statistics => (KEYPAD_W, COMPACT_CONTENT_H),
        Mode::Scientific => (2.0 * KEYPAD_W + COLUMN_GAP, COMPACT_CONTENT_H),
        Mode::Programmer => (
            KEYPAD_WIDE_W + PROGRAMMER_BASE_W,
            PROGRAMMER_CONTENT_H + HEADER + GAP,
        ),
        Mode::UnitConversion | Mode::Worksheet(_) => return (480.0, 424.0),
        Mode::DateCalculation => return (480.0, 480.0),
        Mode::Coordinates => return (600.0, 508.0),
    };
    (width + MARGIN * 2.0, height + HEADER + MENU_GAP)
}

fn window_size(mode: Mode, zoom: f32) -> (f32, f32) {
    let (w, h) = base_size(mode);
    (w * zoom, h * zoom)
}

fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    let scale = tx.scale() / s.drawn_zoom.get();
    let zoom = content_scale::logical_scale(scale);
    if s.sizing
        .is_some_and(|(mode, last)| mode == s.mode && (last - zoom).abs() < 0.0001)
    {
        return false;
    }
    s.sizing = Some((s.mode, zoom));
    let size = window_size(s.mode, zoom);
    tx.set_window_size_limits(Some(size), None);
    tx.resize_window_instant(size);
    true
}

// Handle mode changes before focused editors. Rune keeps IME composition,
// navigation, text selection and editing keys inside the actual input.
fn capture(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    match event.key {
        Key::Command(c) if c.is_ascii() && !event.mods.shift && !event.mods.alt => {
            if let Some(mode) = startup::mode_shortcut(c as u8) {
                s.set_mode(mode);
                return true;
            }
            if c == 'c'
                && !tx.text_focused()
                && s.panel == Panel::Main
                && Calculator::supports(s.mode)
            {
                tx.copy(s.calculator.display(s.mode, s.lang, s.grouping));
                return true;
            }
            return false;
        }
        Key::Escape if s.panel != Panel::Main => s.panel = Panel::Main,
        Key::Escape if s.forms.dismiss() => {}
        Key::Function(2) if s.mode == Mode::Coordinates => {
            s.panel = Panel::Main;
            s.apply(Action::CoordinateInfo);
        }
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

#[derive(Clone, Copy)]
struct Ui {
    colors: tok::Theme,
    accent: Color,
    dark: bool,
}

impl Ui {
    fn new(dark: bool) -> Self {
        Self {
            colors: tok::theme(dark),
            accent: tok::accent(0, dark),
            dark,
        }
    }

    fn button(
        self,
        key: &str,
        label: &str,
        selected: bool,
        on_press: impl Fn(&mut State) + 'static,
    ) -> El {
        let t = self.colors;
        let fill = if selected {
            self.accent.alpha(0.18)
        } else {
            t.card
        };
        el().key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .h(HEADER)
            .px(8.0)
            .center()
            .radius(RADIUS_PANEL)
            .fill(fill)
            .border(1.0, if selected { self.accent } else { t.card_border })
            .focus_ring(1.5, 1.0, self.accent)
            .hover(t.control_track)
            .press(t.control_off)
            .on_press(on_press)
            .child(text(label).font(type_::LABEL).color(t.text).truncate())
    }

    fn header(self, s: &State) -> El {
        let title = startup::mode_title(s.mode, s.lang);
        let lang = match s.lang {
            Lang::Ru => "RU",
            Lang::En => "EN",
        };
        row()
            .h(HEADER)
            .gap(GAP)
            .child(
                self.button(
                    "modes",
                    &format!("≡   {title}"),
                    s.panel == Panel::Modes,
                    |s| s.toggle(Panel::Modes),
                )
                .grow(1.0),
            )
            .child(
                self.button("language", lang, false, |s| {
                    s.lang = match s.lang {
                        Lang::Ru => Lang::En,
                        Lang::En => Lang::Ru,
                    };
                })
                .w(40.0),
            )
            .child(
                self.button("options", "•••", s.panel == Panel::Options, |s| {
                    s.toggle(Panel::Options)
                })
                .label(s.lang.text().menu_view)
                .w(40.0),
            )
    }

    fn modes(self, s: &State) -> El {
        let mut menu = col().gap(GAP_HAIRLINE);
        for (index, mode) in MODES.into_iter().enumerate() {
            let shortcut = startup::MODE_SHORTCUTS
                .iter()
                .find(|(_, candidate)| *candidate == mode)
                .expect("all modes have shortcuts")
                .0 as char;
            let name = startup::mode_title(mode, s.lang);
            let label = format!("{name}    Ctrl+{shortcut}");
            menu = menu.child(self.button(
                &format!("mode-{index}"),
                &label,
                mode == s.mode,
                move |s| s.set_mode(mode),
            ));
        }
        menu
    }

    fn options(self, s: &State) -> El {
        let t = s.lang.text();
        let mut menu = col().gap(GAP).child(
            text(t.menu_theme)
                .font(type_::TITLE)
                .color(self.colors.text),
        );
        for (id, label, theme) in [
            ("system", t.theme_system, ThemeMode::System),
            ("white", t.theme_white, ThemeMode::White),
            ("dark", t.theme_dark, ThemeMode::Dark),
        ] {
            menu = menu.child(self.button(id, label, s.theme == theme, move |s| {
                s.theme = theme;
                s.panel = Panel::Main;
            }));
        }
        menu = menu.child(self.button("grouping", t.menu_grouping, s.grouping, |s| {
            s.grouping = !s.grouping
        }));
        if matches!(
            s.mode,
            Mode::Standard | Mode::Scientific | Mode::Statistics | Mode::Programmer
        ) {
            menu = menu.child(self.button("history", t.menu_history, false, |s| {
                s.panel = Panel::History
            }));
        }
        menu
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let zoom = s.sizing.map_or(1.0, |(_, z)| z);
    cx.zoom(zoom);
    s.drawn_zoom.set(zoom);
    let ui = Ui::new(s.theme.is_dark(cx.system_dark()));
    let root = col()
        .key("calculator")
        .w_full()
        .h_full()
        .padding(MARGIN)
        .gap(MENU_GAP)
        .fill(ui.colors.bg)
        .child(ui.header(s));
    if s.panel == Panel::Main && Calculator::supports(s.mode) {
        return root
            .on_paste(|s: &mut State, value, _| s.calculator.paste(s.mode, value))
            .child(s.calculator.view(s.mode, s.lang, s.grouping, ui));
    }
    let body = match s.panel {
        Panel::Modes => ui.modes(s),
        Panel::Options => ui.options(s),
        Panel::History => s.calculator.history(s.mode, s.lang, ui),
        Panel::Main => s.forms.view(s.mode, s.lang, ui, s.grouping),
    };
    root.child(
        col()
            .key(format!("panel-{}", startup::mode_index(s.mode)))
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(body),
    )
}

fn app(state: State, size: (f32, f32)) -> App<State> {
    AppSpec {
        min_size: Some(size),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::without_init("Rustic Calc (Rune)", size, view)
    }
    .with_state(state)
    .on_key_capture(capture)
    .args([])
}

fn main() -> Result<(), String> {
    let mut options = LaunchOptions::parse(std::env::args().skip(1));
    let screenshot = options.screenshot.take();
    let scale = platform::initial_scale();
    let size = window_size(options.mode, content_scale::logical_scale(scale));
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
