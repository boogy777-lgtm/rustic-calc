//! Menu commands, accelerators, check marks and translations come from Win32.
//! GPUI handles popup focus and navigation inside the native client.
use super::*;
use classic::MenuItem;
use metrics::*;

#[derive(Clone, Copy)]
pub(super) struct OpenMenu {
    index: usize,
    nested: bool,
    cursor: Option<usize>,
    can_paste: bool,
}

fn next_enabled(items: &[MenuItem], cursor: Option<usize>, backwards: bool) -> Option<usize> {
    let count = items.len();
    let start = cursor.unwrap_or(if backwards {
        0
    } else {
        count.saturating_sub(1)
    });
    (1..=count)
        .map(|offset| {
            if backwards {
                (start + count - offset) % count
            } else {
                (start + offset) % count
            }
        })
        .find(|&index| items[index].enabled)
}

impl GpuiCalc {
    fn menu_entries(&self, menu: OpenMenu) -> Vec<MenuItem> {
        let entries = classic::menu_items(
            menu.index,
            self.mode,
            self.lang,
            self.theme,
            self.show_history,
            self.grouping,
            menu.can_paste,
        );
        if menu.nested {
            entries
                .into_iter()
                .find(|item| item.command == Command::Worksheets)
                .map(|item| item.submenu)
                .unwrap_or_default()
        } else {
            entries
        }
    }

    fn open_menu(&mut self, index: usize, nested: bool, keyboard: bool, cx: &mut Context<Self>) {
        self.form_ui = Default::default();
        let mut menu = OpenMenu {
            index,
            nested,
            cursor: None,
            can_paste: index == 1
                && cx
                    .read_from_clipboard()
                    .and_then(|item| item.text())
                    .is_some(),
        };
        if keyboard {
            menu.cursor = next_enabled(&self.menu_entries(menu), None, false);
        }
        self.menu = Some(menu);
        cx.notify();
    }

    pub(super) fn dispatch_command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        self.form_ui = Default::default();
        match command {
            Command::Mode(mode) => self.set_mode(mode, window),
            Command::Language(lang) => self.lang = lang,
            Command::Theme(theme) => {
                self.theme = theme;
                sync_titlebar(theme, window);
            }
            Command::Grouping => self.grouping = !self.grouping,
            Command::History => {
                if classic::has_history_popup(self.mode) {
                    self.show_history = !self.show_history;
                }
            }
            Command::Copy => {
                if self
                    .focused_input
                    .is_some_and(|target| !self.selections[input_index(target)].range.is_empty())
                {
                    self.copy_input_selection(cx);
                } else {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.result_text()));
                }
            }
            Command::Paste => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    if let Some(target) = self.focused_input {
                        // Line boundaries in a PROJ definition separate parameters.
                        let separator = if target == InputTarget::CoordinateDefinition {
                            " "
                        } else {
                            ""
                        };
                        self.replace_input_selection(
                            &text
                                .replace("\r\n", separator)
                                .replace(['\r', '\n'], separator),
                        );
                    } else {
                        for ch in text.chars() {
                            if let Some(action) = action_for_char(self.mode, ch) {
                                self.apply(action);
                            }
                        }
                    }
                }
            }
            Command::About | Command::Help => {
                let t = self.lang.text();
                let (title, body) = if command == Command::About {
                    (t.about_title, t.about_text)
                } else {
                    (t.help_title, t.help_text)
                };
                drop(window.prompt(gpui::PromptLevel::Info, title, Some(body), &["OK"], cx));
            }
            Command::Worksheets => self.open_menu(0, true, true, cx),
            Command::CheckUpdates => crate::updates::check(
                crate::updates::Edition::Gpui,
                self.lang,
                env!("CARGO_PKG_VERSION"),
            ),
            Command::Separator => {}
        }
        cx.notify();
    }

    pub(super) fn handle_menu_key(
        &mut self,
        key: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if key.key == "f1" {
            self.dispatch_command(Command::Help, window, cx);
            return true;
        }
        if key.key == "f10" && !key.modifiers.control {
            if self.menu.take().is_none() {
                self.open_menu(0, false, true, cx);
            }
            return true;
        }
        let Some(mut menu) = self.menu else {
            if key.key == "escape" && self.history_visible() {
                self.show_history = false;
                return true;
            }
            return false;
        };
        if key.modifiers.control {
            self.menu = None;
            cx.notify();
            return false;
        }
        let entries = self.menu_entries(menu);
        let command = menu
            .cursor
            .and_then(|i| entries.get(i))
            .filter(|item| item.enabled)
            .map(|item| item.command);
        match key.key.as_str() {
            "escape" | "left" if menu.nested => {
                menu.nested = false;
                menu.cursor = self
                    .menu_entries(menu)
                    .iter()
                    .position(|i| i.command == Command::Worksheets);
                self.menu = Some(menu);
            }
            "escape" => self.menu = None,
            "right" if command == Some(Command::Worksheets) => self.open_menu(0, true, true, cx),
            "left" | "right" => {
                let n = classic::menu_labels(self.lang).len();
                let delta = if key.key == "left" { n - 1 } else { 1 };
                self.open_menu((menu.index + delta) % n, false, true, cx);
            }
            "up" | "down" | "home" | "end" => {
                if matches!(key.key.as_str(), "home" | "end") {
                    menu.cursor = None;
                }
                menu.cursor = next_enabled(
                    &entries,
                    menu.cursor,
                    matches!(key.key.as_str(), "up" | "end"),
                );
                self.menu = Some(menu);
            }
            "enter" | "space" => {
                if let Some(command) = command {
                    self.dispatch_command(command, window, cx);
                }
            }
            _ => {}
        }
        true
    }

    pub(super) fn menu_bar(
        &self,
        height: f32,
        p: &'static Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let scale = content_scale::physical_scale(window.scale_factor());
        let widths = classic::menu_widths(self.lang, scale);
        let mut bar = div()
            .w_full()
            .h(dp(height))
            .flex_shrink_0()
            .flex()
            .px(dp(MENU_EDGE_PAD))
            .py(dp(MENU_FOOT_GAP))
            .gap(dp(MENU_ITEM_GAP))
            .bg(tint(p.panel))
            .border_b_1()
            .border_color(tint(p.panel_border));
        for (index, label) in classic::menu_labels(self.lang).into_iter().enumerate() {
            let selected = self.menu.is_some_and(|menu| menu.index == index);
            bar = bar.child(
                div()
                    .id(("menu", index))
                    .w(dp(widths[index]))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(dp(RADIUS_ITEM))
                    .whitespace_nowrap()
                    .child(label)
                    .when(selected, |s| s.bg(tint(p.selection_bg)))
                    .hover(|s| s.bg(tint(p.selection_bg)))
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        if *over && this.menu.is_some_and(|menu| menu.index != index) {
                            this.open_menu(index, false, false, cx);
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if selected {
                            this.menu = None;
                            cx.notify();
                        } else {
                            this.open_menu(index, false, false, cx);
                        }
                    })),
            );
        }
        bar
    }

    pub(super) fn menu_overlay(
        &self,
        menu: OpenMenu,
        height: f32,
        p: &'static Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let scale = content_scale::physical_scale(window.scale_factor());
        let widths = classic::menu_widths(self.lang, scale);
        let entries = self.menu_entries(menu);
        let available = window.viewport_size().width / dp(1.).to_pixels(window.rem_size());
        let left = MENU_EDGE_PAD
            + widths[..menu.index].iter().sum::<f32>()
            + MENU_ITEM_GAP * menu.index as f32;
        let width = entries
            .iter()
            .map(|item| {
                text_width(window, item.label, FONT_BODY)
                    + text_width(window, item.accel, FONT_SMALL)
                    + POPUP_CHECK_W
                    + 2. * MENU_TEXT_PAD_X
                    + if item.submenu.is_empty() {
                        0.
                    } else {
                        POPUP_ARROW_W
                    }
            })
            .fold(POPUP_MIN_W, f32::max)
            .min(available);
        let mut popup = div()
            .id("menu-popup")
            .absolute()
            .top_0()
            .left(dp((available - width).min(left).max(0.)))
            .w(dp(width))
            .max_h_full()
            .bg(tint(p.panel))
            .border_1()
            .border_color(tint(p.panel_border))
            .occlude()
            .overflow_y_scroll();
        // An in-client submenu must also fit the narrow standard calculator.
        // Keep the worksheet list accessible at the same origin with a Back row.
        if menu.nested {
            popup = popup.child(
                div()
                    .h(dp(POPUP_ROW_H))
                    .flex()
                    .items_center()
                    .hover(|s| s.bg(tint(p.selection_bg)))
                    .child(div().w(dp(POPUP_CHECK_W)).text_center().child("‹"))
                    .child(self.lang.text().menu_worksheets)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.open_menu(0, false, false, cx);
                        }),
                    ),
            );
        }
        for (index, item) in entries.into_iter().enumerate() {
            if item.command == Command::Separator {
                popup = popup.child(
                    div()
                        .h(dp(POPUP_SEPARATOR_H))
                        .px(dp(MENU_TEXT_PAD_X))
                        .flex()
                        .items_center()
                        .child(div().w_full().h(px(1.)).bg(tint(p.panel_border))),
                );
                continue;
            }
            let selected = menu.cursor == Some(index);
            let ink = if !item.enabled {
                p.disabled_text
            } else if selected {
                p.selection_text
            } else {
                p.text
            };
            let row = div()
                .id(("menu-entry", index))
                .h(dp(POPUP_ROW_H))
                .flex()
                .items_center()
                .text_color(tint(ink))
                .whitespace_nowrap()
                .when(selected, |s| s.bg(tint(p.selection_bg)))
                .child(
                    div()
                        .w(dp(POPUP_CHECK_W))
                        .text_center()
                        .child(if item.checked { "✓" } else { "" }),
                )
                .child(div().flex_1().truncate().child(item.label))
                .child(
                    div()
                        .pr(dp(MENU_TEXT_PAD_X))
                        .text_size(dp(FONT_SMALL as f32))
                        .text_color(tint(if selected { p.selection_text } else { p.muted }))
                        .child(item.accel),
                )
                .when(!item.submenu.is_empty(), |row| {
                    row.child(div().w(dp(POPUP_ARROW_W)).text_center().child("›"))
                })
                .when(item.enabled, |row| {
                    row.on_hover(cx.listener(move |this, hover: &bool, _, cx| {
                        if *hover && let Some(menu) = &mut this.menu {
                            menu.cursor = Some(index);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.dispatch_command(item.command, window, cx);
                    }))
                });
            popup = popup.child(row);
        }
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .top(dp(height))
            .child(div().absolute().size_full().occlude().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.menu = None;
                    cx.notify();
                }),
            ))
            .child(popup)
    }

    pub(super) fn history_visible(&self) -> bool {
        self.show_history && classic::has_history_popup(self.mode)
    }

    pub(super) fn history_overlay(
        &self,
        menu_h: f32,
        p: &'static Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let lines = match self.mode {
            Mode::Standard => self.arithmetic[0].history(),
            Mode::Scientific => self.arithmetic[1].history(),
            Mode::Programmer => &self.programmer.state.history,
            _ => unreachable!("only calculator modes show a history popup"),
        };
        let panel = div()
            .absolute()
            .top(dp(MARGIN))
            .right(dp(MARGIN))
            .w(dp(SIDEBAR_W))
            .h(dp(HISTORY_POPUP_H))
            .bg(tint(p.panel))
            .rounded(dp(RADIUS_PANEL))
            .border_1()
            .border_color(tint(p.panel_border))
            .p(dp(PAD_PANEL - 1.))
            .text_size(dp(FONT_SMALL as f32))
            .child(
                div()
                    .text_color(tint(p.muted))
                    .line_height(dp(HISTORY_TITLE_H))
                    .child(self.lang.text().menu_history),
            )
            .child(
                div()
                    .absolute()
                    .left(dp(PAD_PANEL - 1.))
                    .right(dp(PAD_PANEL - 1.))
                    .top(dp(HISTORY_TOP - 1.))
                    .line_height(dp(HISTORY_LINE_STEP))
                    .children(
                        lines
                            .iter()
                            .rev()
                            .take(HISTORY_VISIBLE)
                            .map(|text| div().truncate().child(text.clone())),
                    ),
            );
        // Consume the dismissing click before it reaches any underlying key.
        div()
            .absolute()
            .top(dp(menu_h))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .child(panel)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.show_history = false;
                    cx.notify();
                }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_navigation_skips_disabled_commands_and_separators() {
        let menu = |index| {
            classic::menu_items(
                index,
                Mode::Standard,
                Lang::Ru,
                ThemeMode::System,
                classic::DEFAULT_HISTORY,
                classic::DEFAULT_GROUPING,
                false,
            )
        };
        let view = menu(0);
        let edit = menu(1);
        assert_eq!(next_enabled(&edit, Some(0), false), Some(0));
        assert_eq!(next_enabled(&edit, None, true), Some(0));
        let separator = view
            .iter()
            .position(|entry| entry.command == Command::Separator)
            .unwrap();
        assert_eq!(
            next_enabled(&view, Some(separator - 1), false),
            Some(separator + 1)
        );
        assert_eq!(next_enabled(&view, Some(0), true), Some(view.len() - 1));
        assert_eq!(next_enabled(&[], None, true), None);
    }
}
