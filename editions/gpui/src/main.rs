#![cfg_attr(
    all(target_os = "windows", target_arch = "x86_64", not(debug_assertions)),
    windows_subsystem = "windows"
)]

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
compile_error!("Rustic Calc GPUI is currently supported only on Windows x64.");

use std::borrow::Cow;
use std::ops::Range;
use std::time::{Duration, Instant};
use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, Application, Bounds, Context, DispatchPhase, ElementInputHandler, EntityInputHandler,
    FocusHandle, Focusable, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, TextRun, UTF16Selection, UnderlineStyle, Window, WindowAppearance,
    WindowBounds, WindowOptions, canvas, div, fill, point, prelude::*, px, rgb, size,
};
use rustic_calc_app::actions::{self, Action, KeySpec, KeyStyle};
use rustic_calc_app::coordinate_session::{
    CoordinateInputField, CoordinateSession, CoordinateTemplateSelection,
};
use rustic_calc_app::date::{
    DateError, DateField, DateMode, DateOperation, DateOutcome, DateSession,
};
use rustic_calc_app::engine::{Mode, StatsState, WorksheetKind, format_number};
use rustic_calc_app::i18n::Lang;
use rustic_calc_app::keypad::{
    ArithmeticSession, KeyInput, ProgrammerSession, action_for_char, action_for_key,
    apply_statistics,
};
use rustic_calc_app::startup::{self, LaunchOptions, ThemeMode};
use rustic_calc_app::unit_session::{ConversionResult, UnitField, UnitIndex, UnitSession};
use rustic_calc_app::units::{CategoryId, Date};
use rustic_calc_app::worksheet::{WorksheetField, WorksheetSession};
use text_input::{InputEdit, TextEditState};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

#[allow(dead_code)]
#[path = "../../../src/ui/classic.rs"]
mod classic;
#[path = "../../../src/ui/content_scale.rs"]
mod content_scale;
#[path = "../../../src/platform/updates.rs"]
mod updates;
use classic::{Command, color, metrics, palette};
use palette::Palette;
mod controls;
use controls::{classic_button, fit_font, text_width, tint};
mod editor;
use editor::{InputLayout, input_editor};
mod forms;
mod menu;
mod text_input;
mod windows_capture;

// GPUI applies the monitor scale to logical pixels. Express layout, key
// targets and text in rem so the same correction reaches all three.
const BASE_REM: f32 = 16.0;

fn dp(value: f32) -> gpui::Rems {
    gpui::rems(value / BASE_REM)
}

fn preferred_size(mode: Mode, monitor: f32) -> gpui::Size<Pixels> {
    let scale = content_scale::physical_scale(monitor);
    let (width, height) = classic::client_size(mode, scale);
    let zoom = content_scale::logical_scale(monitor);
    size(px(width * zoom), px(height * zoom))
}

// GPUI posts SetWindowPos asynchronously on Windows. Track the one size in
// flight so a user resize can take over and a reversal starts at visible bounds.
#[derive(Clone, Copy)]
struct ModeSlide {
    curve: classic::slide::WidthSlide,
    from: Mode,
    target: gpui::Size<Pixels>,
    requested: gpui::Size<Pixels>,
}

impl ModeSlide {
    fn start(
        previous: Option<Self>,
        from: Mode,
        viewport: gpui::Size<Pixels>,
        target: gpui::Size<Pixels>,
        now: Instant,
    ) -> Option<Self> {
        if let Some(slide) = previous
            && slide.target.width == target.width
        {
            // Switching between the two wide modes changes just the height.
            return Some(Self { target, ..slide });
        }
        Some(Self {
            curve: classic::slide::WidthSlide::new(
                viewport.width.into(),
                target.width.into(),
                now,
            )?,
            from,
            target,
            requested: previous.map_or(viewport, |slide| slide.requested),
        })
    }

    fn acknowledged(self, viewport: gpui::Size<Pixels>, monitor: f32) -> bool {
        ((viewport.width - self.requested.width) * monitor).abs() <= px(1.)
            && ((viewport.height - self.requested.height) * monitor).abs() <= px(1.)
    }

    fn sample(self, now: Instant) -> (gpui::Size<Pixels>, bool) {
        let (width, done) = self.curve.sample(now);
        (size(px(width), self.target.height), done)
    }

    fn frame(&mut self, window: &mut Window) -> bool {
        let (next, done) = self.sample(Instant::now());
        if next != self.requested
            && (done || self.acknowledged(window.viewport_size(), window.scale_factor()))
        {
            self.requested = next;
            window.resize(next);
        }
        // Also repaint once after the final request. Rounding can make the
        // last native resize a no-op, leaving scroll and hit areas clipped.
        window.request_animation_frame();
        done
    }
}

// A fresh window should follow the menu measured on the destination display.
// Preserve extra room added by the user when moving a resized window.
fn rescaled_client(
    mode: Mode,
    client: gpui::Size<Pixels>,
    from: f32,
    to: f32,
) -> gpui::Size<Pixels> {
    let old = preferred_size(mode, from);
    let next = preferred_size(mode, to);
    let ratio = content_scale::logical_scale(to) / content_scale::logical_scale(from);
    let axis = |actual: Pixels, initial: Pixels, target: Pixels| {
        if ((actual - initial) * from).abs() <= px(1.) {
            target
        } else {
            actual * ratio
        }
    };
    size(
        axis(client.width, old.width, next.width),
        axis(client.height, old.height, next.height),
    )
}

fn track_dpi(window: &mut Window, cx: &mut Context<GpuiCalc>) {
    let mut monitor = window.scale_factor();
    window.set_rem_size(px(BASE_REM * content_scale::logical_scale(monitor)));
    let mut client = window.viewport_size();
    cx.observe_window_bounds(window, move |view, window, cx| {
        let next = window.scale_factor();
        let resizable = !window.is_maximized() && !window.is_fullscreen();
        if next != monitor {
            client = if view.slide.take().is_some() {
                preferred_size(view.mode, next)
            } else {
                rescaled_client(view.mode, client, monitor, next)
            };
            monitor = next;
            window.set_rem_size(px(BASE_REM * content_scale::logical_scale(monitor)));
            if resizable {
                window.resize(client);
            }
            cx.notify();
        } else if !resizable {
            view.slide = None;
        } else {
            let viewport = window.viewport_size();
            if viewport.width > px(0.) && viewport.height > px(0.) && viewport != client {
                if view
                    .slide
                    .is_some_and(|s| !s.acknowledged(viewport, monitor))
                {
                    view.slide = None;
                }
                client = viewport;
            }
        }
    })
    .detach();
}

struct Selection {
    range: Range<usize>,
    reversed: bool,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            range: 0..0,
            reversed: false,
        }
    }
}

impl Selection {
    fn cursor(&self) -> usize {
        if self.reversed {
            self.range.start
        } else {
            self.range.end
        }
    }

    fn move_to(&mut self, offset: usize) {
        self.range = offset..offset;
        self.reversed = false;
    }

    fn select_to(&mut self, offset: usize) {
        if self.reversed {
            self.range.start = offset;
        } else {
            self.range.end = offset;
        }
        if self.range.end < self.range.start {
            std::mem::swap(&mut self.range.start, &mut self.range.end);
            self.reversed = !self.reversed;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputTarget {
    Date(DateField),
    Unit(UnitField),
    Worksheet(WorksheetField),
    Coordinate(CoordinateInputField),
    CoordinateDefinition,
}

struct GpuiCalc {
    mode: Mode,
    slide: Option<ModeSlide>,
    screenshot: bool,
    lang: Lang,
    theme: ThemeMode,
    grouping: bool,
    arithmetic: [ArithmeticSession; 2],
    programmer: ProgrammerSession,
    stats: StatsState,
    date: DateSession,
    units: UnitSession,
    worksheets: [WorksheetSession; 4],
    coordinates: CoordinateSession,
    memory: f64,
    focus_handle: FocusHandle,
    focused_input: Option<InputTarget>,
    selections: [Selection; 29],
    marked_ranges: [Option<Range<usize>>; 29],
    input_layout: Rc<RefCell<InputLayout>>,
    selecting_input: Option<InputTarget>,
    show_coordinate_help: bool,
    sidebar: StatsState,
    form_ui: forms::FormUi,
    menu: Option<menu::OpenMenu>,
    show_history: bool,
}

impl GpuiCalc {
    fn new(options: LaunchOptions, cx: &mut Context<Self>) -> Self {
        Self {
            mode: options.mode,
            slide: None,
            screenshot: options.screenshot.is_some(),
            lang: options.lang,
            theme: options.theme,
            grouping: classic::DEFAULT_GROUPING,
            arithmetic: [ArithmeticSession::new(false), ArithmeticSession::new(true)],
            programmer: ProgrammerSession::new(),
            stats: StatsState::new(),
            date: DateSession::new(local_today()),
            units: UnitSession::new(),
            worksheets: [
                WorksheetSession::new(WorksheetKind::Mortgage),
                WorksheetSession::new(WorksheetKind::VehicleLease),
                WorksheetSession::new(WorksheetKind::FuelMpg),
                WorksheetSession::new(WorksheetKind::FuelL100),
            ],
            coordinates: CoordinateSession::new(),
            memory: 0.0,
            focus_handle: cx.focus_handle(),
            focused_input: None,
            selections: std::array::from_fn(|_| Selection::default()),
            marked_ranges: std::array::from_fn(|_| None),
            input_layout: Rc::new(RefCell::new(InputLayout::default())),
            selecting_input: None,
            show_coordinate_help: false,
            sidebar: StatsState::new(),
            form_ui: Default::default(),
            menu: None,
            show_history: classic::DEFAULT_HISTORY,
        }
    }

    fn set_mode(&mut self, mode: Mode, window: &mut Window) {
        self.menu = None;
        self.form_ui = Default::default();
        self.show_history = classic::DEFAULT_HISTORY;
        let monitor = window.scale_factor();
        let mut target = preferred_size(mode, monitor);
        let current = preferred_size(self.mode, monitor);
        if target != current && !window.is_maximized() && !window.is_fullscreen() {
            let viewport = window.viewport_size();
            let height_only = target.width == current.width && self.slide.is_none();
            if height_only {
                target.width = viewport.width.max(target.width);
            }
            self.slide = if !self.screenshot && !height_only && classic::animations_enabled() {
                ModeSlide::start(self.slide, self.mode, viewport, target, Instant::now())
            } else {
                None
            };
            if self.slide.is_none() {
                window.resize(target);
            }
        }
        if let Some(target) = self.focused_input {
            self.marked_ranges[input_index(target)] = None;
        }
        self.mode = mode;
        self.focused_input = None;
        self.selecting_input = None;
        self.show_coordinate_help = false;
    }

    fn toggle_coordinate_help(&mut self) {
        self.form_ui = Default::default();
        self.show_coordinate_help = !self.show_coordinate_help;
        self.selecting_input = None;
        if self.show_coordinate_help {
            if let Some(target) = self.focused_input {
                self.marked_ranges[input_index(target)] = None;
            }
            self.focused_input = None;
        } else if self.mode == Mode::Coordinates {
            let target = InputTarget::Coordinate(CoordinateInputField::Latitude);
            let cursor = self.input_text(target).map(|text| text.len()).unwrap_or(0);
            self.focused_input = Some(target);
            self.selections[input_index(target)].move_to(cursor);
        }
    }

    fn active_worksheet(&self) -> Option<&WorksheetSession> {
        let index = worksheet_index(self.mode)?;
        self.worksheets.get(index)
    }

    fn active_worksheet_mut(&mut self) -> Option<&mut WorksheetSession> {
        let index = worksheet_index(self.mode)?;
        self.worksheets.get_mut(index)
    }

    fn input_text(&self, target: InputTarget) -> Option<Cow<'_, str>> {
        match target {
            InputTarget::Date(field) => Some(Cow::Borrowed(self.date.text(field))),
            InputTarget::Unit(field @ (UnitField::Value | UnitField::ConvertedValue))
                if field != self.units.input_field() =>
            {
                Some(Cow::Owned(self.units.conversion_text(field, self.grouping)))
            }
            InputTarget::Unit(field) => Some(Cow::Borrowed(self.units.text(field))),
            InputTarget::Worksheet(field) => self
                .active_worksheet()
                .and_then(|session| session.text(field))
                .map(Cow::Borrowed),
            InputTarget::Coordinate(field) => Some(Cow::Borrowed(self.coordinates.text(field))),
            InputTarget::CoordinateDefinition => Some(Cow::Borrowed(self.coordinates.definition())),
        }
    }

    fn set_input_text(&mut self, target: InputTarget, value: String) {
        match target {
            InputTarget::Date(field) => self.date.set_text(field, value),
            InputTarget::Unit(field) => {
                self.units.set_text(field, value);
                let other = match field {
                    UnitField::Value => Some(UnitField::ConvertedValue),
                    UnitField::ConvertedValue => Some(UnitField::Value),
                    _ => None,
                };
                if let Some(other) = other {
                    let index = input_index(InputTarget::Unit(other));
                    self.selections[index] = Selection::default();
                    self.marked_ranges[index] = None;
                }
            }
            InputTarget::Worksheet(field) => {
                if let Some(session) = self.active_worksheet_mut() {
                    session.set_text(field, value);
                }
            }
            InputTarget::Coordinate(field) => self.coordinates.set_text(field, value),
            InputTarget::CoordinateDefinition => self.coordinates.set_definition(value),
        }
    }

    fn input_edit_state(&self, target: InputTarget) -> TextEditState {
        let index = input_index(target);
        let selection = &self.selections[index];
        TextEditState::new(
            self.input_text(target).unwrap_or_default().into_owned(),
            selection.range.clone(),
            selection.reversed,
            self.marked_ranges[index].clone(),
        )
    }

    fn apply_input_edit(&mut self, edit: InputEdit, cx: &mut Context<Self>) {
        let Some(target) = self.focused_input else {
            return;
        };
        let index = input_index(target);
        let mut state = self.input_edit_state(target);
        let unmarking = matches!(&edit, InputEdit::Unmark);
        state.apply(edit);
        if !unmarking {
            self.set_input_text(target, state.text);
        }
        self.selections[index] = Selection {
            range: state.selection,
            reversed: state.reversed,
        };
        self.marked_ranges[index] = state.marked_range;
        cx.notify();
    }

    fn input_byte_index_for_point(
        &self,
        target: InputTarget,
        point: Point<Pixels>,
    ) -> Option<usize> {
        let text = self.input_text(target)?;
        let layout = self.input_layout.borrow();
        let byte = layout.lines[input_index(target)].as_ref()?.index_at(point);
        Some(text_input::clamp_utf8_offset(&text, byte, false))
    }

    fn visible_inputs(&self) -> Vec<InputTarget> {
        if self.show_coordinate_help {
            return Vec::new();
        }
        match self.mode {
            Mode::DateCalculation => {
                let mut fields = vec![InputTarget::Date(DateField::From)];
                match self.date.mode() {
                    DateMode::Difference => fields.push(InputTarget::Date(DateField::To)),
                    DateMode::Shift => fields.extend([
                        InputTarget::Date(DateField::Years),
                        InputTarget::Date(DateField::Months),
                        InputTarget::Date(DateField::Days),
                    ]),
                }
                fields
            }
            Mode::UnitConversion => {
                let mut fields = vec![
                    InputTarget::Unit(UnitField::Value),
                    InputTarget::Unit(UnitField::ConvertedValue),
                ];
                if self.units.category_id() == CategoryId::DcsSignals {
                    fields.extend([
                        InputTarget::Unit(UnitField::LoopVoltage),
                        InputTarget::Unit(UnitField::LoopCurrentMa),
                    ]);
                }
                fields
            }
            Mode::Worksheet(_) => self
                .active_worksheet()
                .map(|session| {
                    session
                        .fields()
                        .iter()
                        .copied()
                        .filter(|field| *field != session.target())
                        .map(InputTarget::Worksheet)
                        .collect()
                })
                .unwrap_or_default(),
            Mode::Coordinates => vec![
                InputTarget::Coordinate(CoordinateInputField::Latitude),
                InputTarget::Coordinate(CoordinateInputField::Longitude),
                InputTarget::Coordinate(CoordinateInputField::Height),
                InputTarget::CoordinateDefinition,
            ],
            _ => Vec::new(),
        }
    }

    fn focus_next_input(&mut self, backwards: bool) {
        let inputs = self.visible_inputs();
        if inputs.is_empty() {
            return;
        }
        if let Some(target) = self.focused_input {
            self.marked_ranges[input_index(target)] = None;
        }
        let current = self
            .focused_input
            .and_then(|target| inputs.iter().position(|candidate| *candidate == target));
        let next = match (current, backwards) {
            (Some(0), true) => inputs.len() - 1,
            (Some(index), true) => index - 1,
            (Some(index), false) => (index + 1) % inputs.len(),
            (None, true) => inputs.len() - 1,
            (None, false) => 0,
        };
        let target = inputs[next];
        self.focused_input = Some(target);
        let cursor = self.input_text(target).map(|text| text.len()).unwrap_or(0);
        self.selections[input_index(target)].move_to(cursor);
    }

    fn clear_hidden_focus(&mut self) {
        if let Some(target) = self.focused_input {
            if !self.visible_inputs().contains(&target) {
                self.marked_ranges[input_index(target)] = None;
                self.focused_input = None;
            }
        }
    }

    fn apply(&mut self, action: Action) {
        match self.mode {
            Mode::Standard | Mode::Scientific => {
                let index = arithmetic_index(self.mode).expect("arithmetic mode has a session");
                self.arithmetic[index].apply(action, self.lang, &mut self.memory);
            }
            Mode::Programmer => self.programmer.apply(action, &mut self.memory),
            Mode::Statistics => {
                let current = self.stats.current_value();
                apply_statistics(
                    action,
                    self.lang,
                    &mut self.stats,
                    &mut self.memory,
                    current,
                );
            }
            Mode::DateCalculation if matches!(action, Action::Calculate) => self.date.calculate(),
            Mode::Worksheet(_) if matches!(action, Action::Calculate) => {
                if let Some(session) = self.active_worksheet_mut() {
                    let _ = session.calculate();
                }
            }
            Mode::Coordinates if matches!(action, Action::Calculate) => {
                let _ = self.coordinates.calculate();
            }
            mode if classic::has_sidebar(mode) => {
                let current = self.sidebar.current_value();
                apply_statistics(
                    action,
                    self.lang,
                    &mut self.sidebar,
                    &mut self.memory,
                    current,
                );
            }
            _ => {}
        }
    }

    fn result_text(&self) -> String {
        match self.mode {
            Mode::Standard | Mode::Scientific => {
                let index = arithmetic_index(self.mode).expect("arithmetic mode has a session");
                self.arithmetic[index].display(self.lang, self.grouping)
            }
            Mode::Programmer => self.programmer.display(self.lang),
            Mode::Statistics => {
                rustic_calc_app::i18n::runtime_error(self.lang, &self.stats.display())
            }
            Mode::DateCalculation => self.date_result_text(),
            Mode::UnitConversion => match self.units.conversion_result() {
                ConversionResult::Value(value) if value.is_finite() => {
                    format_number(value, self.grouping)
                }
                _ => String::new(),
            },
            Mode::Worksheet(_) => self
                .active_worksheet()
                .and_then(|session| session.formatted_result(self.grouping))
                .unwrap_or_default(),
            Mode::Coordinates => classic::coordinate_text::copy(&self.coordinates, self.lang),
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if self.handle_menu_key(key, window, cx) || self.handle_form_key(&key.key, cx) {
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if key.modifiers.control {
            if key.key.eq_ignore_ascii_case("q") {
                cx.quit();
                return;
            }
            if let Some(mode) = mode_for_keystroke(&key.key) {
                self.set_mode(mode, window);
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if key.key.eq_ignore_ascii_case("a") && self.focused_input.is_some() {
                if let Some(target) = self.focused_input {
                    let len = self.input_text(target).map(|text| text.len()).unwrap_or(0);
                    self.selections[input_index(target)] = Selection {
                        range: 0..len,
                        reversed: false,
                    };
                    cx.notify();
                    cx.stop_propagation();
                }
                return;
            }
            let command = match key.key.as_str() {
                "c" | "C" => Some(Command::Copy),
                "v" | "V" => Some(Command::Paste),
                "h" | "H" => Some(Command::History),
                _ => None,
            };
            if let Some(command) = command {
                self.dispatch_command(command, window, cx);
                cx.stop_propagation();
                return;
            }
            if key.key.eq_ignore_ascii_case("x") && self.focused_input.is_some() {
                self.copy_input_selection(cx);
                self.replace_input_selection("");
                cx.notify();
                cx.stop_propagation();
                return;
            }
        }

        if self.mode == Mode::Coordinates && self.show_coordinate_help {
            if !key.modifiers.control
                && !key.modifiers.alt
                && matches!(key.key.as_str(), "escape" | "f2")
            {
                self.toggle_coordinate_help();
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        if self.mode == Mode::Coordinates
            && !key.modifiers.control
            && !key.modifiers.alt
            && key.key == "f2"
        {
            self.toggle_coordinate_help();
            cx.notify();
            cx.stop_propagation();
            return;
        }

        if key.key == "tab" && !self.visible_inputs().is_empty() {
            self.focus_next_input(key.modifiers.shift);
            cx.notify();
            cx.stop_propagation();
            return;
        }

        if key.key == "enter"
            && matches!(
                self.mode,
                Mode::DateCalculation | Mode::Worksheet(_) | Mode::Coordinates
            )
        {
            self.apply(Action::Calculate);
            cx.notify();
            cx.stop_propagation();
            return;
        }

        if self.focused_input.is_some() {
            if self.handle_input_key(key, cx) {
                cx.stop_propagation();
                return;
            }
        }

        let action = match key.key.as_str() {
            "enter" => action_for_key(self.mode, KeyInput::Enter),
            "backspace" => action_for_key(self.mode, KeyInput::Backspace),
            "escape" => action_for_key(self.mode, KeyInput::Escape),
            "delete" => action_for_key(self.mode, KeyInput::Delete),
            _ => key
                .key_char
                .as_deref()
                .and_then(|text| text.chars().next())
                .and_then(|ch| action_for_char(self.mode, ch)),
        };
        if let Some(action) = action {
            self.apply(action);
            cx.notify();
            cx.stop_propagation();
        }
    }

    fn handle_input_key(&mut self, key: &gpui::Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(target) = self.focused_input else {
            return false;
        };
        let index = input_index(target);
        let text = self.input_text(target).unwrap_or_default().into_owned();
        let selection = &mut self.selections[index];
        let cursor = text_input::clamp_utf8_offset(&text, selection.cursor(), false);
        let shift = key.modifiers.shift;
        let destination = match key.key.as_str() {
            "left" if !shift && !selection.range.is_empty() => Some(selection.range.start),
            "right" if !shift && !selection.range.is_empty() => Some(selection.range.end),
            "left" => Some(previous_boundary(&text, cursor)),
            "right" => Some(next_boundary(&text, cursor)),
            "home" => Some(0),
            "end" => Some(text.len()),
            "up" | "down" if target == InputTarget::CoordinateDefinition => {
                self.input_layout.borrow().lines[index]
                    .as_ref()
                    .map(|line| line.vertical_index(cursor, key.key == "down"))
            }
            _ => None,
        };
        if let Some(position) = destination {
            let next = text_input::clamp_utf8_offset(&text, position, false);
            if shift {
                selection.select_to(next);
            } else {
                selection.move_to(next);
            }
            cx.notify();
            return true;
        }

        match key.key.as_str() {
            "backspace" => {
                if selection.range.is_empty() && cursor > 0 {
                    selection.range = previous_boundary(&text, cursor)..cursor;
                }
                self.replace_input_selection("");
            }
            "delete" => {
                if selection.range.is_empty() && cursor < text.len() {
                    selection.range = cursor..next_boundary(&text, cursor);
                }
                self.replace_input_selection("");
            }
            _ => {
                if let Some(insert) = key
                    .key_char
                    .as_deref()
                    .filter(|_| !key.modifiers.control && !key.modifiers.alt)
                {
                    self.replace_input_selection(insert);
                } else {
                    return false;
                }
            }
        }
        cx.notify();
        true
    }

    fn replace_input_selection(&mut self, insert: &str) {
        let Some(target) = self.focused_input else {
            return;
        };
        let index = input_index(target);
        let text = self.input_text(target).unwrap_or_default().into_owned();
        let (start, end) = {
            let selection = &self.selections[index];
            (
                text_input::clamp_utf8_offset(&text, selection.range.start, false),
                text_input::clamp_utf8_offset(&text, selection.range.end, true),
            )
        };
        let mut updated = String::with_capacity(text.len() + insert.len());
        updated.push_str(&text[..start]);
        updated.push_str(insert);
        updated.push_str(&text[end..]);
        let cursor = start + insert.len();
        if updated != text {
            self.set_input_text(target, updated);
        }
        self.selections[index].move_to(cursor);
        self.marked_ranges[index] = None;
    }

    fn copy_input_selection(&self, cx: &mut Context<Self>) {
        let Some(target) = self.focused_input else {
            return;
        };
        let Some(text) = self.input_text(target) else {
            return;
        };
        let range = &self.selections[input_index(target)].range;
        if let Some(selected) = text.get(range.clone()).filter(|s| !s.is_empty()) {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(selected.to_owned()));
        }
    }

    fn on_input_click(
        &mut self,
        target: InputTarget,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(previous) = self.focused_input
            && previous != target
        {
            self.marked_ranges[input_index(previous)] = None;
        }
        self.focused_input = Some(target);
        let index = input_index(target);
        let cursor = self
            .input_byte_index_for_point(target, event.position)
            .unwrap_or_else(|| self.input_text(target).map(|text| text.len()).unwrap_or(0));
        self.marked_ranges[index] = None;
        if event.modifiers.shift {
            self.selections[index].select_to(cursor);
        } else {
            self.selections[index].move_to(cursor);
        }
        self.selecting_input = Some(target);
        window.focus(&self.focus_handle);
        cx.notify();
    }

    fn stop_input_selection(&mut self, target: InputTarget, cx: &mut Context<Self>) {
        if self.selecting_input == Some(target) {
            self.selecting_input = None;
            cx.notify();
        }
    }

    fn render_input(
        &self,
        target: InputTarget,
        label: impl Into<gpui::SharedString>,
        p: &'static Palette,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let index = input_index(target);
        // Render already holds this entity mutably. Capture the required state
        // directly; input_editor must not read GpuiCalc back through the entity.
        let view = cx.entity();
        let on_mouse_down = cx.listener(
            move |this: &mut GpuiCalc,
                  event: &MouseDownEvent,
                  window: &mut Window,
                  cx: &mut Context<GpuiCalc>| {
                this.on_input_click(target, event, window, cx);
            },
        );
        let on_mouse_up = cx.listener(
            move |this: &mut GpuiCalc,
                  _: &MouseUpEvent,
                  _: &mut Window,
                  cx: &mut Context<GpuiCalc>| {
                this.stop_input_selection(target, cx);
            },
        );
        let on_mouse_up_out = cx.listener(
            move |this: &mut GpuiCalc,
                  _: &MouseUpEvent,
                  _: &mut Window,
                  cx: &mut Context<GpuiCalc>| {
                this.stop_input_selection(target, cx);
            },
        );
        input_editor(
            view,
            target,
            label.into(),
            &self.input_text(target).unwrap_or_default(),
            &self.selections[index],
            self.marked_ranges[index].clone(),
            self.focused_input == Some(target),
            self.focus_handle.clone(),
            self.selecting_input == Some(target),
            self.input_layout.clone(),
            p,
            on_mouse_down,
            on_mouse_up,
            on_mouse_up_out,
        )
    }
}

impl EntityInputHandler for GpuiCalc {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let text = self.input_text(self.focused_input?)?;
        let range = text_input::utf16_range_to_utf8(&text, range_utf16);
        *adjusted_range = Some(text_input::utf8_range_to_utf16(&text, range.clone()));
        text.get(range).map(str::to_owned)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let target = self.focused_input?;
        let selection = &self.selections[input_index(target)];
        let text = self.input_text(target)?;
        Some(UTF16Selection {
            range: text_input::utf8_range_to_utf16(&text, selection.range.clone()),
            reversed: selection.reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let target = self.focused_input?;
        let text = self.input_text(target)?;
        self.marked_ranges[input_index(target)]
            .as_ref()
            .map(|range| text_input::utf8_range_to_utf16(&text, range.clone()))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.apply_input_edit(InputEdit::Unmark, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_input_edit(
            InputEdit::Commit {
                range_utf16,
                text: text.to_owned(),
            },
            cx,
        );
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_input_edit(
            InputEdit::Mark {
                replacement_range_utf16: range_utf16,
                text: new_text.to_owned(),
                selected_range_utf16: new_selected_range,
            },
            cx,
        );
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let target = self.focused_input?;
        let text = self.input_text(target)?;
        let range = text_input::utf16_range_to_utf8(&text, range_utf16);
        let layout = self.input_layout.borrow();
        let line = layout.lines[input_index(target)].as_ref()?;
        Some(line.range_bounds(range, element_bounds))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let target = self.focused_input?;
        let text = self.input_text(target)?;
        let byte_index = self.input_byte_index_for_point(target, point)?;
        Some(text_input::utf8_range_to_utf16(&text, byte_index..byte_index).start)
    }
}

impl Focusable for GpuiCalc {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn system_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

// GPUI applies the OS preference to the frame after its appearance callback.
// Use the following frame for the user's explicit White/Dark override.
fn sync_titlebar(theme: ThemeMode, window: &mut Window) {
    window.on_next_frame(move |window, _| {
        let dark = theme.is_dark(system_dark(window));
        windows_capture::set_titlebar_theme(Lang::default().text().app_title, dark);
    });
}

impl Render for GpuiCalc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let finished = self.slide.as_mut().is_some_and(|s| s.frame(window));
        let p = palette::resolve(self.theme, system_dark(window));
        let scale = content_scale::physical_scale(window.scale_factor());
        let menu_h = classic::menu_height(scale);
        let (w, h) = classic::client_size(self.mode, scale);
        let viewport = window.viewport_size();
        let unit = dp(1.).to_pixels(window.rem_size());
        let sliding_keys = self.slide.is_some()
            && matches!(
                self.mode,
                Mode::Standard | Mode::Scientific | Mode::Programmer
            );
        let min_width = if sliding_keys {
            metrics::KEYPAD_W + 2. * metrics::MARGIN
        } else {
            w - 1.
        };
        let width = (viewport.width / unit).max(min_width) - 2. * metrics::MARGIN;
        let body = match self.mode {
            Mode::DateCalculation => self.render_date(p, window, cx),
            Mode::UnitConversion => self.render_unit(p, window, cx),
            Mode::Worksheet(_) => self.render_worksheet(p, window, cx),
            Mode::Coordinates => self.render_coordinates(p, cx),
            Mode::Statistics => self
                .render_sidebar(&self.stats, true, p, window, cx)
                .into_any(),
            _ => self.render_calculator(width, p, window, cx).into_any(),
        };
        let content = div()
            .size_full()
            .min_w(dp(min_width))
            .when(self.slide.is_some() && !sliding_keys, |s| s.w(dp(w)))
            .min_h(dp(h - menu_h - 1.))
            .p(dp(metrics::MARGIN))
            .flex()
            .justify_center()
            .gap(dp(metrics::MARGIN))
            .when(classic::has_sidebar(self.mode), |item| {
                item.child(self.render_sidebar(&self.sidebar, false, p, window, cx))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .justify_center()
                    .child(body),
            );

        let mut root = div()
            .size_full()
            .font_family(metrics::FONT_FAMILY)
            .text_size(dp(metrics::FONT_BODY as f32))
            .text_color(tint(p.text))
            .flex()
            .flex_col()
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(tint(p.bg_top), 0.),
                gpui::linear_color_stop(tint(p.bg_bottom), 1.),
            ))
            .track_focus(&self.focus_handle(cx))
            .on_key_down(cx.listener(Self::on_key_down))
            .child(self.menu_bar(menu_h, p, window, cx))
            .child(
                div()
                    .id("calculator-content-scroll")
                    .flex_1()
                    .min_h_0()
                    .when(self.slide.is_some(), |s| s.overflow_hidden())
                    .when(self.slide.is_none(), |s| s.overflow_scroll())
                    .child(content),
            );
        if self.history_visible() {
            root = root.child(self.history_overlay(menu_h, p, cx));
        }
        if let Some(menu) = self.menu {
            root = root.child(self.menu_overlay(menu, menu_h, p, window, cx));
        }
        if finished {
            self.slide = None;
        }
        root
    }
}

fn worksheet_index(mode: Mode) -> Option<usize> {
    match mode {
        Mode::Worksheet(WorksheetKind::Mortgage) => Some(0),
        Mode::Worksheet(WorksheetKind::VehicleLease) => Some(1),
        Mode::Worksheet(WorksheetKind::FuelMpg) => Some(2),
        Mode::Worksheet(WorksheetKind::FuelL100) => Some(3),
        _ => None,
    }
}

fn arithmetic_index(mode: Mode) -> Option<usize> {
    match mode {
        Mode::Standard => Some(0),
        Mode::Scientific => Some(1),
        _ => None,
    }
}

fn mode_shortcut_key(key: &str) -> Option<u8> {
    let bytes = key.as_bytes();
    match bytes {
        [key] if key.is_ascii_alphanumeric() => Some(*key),
        _ => None,
    }
}

fn mode_for_keystroke(key: &str) -> Option<Mode> {
    mode_shortcut_key(key).and_then(startup::mode_shortcut)
}

fn coordinate_help_text(lang: Lang) -> String {
    classic::coordinate_text::help(lang)
}

fn input_index(target: InputTarget) -> usize {
    match target {
        InputTarget::Date(DateField::From) => 0,
        InputTarget::Date(DateField::To) => 1,
        InputTarget::Date(DateField::Years) => 2,
        InputTarget::Date(DateField::Months) => 3,
        InputTarget::Date(DateField::Days) => 4,
        InputTarget::Unit(UnitField::Value) => 5,
        InputTarget::Unit(UnitField::LoopVoltage) => 6,
        InputTarget::Unit(UnitField::LoopCurrentMa) => 7,
        InputTarget::Worksheet(WorksheetField::PurchasePrice) => 8,
        InputTarget::Worksheet(WorksheetField::DownPayment) => 9,
        InputTarget::Worksheet(WorksheetField::TermYears) => 10,
        InputTarget::Worksheet(WorksheetField::InterestRate) => 11,
        InputTarget::Worksheet(WorksheetField::MonthlyPayment) => 12,
        InputTarget::Worksheet(WorksheetField::LeaseValue) => 13,
        InputTarget::Worksheet(WorksheetField::LeasePeriod) => 14,
        InputTarget::Worksheet(WorksheetField::PaymentsPerYear) => 15,
        InputTarget::Worksheet(WorksheetField::ResidualValue) => 16,
        InputTarget::Worksheet(WorksheetField::PeriodicPayment) => 17,
        InputTarget::Worksheet(WorksheetField::DistanceMiles) => 18,
        InputTarget::Worksheet(WorksheetField::FuelGallons) => 19,
        InputTarget::Worksheet(WorksheetField::FuelEconomyMpg) => 20,
        InputTarget::Worksheet(WorksheetField::DistanceKilometers) => 21,
        InputTarget::Worksheet(WorksheetField::FuelLiters) => 22,
        InputTarget::Worksheet(WorksheetField::FuelEconomyL100Km) => 23,
        InputTarget::Coordinate(CoordinateInputField::Latitude) => 24,
        InputTarget::Coordinate(CoordinateInputField::Longitude) => 25,
        InputTarget::Coordinate(CoordinateInputField::Height) => 26,
        InputTarget::CoordinateDefinition => 27,
        InputTarget::Unit(UnitField::ConvertedValue) => 28,
    }
}

fn previous_boundary(text: &str, index: usize) -> usize {
    text.char_indices()
        .map(|(at, _)| at)
        .take_while(|&at| at < index)
        .last()
        .unwrap_or(0)
}

fn next_boundary(text: &str, index: usize) -> usize {
    text.char_indices()
        .map(|(at, ch)| at + ch.len_utf8())
        .find(|&at| at > index)
        .unwrap_or(text.len())
}

fn local_today() -> Date {
    let mut local_time: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut local_time) };
    Date::new(
        i32::from(local_time.wYear),
        u32::from(local_time.wMonth),
        u32::from(local_time.wDay),
    )
    .expect("Windows returned an invalid local calendar date")
}

fn main() {
    let options = LaunchOptions::parse(std::env::args().skip(1));
    let screenshot_path = options.screenshot.clone();
    let app = Application::new();
    app.run(move |cx: &mut App| {
        // SAFETY: this parameterless query is for initial placement on the
        // primary display. Once opened GPUI supplies per-window DPI.
        let monitor = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() } as f32 / 96.0;
        let bounds = Bounds::centered(None, preferred_size(options.mode, monitor), cx);
        let capture_path = screenshot_path.clone();
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |window, cx| {
                    cx.new(|cx| {
                        // GPUI draws once before open_window returns.
                        track_dpi(window, cx);
                        cx.observe_window_appearance(window, |view, window, cx| {
                            sync_titlebar(view.theme, window);
                            cx.notify();
                        })
                        .detach();
                        cx.observe_window_activation(window, |view, window, cx| {
                            if !window.is_window_active() {
                                view.menu = None;
                                view.form_ui = Default::default();
                                view.selecting_input = None;
                                cx.notify();
                            }
                        })
                        .detach();
                        GpuiCalc::new(options, cx)
                    })
                },
            )
            .expect("open GPUI window");
        handle
            .update(cx, move |view, window, cx| {
                window.focus(&view.focus_handle(cx));
                window.set_window_title(Lang::default().text().app_title);
                sync_titlebar(view.theme, window);
                if let Some(path) = capture_path {
                    let error_path = path.clone();
                    window.on_next_frame(move |_, _| {
                        let spawn_result = std::thread::Builder::new()
                            .name("gpui-screenshot".to_owned())
                            .spawn(move || {
                                // Allow the first frame to reach the desktop before
                                // attempting a best-effort native-window capture.
                                std::thread::sleep(Duration::from_millis(300));
                                finish_screenshot(path);
                            });
                        if let Err(error) = spawn_result {
                            finish_screenshot_error(&error_path, &error.to_string());
                        }
                    });
                }
            })
            .expect("initialize GPUI window");
        cx.activate(true);
    });
}

fn finish_screenshot(path: String) -> ! {
    let mut last_error = String::from("no capture attempt completed");
    for attempt in 0..12 {
        match windows_capture::capture_current_process_window_png(
            &path,
            Lang::default().text().app_title,
        ) {
            Ok(()) => {
                let _ = std::fs::remove_file(screenshot_error_path(&path));
                std::process::exit(0);
            }
            Err(error) => {
                last_error = error;
                if attempt < 11 {
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        }
    }
    finish_screenshot_error(&path, &last_error)
}

fn screenshot_error_path(path: &str) -> std::path::PathBuf {
    let mut error_path = std::ffi::OsString::from(path);
    error_path.push(".error");
    error_path.into()
}

fn finish_screenshot_error(path: &str, error: &str) -> ! {
    let sidecar = screenshot_error_path(path);
    let details = format!(
        "GPUI CLI screenshot failed. Native window capture is best-effort and can \
         depend on compositor, visibility, and occlusion.\n\n{error}\n"
    );
    if let Err(sidecar_error) = std::fs::write(&sidecar, details) {
        eprintln!(
            "GPUI CLI screenshot failed: {error}; could not write {}: {sidecar_error}",
            sidecar.display()
        );
    }
    std::process::exit(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_slide_keeps_its_deadline_on_a_height_change_and_reverses_at_visible_width() {
        let start = Instant::now();
        let middle = start + classic::slide::DURATION / 2;
        let end = start + classic::slide::DURATION;
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let monitor = dpi as f32 / 96.;
            let compact = preferred_size(Mode::Standard, monitor);
            let scientific = preferred_size(Mode::Scientific, monitor);
            let programmer = preferred_size(Mode::Programmer, monitor);
            assert_eq!(scientific.width, programmer.width);
            assert!(
                ModeSlide::start(None, Mode::Scientific, scientific, programmer, start).is_none()
            );
            let open = ModeSlide::start(None, Mode::Standard, compact, scientific, start).unwrap();
            let (visible, _) = open.sample(middle);
            assert!(compact.width < visible.width && visible.width < scientific.width);
            let switch =
                ModeSlide::start(Some(open), Mode::Scientific, visible, programmer, middle)
                    .unwrap();
            assert_eq!(
                switch.sample(middle),
                (size(visible.width, programmer.height), false)
            );
            assert_eq!(switch.sample(end), (programmer, true));

            let back =
                ModeSlide::start(Some(switch), Mode::Programmer, visible, compact, middle).unwrap();
            assert_eq!(back.sample(middle), (visible, false));
            assert_eq!(
                back.sample(middle + classic::slide::DURATION),
                (compact, true)
            );
            let rounded = size(compact.width + px(0.5 / monitor), compact.height);
            assert!(open.acknowledged(rounded, monitor));
            assert!(!open.acknowledged(size(compact.width, compact.height + px(8.)), monitor));
        }
    }

    #[test]
    fn content_and_window_use_one_dpi_correction_in_every_mode() {
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let monitor = dpi as f32 / 96.0;
            let scale = content_scale::physical_scale(monitor);
            let rem = px(BASE_REM * content_scale::logical_scale(monitor));
            for mode in startup::MODES {
                let (w, h) = classic::client_size(mode, scale);
                let actual = preferred_size(mode, monitor);
                assert_eq!(actual.width, dp(w).to_pixels(rem));
                assert_eq!(actual.height, dp(h).to_pixels(rem));
                assert!(((actual.width * monitor) / px(1.) - w * scale).abs() < 0.001);
                assert!(((actual.height * monitor) / px(1.) - h * scale).abs() < 0.001);
            }
            if dpi == 144 {
                assert_eq!(
                    (dp(metrics::KEYPAD_W).to_pixels(rem) * monitor).round(),
                    px(329.)
                );
                assert_eq!(
                    (dp(metrics::COMPACT_CONTENT_H).to_pixels(rem) * monitor).round(),
                    px(442.)
                );
            }
        }
    }

    #[test]
    fn dpi_migration_remeasures_compact_windows_and_preserves_manual_sizes() {
        for mode in startup::MODES {
            let initial = preferred_size(mode, 1.0);
            let scaled = rescaled_client(mode, initial, 1.0, 1.5);
            assert_eq!(scaled, preferred_size(mode, 1.5));
            assert_eq!(rescaled_client(mode, scaled, 1.5, 1.0), initial);
            let wider = size(initial.width + px(30.), initial.height);
            let resized = rescaled_client(mode, wider, 1., 1.5);
            assert_eq!(
                resized.width,
                wider.width * content_scale::logical_scale(1.5)
            );
            assert_eq!(resized.height, scaled.height);
        }
    }

    #[test]
    fn editor_slots_are_unique_and_cover_the_fixed_selection_store() {
        let targets = [
            InputTarget::Date(DateField::From),
            InputTarget::Date(DateField::To),
            InputTarget::Date(DateField::Years),
            InputTarget::Date(DateField::Months),
            InputTarget::Date(DateField::Days),
            InputTarget::Unit(UnitField::Value),
            InputTarget::Unit(UnitField::LoopVoltage),
            InputTarget::Unit(UnitField::LoopCurrentMa),
            InputTarget::Worksheet(WorksheetField::PurchasePrice),
            InputTarget::Worksheet(WorksheetField::DownPayment),
            InputTarget::Worksheet(WorksheetField::TermYears),
            InputTarget::Worksheet(WorksheetField::InterestRate),
            InputTarget::Worksheet(WorksheetField::MonthlyPayment),
            InputTarget::Worksheet(WorksheetField::LeaseValue),
            InputTarget::Worksheet(WorksheetField::LeasePeriod),
            InputTarget::Worksheet(WorksheetField::PaymentsPerYear),
            InputTarget::Worksheet(WorksheetField::ResidualValue),
            InputTarget::Worksheet(WorksheetField::PeriodicPayment),
            InputTarget::Worksheet(WorksheetField::DistanceMiles),
            InputTarget::Worksheet(WorksheetField::FuelGallons),
            InputTarget::Worksheet(WorksheetField::FuelEconomyMpg),
            InputTarget::Worksheet(WorksheetField::DistanceKilometers),
            InputTarget::Worksheet(WorksheetField::FuelLiters),
            InputTarget::Worksheet(WorksheetField::FuelEconomyL100Km),
            InputTarget::Coordinate(CoordinateInputField::Latitude),
            InputTarget::Coordinate(CoordinateInputField::Longitude),
            InputTarget::Coordinate(CoordinateInputField::Height),
            InputTarget::CoordinateDefinition,
            InputTarget::Unit(UnitField::ConvertedValue),
        ];
        let indexes = targets.map(input_index);
        assert_eq!(indexes, std::array::from_fn(|index| index));
    }

    #[test]
    fn editor_selection_tracks_cursor_direction_and_utf8_boundaries() {
        let mut selection = Selection::default();
        selection.move_to(3);
        selection.select_to(1);
        assert_eq!(selection.range, 1..3);
        assert!(selection.reversed);
        assert_eq!(selection.cursor(), 1);

        let text = "aяb";
        assert_eq!(previous_boundary(text, text.len()), 3);
        assert_eq!(next_boundary(text, 1), 3);
    }

    #[test]
    fn mode_chords_accept_only_single_ascii_letters_or_digits() {
        assert_eq!(mode_for_keystroke("g"), Some(Mode::Coordinates));
        assert_eq!(mode_for_keystroke("U"), Some(Mode::UnitConversion));
        assert_eq!(
            mode_for_keystroke("7"),
            Some(Mode::Worksheet(WorksheetKind::Mortgage))
        );
        assert_eq!(mode_for_keystroke("up"), None);
        assert_eq!(mode_for_keystroke("Up"), None);
        assert_eq!(mode_for_keystroke("g1"), None);
        assert_eq!(mode_for_keystroke("!"), None);
        assert_eq!(mode_for_keystroke("é"), None);
    }

    #[test]
    fn coordinate_help_is_localized_and_includes_the_complete_embedded_license() {
        let license = rustic_calc_app::coordinates::catalogue::LICENSE;
        for (lang, heading) in [(Lang::Ru, "WGS84 → МСК"), (Lang::En, "WGS84 → MSK")] {
            let help = coordinate_help_text(lang);
            assert!(help.starts_with(heading));
            assert!(help.contains(rustic_calc_app::coordinates::catalogue::SOURCE));
            assert!(help.contains(rustic_calc_app::coordinates::catalogue::REVISION));
            assert!(
                help.ends_with(license),
                "the scrollable help must contain the full license"
            );
        }
    }

    #[test]
    fn standard_and_scientific_sessions_remain_independent_across_switches() {
        let mut sessions = [ArithmeticSession::new(false), ArithmeticSession::new(true)];
        let mut memory = 0.0;

        let standard = arithmetic_index(Mode::Standard).unwrap();
        let scientific = arithmetic_index(Mode::Scientific).unwrap();
        sessions[standard].apply(Action::Digit('7'), Lang::En, &mut memory);
        sessions[scientific].apply(Action::Digit('3'), Lang::En, &mut memory);
        sessions[scientific].apply(Action::Inv, Lang::En, &mut memory);
        sessions[standard].apply(Action::Digit('8'), Lang::En, &mut memory);

        assert_eq!(sessions[standard].engine.current_value(), 78.0);
        assert_eq!(sessions[scientific].engine.current_value(), 3.0);
        assert!(!sessions[standard].inv);
        assert!(sessions[scientific].inv);
    }
}
