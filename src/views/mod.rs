mod common;
mod coordinates;
mod date;
mod programmer;
mod scientific;
mod standard;
mod statistics;
mod unit;
mod worksheet;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::HFONT;

use crate::actions::Action;
#[cfg(test)]
use crate::engine::WorksheetKind;
use crate::engine::{Mode, StatsState};
use crate::i18n::{Lang, Text};
use crate::platform;
use crate::ui::palette::ThemeMode;
use crate::ui::{classic, metrics, Rect, Ui};
use rustic_calc_app::keypad::{apply_statistics, KeyInput};
use rustic_calc_app::startup::{mode_index as index, MODES};

fn keypad_key(vk: u16) -> Option<KeyInput> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        VK_BACK, VK_DELETE, VK_ESCAPE, VK_RETURN,
    };
    match vk {
        VK_RETURN => Some(KeyInput::Enter),
        VK_BACK => Some(KeyInput::Backspace),
        VK_ESCAPE => Some(KeyInput::Escape),
        VK_DELETE => Some(KeyInput::Delete),
        _ => None,
    }
}

pub struct Shared {
    pub hwnd: HWND,
    pub dpi: u32,
    pub scale: f32,
    pub hfont: HFONT,
    pub memory: f64,
    pub grouping: bool,
    pub show_history: bool,
    pub sidebar: StatsState,
    pub client: Rect,
    /// During a mode change, client is the final layout and this is the visible width.
    pub slide_width: Option<i32>,
    pub lang: Lang,
    pub theme: ThemeMode,
    pub dark: bool,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            hwnd: std::ptr::null_mut(),
            dpi: crate::ui::dpi::BASE_DPI,
            scale: 1.0,
            hfont: std::ptr::null_mut(),
            memory: 0.0,
            grouping: classic::DEFAULT_GROUPING,
            show_history: classic::DEFAULT_HISTORY,
            sidebar: StatsState::new(),
            client: Rect::new(0, 0, 0, 0),
            slide_width: None,
            lang: Lang::default(),
            theme: ThemeMode::System,
            dark: false,
        }
    }

    pub fn text(&self) -> &'static Text {
        self.lang.text()
    }

    pub fn attach(&mut self, hwnd: HWND, dpi: u32, hfont: HFONT) {
        self.hwnd = hwnd;
        let scale = crate::ui::DpiScale::new(dpi);
        self.dpi = scale.dpi();
        self.scale = scale.factor();
        self.hfont = hfont;
    }

    pub fn s(&self, logical: f32) -> i32 {
        crate::ui::dpi::dp_to_px(logical, self.scale)
    }

    fn calculator_display(&self) -> Rect {
        let margin = self.s(metrics::MARGIN);
        Rect::new(
            self.client.x + margin,
            self.client.y + margin,
            self.slide_width.unwrap_or(self.client.w) - 2 * margin,
            self.s(metrics::DISPLAY_H),
        )
    }

    /// The numeric columns follow the right edge as one block. Slide the
    /// entire destination layout so new keys emerge from the left uncluttered.
    fn keypad_client(&self) -> Rect {
        let mut frame = self.client;
        if let Some(width) = self.slide_width {
            let compact = classic::client_size(Mode::Standard, self.scale).0;
            let inset = |px| {
                self.s(classic::slide::keypad_right_inset(
                    px as f32 / self.scale,
                    compact,
                ))
            };
            frame.x += width - frame.w + inset(frame.w) - inset(width);
        }
        frame
    }

    /// The five numeric columns occupy the same position in both wide modes,
    /// including when the user has made the window wider than its minimum.
    fn numeric_keys(&self, mode: Mode) -> Rect {
        let client = self.keypad_client();
        let column = self.s(metrics::KEYPAD_W);
        let extra = if mode == Mode::Standard {
            0
        } else {
            column + self.s(metrics::COLUMN_GAP)
        };
        let bits = if mode == Mode::Programmer {
            self.s(metrics::PROGRAMMER_BITS_H) + self.s(metrics::GAP)
        } else {
            0
        };
        Rect::new(
            client.x + (client.w - column - extra) / 2 + extra,
            self.calculator_display().bottom() + self.s(metrics::GAP) + bits,
            column,
            self.s(metrics::KEYPAD_H),
        )
    }

    pub fn edit(&self, id: u16, rect: Rect, text: &str) -> HWND {
        let hwnd = platform::create_edit(self.hwnd, id, rect.x, rect.y, rect.w, rect.h, text);
        platform::set_font(hwnd, self.hfont);
        platform::theme_control(hwnd, self.dark);
        platform::install_edit_paint(hwnd);
        hwnd
    }

    pub fn combo(&self, id: u16, rect: Rect, items: &[&str], selected: usize) -> HWND {
        let hwnd = platform::create_combo(
            self.hwnd,
            id,
            rect.x,
            rect.y,
            rect.w,
            rect.h + self.s(metrics::COMBO_LIST_H),
            items,
            selected,
        );
        platform::set_font(hwnd, self.hfont);
        platform::theme_control(hwnd, self.dark);
        hwnd
    }

    pub fn text_area(&self, id: u16, rect: Rect, text: &str, read_only: bool) -> HWND {
        let hwnd = platform::create_text_area(self.hwnd, id, rect, text, read_only);
        platform::set_font(hwnd, self.hfont);
        platform::theme_control(hwnd, self.dark);
        platform::install_edit_paint(hwnd);
        hwnd
    }

    pub fn sidebar_action(&mut self, action: Action, current: f64) -> bool {
        apply_statistics(
            action,
            self.lang,
            &mut self.sidebar,
            &mut self.memory,
            current,
        )
    }
}

pub trait View {
    fn mode(&self) -> Mode;
    fn on_enter(&mut self, shared: &mut Shared);
    fn on_exit(&mut self, _shared: &mut Shared) {}
    fn on_resize(&mut self, _shared: &mut Shared) {}
    fn paint(&mut self, ui: &mut Ui, shared: &mut Shared);
    /// During collapse, redraw only the retiring columns left of the numeric keys.
    fn paint_extras(&self, _ui: &mut Ui, _shared: &Shared, _numeric: Rect) {}
    fn action(&mut self, action: Action, shared: &mut Shared);
    fn command(&mut self, _id: u16, _code: u16, _shared: &mut Shared) -> bool {
        false
    }
    /// Client rectangle that must be repainted after `id` was handled.
    /// `None` asks the host to invalidate the whole window.
    fn command_rect(&self, _id: u16, _shared: &Shared) -> Option<Rect> {
        None
    }
    fn key(&mut self, _vk: u16, _ctrl: bool, _shared: &mut Shared) -> bool {
        false
    }
    fn char(&mut self, _ch: char, _shared: &mut Shared) -> bool {
        false
    }
    fn history(&self) -> &[String] {
        &[]
    }
    fn display(&self, _shared: &Shared) -> String {
        String::new()
    }
}

fn create(mode: Mode) -> Box<dyn View> {
    match mode {
        Mode::Standard => Box::new(standard::StandardView::new()),
        Mode::Scientific => Box::new(scientific::ScientificView::new()),
        Mode::Programmer => Box::new(programmer::ProgrammerView::new()),
        Mode::Statistics => Box::new(statistics::StatisticsView::new()),
        Mode::UnitConversion => Box::new(unit::UnitView::new()),
        Mode::DateCalculation => Box::new(date::DateView::new()),
        Mode::Worksheet(kind) => Box::new(worksheet::WorksheetView::new(kind)),
        Mode::Coordinates => Box::new(coordinates::CoordinateView::new()),
    }
}

pub struct ViewManager {
    slots: Vec<Option<Box<dyn View>>>,
    active: Option<Mode>,
}

impl ViewManager {
    pub fn new() -> Self {
        Self {
            slots: (0..MODES.len()).map(|_| None).collect(),
            active: None,
        }
    }

    pub fn active_mode(&self) -> Option<Mode> {
        self.active_ref().map(|view| view.mode())
    }

    pub fn activate(&mut self, mode: Mode, shared: &mut Shared) {
        if self.active == Some(mode) {
            return;
        }
        if let Some(index) = self.active.map(index) {
            if let Some(view) = self.slots[index].as_mut() {
                view.on_exit(shared);
            }
        }
        self.active = Some(mode);
        let index = index(mode);
        if self.slots[index].is_none() {
            self.slots[index] = Some(create(mode));
        }
        if let Some(view) = self.slots[index].as_mut() {
            view.on_enter(shared);
        }
    }

    pub fn paint_extras(&self, mode: Mode, ui: &mut Ui, shared: &Shared) {
        if let Some(view) = self.slots[index(mode)].as_ref() {
            view.paint_extras(ui, shared, shared.numeric_keys(Mode::Standard));
        }
    }

    pub fn active_mut(&mut self) -> Option<&mut Box<dyn View>> {
        self.active
            .map(index)
            .and_then(|index| self.slots[index].as_mut())
    }

    pub fn active_ref(&self) -> Option<&Box<dyn View>> {
        self.active
            .map(index)
            .and_then(|index| self.slots[index].as_ref())
    }

    pub fn shutdown(&mut self, shared: &mut Shared) {
        if let Some(index) = self.active.map(index) {
            if let Some(view) = self.slots[index].as_mut() {
                view.on_exit(shared);
            }
        }
        self.slots.iter_mut().for_each(|slot| {
            slot.take();
        });
        self.active = None;
    }
}

#[cfg(test)]
mod registration_tests {
    use super::*;

    #[test]
    fn eleven_modes_have_distinct_slots_and_factories_without_replacing_legacy_slots() {
        let manager = ViewManager::new();
        let modes = [
            Mode::Standard,
            Mode::Scientific,
            Mode::Programmer,
            Mode::Statistics,
            Mode::UnitConversion,
            Mode::DateCalculation,
            Mode::Worksheet(WorksheetKind::Mortgage),
            Mode::Worksheet(WorksheetKind::VehicleLease),
            Mode::Worksheet(WorksheetKind::FuelMpg),
            Mode::Worksheet(WorksheetKind::FuelL100),
            Mode::Coordinates,
        ];
        assert_eq!(manager.slots.len(), modes.len());
        for (slot, mode) in modes.into_iter().enumerate() {
            assert_eq!(index(mode), slot);
            assert_eq!(create(mode).mode(), mode);
            let (width, height) = classic::mode_client_size(mode, 30);
            assert!(width > 0 && height > 30);
        }
    }
}
