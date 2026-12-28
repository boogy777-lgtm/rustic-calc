//! The shared Win32 commands rendered as anchored Rune menus and dialogs.
use super::{
    State, Ui,
    classic::{self, Command, MenuItem},
    metrics::*,
};
use rune::{Align, El, Key, ScrollSpec, Side, Tx, col, el, row, text};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Panel {
    Main,
    Menu {
        index: usize,
        sub: bool,
        selected: Option<usize>,
    },
    Help,
    About,
}

impl State {
    pub(super) fn open_menu(&mut self, index: usize, tx: &mut Tx) {
        self.forms.dismiss();
        self.panel = Panel::Menu {
            index,
            sub: false,
            selected: None,
        };
        if index == 1 {
            self.can_paste = false;
            tx.clipboard_formats(|s: &mut State, formats, _| {
                s.can_paste = formats.iter().any(|mime| mime.starts_with("text/plain"));
            });
        }
    }

    fn items(&self, index: usize) -> Vec<MenuItem> {
        let mut items = classic::menu_items(
            index,
            self.mode,
            self.lang,
            self.theme,
            self.history,
            self.grouping,
            self.can_paste,
        );
        // Experimental bundles have no compatible single-file update asset.
        if cfg!(blood_rune) {
            items.retain(|item| item.command != Command::CheckUpdates);
        }
        items
    }

    pub(super) fn command(&mut self, command: Command, tx: &mut Tx) {
        self.panel = Panel::Main;
        tx.blur();
        match command {
            Command::Mode(mode) => self.set_mode(mode, tx),
            Command::Language(lang) => {
                self.lang = lang;
                tx.set_title(super::window_title(lang));
            }
            Command::Theme(theme) => {
                self.theme = theme;
                tx.set_color_scheme(super::color_scheme(theme));
            }
            Command::History if classic::has_history_popup(self.mode) => {
                self.history = !self.history
            }
            Command::History | Command::Separator => {}
            Command::Grouping => {
                self.grouping = !self.grouping;
                self.forms.set_grouping(self.grouping);
            }
            Command::Copy => tx.copy(self.copy_text()),
            Command::Paste => {
                let mode = self.mode;
                tx.read_clipboard(move |s: &mut State, content, _| {
                    if s.mode == mode {
                        s.paste(content.text());
                    }
                });
            }
            Command::Help => self.panel = Panel::Help,
            Command::About => self.panel = Panel::About,
            #[cfg(blood_rune)]
            Command::CheckUpdates => {}
            #[cfg(not(blood_rune))]
            Command::CheckUpdates => crate::updates::check(
                crate::updates::Edition::Rune,
                self.lang,
                env!("CARGO_PKG_VERSION"),
            ),
            Command::Worksheets => {
                self.panel = Panel::Menu {
                    index: 0,
                    sub: true,
                    selected: None,
                }
            }
        }
    }

    pub(super) fn panel_key(&mut self, key: &Key, tx: &mut Tx) -> bool {
        let Panel::Menu {
            index,
            sub,
            selected,
        } = self.panel
        else {
            if matches!(key, Key::Enter | Key::Escape) {
                self.panel = Panel::Main;
                return true;
            }
            return false;
        };
        let items = self.items(index);
        let entries = if sub { worksheets(&items) } else { &items };
        let active = selected
            .and_then(|i| entries.get(i))
            .filter(|item| item.enabled);
        let count = classic::menu_labels(self.lang).len();
        match key {
            Key::Left | Key::Escape if sub => {
                self.panel = Panel::Menu {
                    index,
                    sub: false,
                    selected: items
                        .iter()
                        .position(|item| item.command == Command::Worksheets),
                };
            }
            Key::Escape => {
                self.panel = Panel::Main;
                tx.blur();
            }
            Key::Right if active.is_some_and(|item| item.command == Command::Worksheets) => {
                self.command(Command::Worksheets, tx)
            }
            Key::Left => self.open_menu((index + count - 1) % count, tx),
            Key::Right => self.open_menu((index + 1) % count, tx),
            Key::Up | Key::Down | Key::Home | Key::End => {
                let mut enabled = entries
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| item.enabled && item.command != Command::Separator)
                    .map(|(i, _)| i);
                let next = match key {
                    Key::Home => enabled.next(),
                    Key::End => enabled.next_back(),
                    Key::Up => enabled
                        .clone()
                        .rev()
                        .find(|&i| selected.is_none_or(|old| i < old))
                        .or_else(|| enabled.next_back()),
                    _ => enabled
                        .clone()
                        .find(|&i| selected.is_none_or(|old| i > old))
                        .or_else(|| enabled.next()),
                };
                self.panel = Panel::Menu {
                    index,
                    sub,
                    selected: next,
                };
            }
            Key::Enter => {
                if let Some(item) = active {
                    self.command(item.command, tx);
                }
            }
            _ => {}
        }
        true
    }
}

fn worksheets(items: &[MenuItem]) -> &[MenuItem] {
    items
        .iter()
        .find(|item| item.command == Command::Worksheets)
        .map_or(&[], |item| item.submenu.as_slice())
}

impl Ui {
    pub(super) fn menu_bar(self, s: &State) -> El {
        let p = self.palette;
        let widths = classic::menu_widths(s.lang, self.scale);
        let mut bar = row()
            .key("menu-bar")
            .role("menubar")
            .h(self.menu_height)
            .px(MENU_EDGE_PAD)
            .center_y()
            .gap(MENU_ITEM_GAP)
            .fill(Self::color(p.panel))
            .border_sides([0.0, 0.0, 1.0, 0.0], Self::color(p.panel_border));
        for (index, label) in classic::menu_labels(s.lang).into_iter().enumerate() {
            let open = matches!(s.panel, Panel::Menu {index:i,..} if i == index);
            let mut item = el()
                .key(format!("menu-{index}"))
                .role("menuitem")
                .label(label)
                .w(widths[index])
                .h(self.menu_height - MENU_FOOT_GAP * 2.0 - 1.0)
                .center()
                .radius(RADIUS_ITEM)
                .focusable(true)
                .press_on_return()
                .focus_ring(1.0, 0.0, Self::color(p.control_focus_border))
                .hover_fill(Self::color(p.selection_bg))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    if open {
                        s.panel = Panel::Main;
                    } else {
                        s.open_menu(index, tx);
                    }
                })
                .on_hover_change(move |s: &mut State, hovering, tx| {
                    if hovering && matches!(s.panel, Panel::Menu{index:i,..} if i != index) {
                        s.open_menu(index, tx);
                    }
                });
            if open {
                item = item.fill(Self::color(p.selection_bg));
            }
            bar = bar.child(
                item.child(
                    text(label)
                        .font(Self::font(FONT_BODY))
                        .color(Self::color(if open { p.selection_text } else { p.text })),
                ),
            );
        }
        bar
    }

    fn popup_width(self, items: &[MenuItem]) -> f32 {
        items
            .iter()
            .map(|item| {
                let accel = if item.accel.is_empty() {
                    0.0
                } else {
                    Self::measure(item.accel, FONT_BODY) + GAP_SECTION
                };
                Self::measure(item.label, FONT_BODY)
                    + accel
                    + POPUP_ARROW_W
                    + POPUP_CHECK_W
                    + POPUP_EDGE_PAD * 2.0
            })
            .fold(POPUP_MIN_W, f32::max)
            .ceil()
            .min(self.width - POPUP_EDGE_PAD * 2.0)
    }

    fn popup(
        self,
        items: &[MenuItem],
        index: usize,
        parent: Option<&[MenuItem]>,
        selected: Option<usize>,
    ) -> El {
        let p = self.palette;
        let width = self.popup_width(items);
        let sub = parent.is_some();
        let mut popup = col()
            .key(if sub { "worksheets" } else { "menu-popup" })
            .role("menu")
            .w(width)
            .padding(POPUP_EDGE_PAD)
            .fill(Self::color(p.panel))
            .border(1.0, Self::color(p.panel_border));
        for (i, item) in items.iter().enumerate() {
            if item.command == Command::Separator {
                popup = popup.child(
                    el().h(POPUP_SEPARATOR_H)
                        .center()
                        .child(el().w_full().h(1.0).fill(Self::color(p.panel_border))),
                );
                continue;
            }
            let command = item.command;
            let active = selected == Some(i);
            let color = Self::color(if !item.enabled {
                p.disabled_text
            } else if active {
                p.selection_text
            } else {
                p.text
            });
            let label = |value: &str| text(value).font(Self::font(FONT_BODY)).color(color);
            let mut line = row()
                .key(format!("item-{command:?}"))
                .role("menuitem")
                .label(item.label)
                .h(POPUP_ROW_H)
                .center_y()
                .radius(RADIUS_ITEM)
                .child(el().w(POPUP_CHECK_W).center().child(label(if item.checked {
                    "✓"
                } else {
                    ""
                })))
                .child(label(item.label).grow(1.0))
                .child(label(item.accel))
                .child(
                    el().w(POPUP_ARROW_W)
                        .center()
                        .child(label(if item.submenu.is_empty() { "" } else { "›" })),
                );
            if active {
                line = line.fill(Self::color(p.selection_bg));
            }
            if item.enabled {
                line = line
                    .hover_fill(Self::color(p.selection_bg))
                    .on_hover(move |s: &mut State| {
                        s.panel = Panel::Menu {
                            index,
                            sub,
                            selected: Some(i),
                        };
                    })
                    .on_press(move |s: &mut State, tx: &mut Tx| s.command(command, tx));
            }
            popup = popup.child(line);
        }
        if let Some(parent) = parent {
            // Rune anchors stay inside the client. A compact calculator has room
            // below the worksheet row, but not beside the full View menu.
            let side = if self.popup_width(parent) + width + 2.0 * POPUP_EDGE_PAD <= self.width {
                Side::Right
            } else {
                Side::Bottom
            };
            popup.anchored("item-Worksheets", side, Align::Start, 0.0)
        } else {
            popup.anchored(
                format!("menu-{index}"),
                Side::Bottom,
                Align::Start,
                MENU_FOOT_GAP,
            )
        }
        .anchored_margin(POPUP_EDGE_PAD)
    }

    pub(super) fn overlay(self, root: El, s: &State) -> El {
        let t = s.lang.text();
        let p = self.palette;
        let root = if s.history {
            let history = self
                .panel()
                .key("history-popup")
                .absolute(self.width - MARGIN - SIDEBAR_W, self.menu_height + MARGIN)
                .size(SIDEBAR_W, HISTORY_POPUP_H)
                .on_press(|s: &mut State| s.history = false)
                .child(
                    text(t.menu_history)
                        .h(HISTORY_TOP - PAD_PANEL)
                        .font(Self::font(FONT_SMALL))
                        .color(Self::color(p.muted)),
                )
                .child(
                    col()
                        .key("history-scroll")
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .children(s.calculator.history(s.mode).iter().rev().map(|line| {
                            text(line)
                                .font(Self::font(FONT_SMALL))
                                .h(HISTORY_LINE_STEP)
                                .color(Self::color(p.text))
                                .truncate()
                        })),
                );
            root.child(history)
        } else {
            root
        };
        let (title, body) = match s.panel {
            Panel::Main => return root,
            Panel::Menu {
                index,
                sub,
                selected,
            } => {
                let items = s.items(index);
                let current = if sub {
                    items
                        .iter()
                        .position(|item| item.command == Command::Worksheets)
                } else {
                    selected
                };
                let root = root.child(self.popup(&items, index, None, current));
                return if sub {
                    root.child(self.popup(worksheets(&items), index, Some(&items), selected))
                } else {
                    root
                };
            }
            Panel::Help if cfg!(blood_rune) => (t.help_title, s.lang.blood_rune_help()),
            Panel::Help => (t.help_title, t.help_text),
            Panel::About => (t.about_title, t.about_text),
        };
        let dialog = self
            .panel()
            .key("dialog")
            .role("dialog")
            .label(title)
            .modal(true, |s: &mut State| s.panel = Panel::Main)
            .w((self.width - 2.0 * MARGIN).min(COORDINATE_CONTENT_W / 2.0))
            .h(COMPACT_CONTENT_H - 2.0 * MARGIN)
            .gap(GAP)
            .child(
                row()
                    .center_y()
                    .child(
                        text(title)
                            .font(Self::font(FONT_TITLE))
                            .color(Self::color(p.text))
                            .grow(1.0),
                    )
                    .child(
                        self.button("close-dialog", "×", false, |s| s.panel = Panel::Main)
                            .w(FIELD_H),
                    ),
            )
            .child(
                col()
                    .key("dialog-scroll")
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(
                        text(body)
                            .font(Self::font(FONT_BODY))
                            .color(Self::color(p.text))
                            .wrap()
                            .selectable(true),
                    ),
            );
        root.child(
            el().absolute(0.0, 0.0)
                .pt(self.menu_height)
                .w_full()
                .h_full()
                .center()
                .child(dialog),
        )
    }
}
