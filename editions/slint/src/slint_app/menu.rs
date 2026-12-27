//! Native Slint popup rows and keyboard accelerators use the same commands.
use super::*;
use crate::{classic::MenuItem, MenuEntry};
use slint::platform::Key;

fn entries(items: &[MenuItem]) -> ModelRc<MenuEntry> {
    ModelRc::new(VecModel::from(
        items
            .iter()
            .map(|item| MenuEntry {
                title: item.label.into(),
                shortcut: item.accel.into(),
                checked: item.checked,
                enabled: item.enabled,
                separator: item.command == Command::Separator,
                submenu: !item.submenu.is_empty(),
            })
            .collect::<Vec<_>>(),
    ))
}

fn popup_width(items: &[MenuItem]) -> f32 {
    let count = items
        .iter()
        .map(|item| item.label.chars().count() + item.accel.len())
        .max()
        .unwrap_or_default();
    metrics::POPUP_MIN_W.max(
        2. * metrics::POPUP_EDGE_PAD
            + metrics::POPUP_CHECK_W
            + metrics::POPUP_ARROW_W
            + metrics::GAP_FORM
            + count as f32 * metrics::FONT_BODY as f32 * 0.6,
    )
}

fn step(items: &[MenuItem], current: i32, forward: bool) -> i32 {
    let len = items.len() as i32;
    let start = if current < 0 && !forward { 0 } else { current };
    (1..=len)
        .map(|offset| (start + if forward { offset } else { -offset }).rem_euclid(len))
        .find(|&index| items[index as usize].enabled)
        .unwrap_or(-1)
}

#[cfg(windows)]
fn can_paste() -> bool {
    // Query only the available formats. Never read clipboard contents on menu open.
    unsafe { windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable(13) != 0 }
}

#[cfg(not(windows))]
fn can_paste() -> bool {
    true
}

impl AppState {
    fn menu(&self, index: i32) -> Vec<MenuItem> {
        classic::menu_items(
            index as usize,
            self.mode,
            self.lang,
            self.theme,
            self.show_history,
            self.grouping,
            index != 1 || can_paste(),
        )
    }

    fn open_menu(&self, ui: &AppWindow, index: i32, keyboard: bool) {
        ui.set_active_menu(index);
        ui.set_active_row(-1);
        ui.set_child_row(-1);
        if index < 0 {
            return;
        }
        let items = self.menu(index);
        let mut top = metrics::POPUP_EDGE_PAD;
        for item in &items {
            if !item.submenu.is_empty() {
                ui.set_submenu_rows(entries(&item.submenu));
                ui.set_submenu_width(popup_width(&item.submenu));
                ui.set_submenu_top(top);
                break;
            }
            top += if item.command == Command::Separator {
                metrics::POPUP_SEPARATOR_H
            } else {
                metrics::POPUP_ROW_H
            };
        }
        ui.set_menu_width(popup_width(&items));
        ui.set_menu_rows(entries(&items));
        if keyboard {
            ui.set_active_row(step(&items, -1, true));
        }
    }

    fn choose_row(&mut self, ui: &AppWindow, index: i32, child: bool) {
        let items = self.menu(ui.get_active_menu());
        let target = if child {
            items
                .get(ui.get_active_row() as usize)
                .and_then(|row| row.submenu.get(index as usize))
        } else {
            items.get(index as usize)
        };
        if let Some(item) = target.filter(|item| item.enabled) {
            if item.submenu.is_empty() {
                self.open_menu(ui, -1, false);
                self.command(ui, item.command);
            } else {
                ui.set_active_row(index);
                ui.set_child_row(step(&item.submenu, -1, true));
            }
        }
    }

    fn close(&mut self, ui: &AppWindow) {
        if ui.get_active_menu() >= 0 {
            self.open_menu(ui, -1, false);
        } else if self.show_about || self.show_help {
            self.show_about = false;
            self.show_help = false;
            ui.set_show_about(false);
            ui.set_show_help(false);
        } else if self.show_history {
            self.show_history = false;
            ui.set_show_history(false);
        } else if self.show_coordinate_help {
            self.show_coordinate_help = false;
            self.refresh(ui);
        }
    }

    fn command(&mut self, ui: &AppWindow, command: Command) {
        match command {
            Command::Mode(mode) => self.set_mode_index(mode_index(mode) as i32),
            Command::Language(lang) => self.lang = lang,
            Command::Theme(theme) => {
                self.theme = theme;
                if theme == ThemeMode::System {
                    self.system_dark = system_dark(ui);
                }
            }
            Command::History => {
                if classic::has_history_popup(self.mode) {
                    self.show_history = !self.show_history;
                    ui.set_show_history(self.show_history);
                }
                return;
            }
            Command::Grouping => {
                self.grouping = !self.grouping;
                self.refresh_derived(ui);
                return;
            }
            Command::Copy => {
                ui.invoke_copy_result(self.result_text().into());
                return;
            }
            Command::Paste => {
                for ch in ui.invoke_paste_text().chars() {
                    if let Some(action) = action_for_char(self.mode, ch) {
                        self.apply_action(action);
                    }
                }
                self.refresh_after_action(ui);
                return;
            }
            Command::Help => self.show_help = true,
            Command::About => self.show_about = true,
            Command::CheckUpdates => crate::updates::check(
                crate::updates::Edition::Slint,
                self.lang,
                env!("CARGO_PKG_VERSION"),
            ),
            Command::Worksheets | Command::Separator => return,
        }
        ui.invoke_focus_calculator();
        self.refresh(ui);
    }

    fn navigate_menu(&mut self, ui: &AppWindow, key: char) {
        let menu = ui.get_active_menu();
        let items = self.menu(menu);
        let active = ui.get_active_row();
        let child = ui.get_child_row();
        let children = items
            .get(active as usize)
            .map(|row| row.submenu.as_slice())
            .unwrap_or_default();
        let down = key == char::from(Key::DownArrow);
        let right = key == char::from(Key::RightArrow);
        if key == char::from(Key::Escape) {
            if child >= 0 {
                ui.set_child_row(-1);
            } else {
                self.close(ui);
            }
        } else if key == char::from(Key::Return) || key == ' ' {
            self.choose_row(ui, if child >= 0 { child } else { active }, child >= 0);
        } else if down || key == char::from(Key::UpArrow) {
            if child >= 0 {
                ui.set_child_row(step(children, child, down));
            } else {
                ui.set_active_row(step(&items, active, down));
            }
        } else if right || key == char::from(Key::LeftArrow) {
            if !right && child >= 0 {
                ui.set_child_row(-1);
            } else if right && !children.is_empty() && child < 0 {
                ui.set_child_row(step(children, -1, true));
            } else {
                let next = (menu + if right { 1 } else { -1 })
                    .rem_euclid(classic::menu_labels(self.lang).len() as i32);
                self.open_menu(ui, next, true);
            }
        }
    }

    fn keyboard(&mut self, ui: &AppWindow, key: char, control: bool) -> bool {
        let escape = key == char::from(Key::Escape);
        let enter = key == char::from(Key::Return);
        if self.show_about || self.show_help {
            if escape || enter {
                self.close(ui);
            }
            return true;
        }
        if ui.get_active_menu() >= 0 {
            self.navigate_menu(ui, key);
            return true;
        }
        if escape && (self.show_coordinate_help || self.show_history) {
            self.close(ui);
            return true;
        }
        if key == char::from(Key::F10) {
            self.open_menu(ui, 0, true);
            return true;
        }
        if key == char::from(Key::F1) {
            self.command(ui, Command::Help);
            return true;
        }
        if control {
            let command = match key.to_ascii_uppercase() {
                'C' | 'с' | 'С' => Command::Copy,
                'V' | 'м' | 'М' => Command::Paste,
                'H' | 'р' | 'Р' => Command::History,
                key if key.is_ascii() => match mode_shortcut(key as u8) {
                    Some(mode) => Command::Mode(mode),
                    None => return false,
                },
                _ => return false,
            };
            self.command(ui, command);
            return true;
        }
        if key == char::from(Key::F2) && self.mode == Mode::Coordinates {
            self.show_coordinate_help = !self.show_coordinate_help;
            self.refresh(ui);
            return true;
        }
        if enter
            && matches!(
                self.mode,
                Mode::DateCalculation | Mode::Worksheet(_) | Mode::Coordinates
            )
        {
            self.calculate();
            self.refresh_derived(ui);
            return true;
        }
        let action = if enter {
            action_for_key(self.mode, KeyInput::Enter)
        } else if escape {
            action_for_key(self.mode, KeyInput::Escape)
        } else if key == char::from(Key::Backspace) {
            action_for_key(self.mode, KeyInput::Backspace)
        } else if key == char::from(Key::Delete) {
            action_for_key(self.mode, KeyInput::Delete)
        } else {
            action_for_char(self.mode, key)
        };
        if let Some(action) = action {
            self.apply_action(action);
            self.refresh_after_action(ui);
            true
        } else {
            false
        }
    }
}

pub(super) fn connect(ui: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let weak = ui.as_weak();
    let menu = state.clone();
    ui.on_request_menu(move |index| {
        if let Some(ui) = weak.upgrade() {
            menu.borrow().open_menu(&ui, index, false);
        }
    });
    let weak = ui.as_weak();
    let rows = state.clone();
    ui.on_request_row(move |index, child| {
        if let Some(ui) = weak.upgrade() {
            rows.borrow_mut().choose_row(&ui, index, child);
        }
    });
    let weak = ui.as_weak();
    let close = state.clone();
    ui.on_request_close(move || {
        if let Some(ui) = weak.upgrade() {
            close.borrow_mut().close(&ui);
        }
    });
    let weak = ui.as_weak();
    let keyboard = state.clone();
    ui.on_request_keyboard(move |text, control| {
        let Some(ui) = weak.upgrade() else {
            return false;
        };
        let mut chars = text.chars();
        let Some(key) = chars.next() else {
            return false;
        };
        chars.next().is_none() && keyboard.borrow_mut().keyboard(&ui, key, control)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_navigation_wraps_and_skips_separators_and_disabled_commands() {
        let view = classic::menu_items(
            0,
            Mode::Statistics,
            Lang::Ru,
            ThemeMode::System,
            false,
            true,
            false,
        );
        let mut active = -1;
        for command in view.iter().filter(|row| row.enabled).map(|row| row.command) {
            active = step(&view, active, true);
            assert_eq!(view[active as usize].command, command);
        }
        assert_eq!(step(&view, active, true), 0);
        assert_eq!(step(&view, 0, false), active);
        let edit = classic::menu_items(
            1,
            Mode::Standard,
            Lang::En,
            ThemeMode::Dark,
            false,
            true,
            false,
        );
        assert_eq!(step(&edit, 0, true), 0);
        assert_eq!(step(&[], -1, false), -1);
    }
}
