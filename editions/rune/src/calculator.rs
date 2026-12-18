//! All four keypads dispatch the shared commands. Rune owns layout and hit testing.
use super::{HEADER, State, Ui};
use crate::metrics::*;
use rune::{Color, El, GridTrack, TextStyle, col, el, row, text, tok::type_};
use rustic_calc_app::actions::{self, Action, KeySpec, KeyStyle};
use rustic_calc_app::engine::{AngleMode, Mode, StatsState, digit_allowed, parse_number};
use rustic_calc_app::i18n::{self, Lang};
use rustic_calc_app::keypad::{ArithmeticSession, ProgrammerSession, apply_statistics};

pub(super) struct Calculator {
    standard: ArithmeticSession,
    scientific: ArithmeticSession,
    programmer: ProgrammerSession,
    stats: StatsState,
    memory: f64,
    standard_keys: Vec<KeySpec>,
    scientific_keys: Vec<KeySpec>,
    programmer_keys: Vec<KeySpec>,
    statistics_keys: Vec<KeySpec>,
}

impl Calculator {
    pub(super) fn new() -> Self {
        Self {
            standard: ArithmeticSession::new(false),
            scientific: ArithmeticSession::new(true),
            programmer: ProgrammerSession::new(),
            stats: StatsState::new(),
            memory: 0.0,
            standard_keys: actions::standard_keys(),
            scientific_keys: actions::scientific_keys(),
            programmer_keys: actions::programmer_keys(),
            statistics_keys: actions::stats_keys(Lang::Ru.text().stats_add),
        }
    }

    pub(super) fn supports(mode: Mode) -> bool {
        matches!(
            mode,
            Mode::Standard | Mode::Scientific | Mode::Programmer | Mode::Statistics
        )
    }

    pub(super) fn apply(&mut self, mode: Mode, lang: Lang, action: Action) {
        match mode {
            Mode::Standard => self.standard.apply(action, lang, &mut self.memory),
            Mode::Scientific => self.scientific.apply(action, lang, &mut self.memory),
            Mode::Programmer => self.programmer.apply(action, &mut self.memory),
            Mode::Statistics => {
                let current = self.stats.current_value();
                apply_statistics(action, lang, &mut self.stats, &mut self.memory, current);
            }
            _ => unreachable!(),
        }
    }

    pub(super) fn paste(&mut self, mode: Mode, value: &str) {
        if mode == Mode::Programmer {
            let state = &mut self.programmer.state;
            let number: String = value.chars().filter(|ch| !ch.is_whitespace()).collect();
            if let Ok(value) = u64::from_str_radix(&number, state.base.into()) {
                state.recall(value);
            }
        } else if let Some(value) = parse_number(value).filter(|v| v.is_finite()) {
            match mode {
                Mode::Standard => self.standard.engine.recall(value),
                Mode::Scientific => self.scientific.engine.recall(value),
                Mode::Statistics => self.stats.recall(value),
                _ => {}
            }
        }
    }

    pub(super) fn display(&self, mode: Mode, lang: Lang, grouping: bool) -> String {
        match mode {
            Mode::Standard => self.standard.display(lang, grouping),
            Mode::Scientific => self.scientific.display(lang, grouping),
            Mode::Programmer => self.programmer.display(lang),
            Mode::Statistics => i18n::runtime_error(lang, &self.stats.display()),
            _ => unreachable!(),
        }
    }

    pub(super) fn history(&self, mode: Mode, lang: Lang, ui: Ui) -> El {
        let lines = match mode {
            Mode::Standard => self.standard.history(),
            Mode::Scientific => self.scientific.history(),
            Mode::Statistics => &self.stats.history,
            Mode::Programmer => &self.programmer.state.history,
            _ => unreachable!(),
        };
        let mut list = col().gap(GAP).child(ui.button(
            "close-history",
            lang.text().running_history,
            true,
            |s| s.panel = super::Panel::Main,
        ));
        for line in lines.iter().rev() {
            list = list.child(
                text(line)
                    .font(type_::BODY)
                    .color(ui.colors.text)
                    .wrap()
                    .selectable(true),
            );
        }
        list
    }

    fn readout(&self, mode: Mode, lang: Lang, grouping: bool, ui: Ui) -> El {
        let expression = match mode {
            Mode::Standard => self.standard.expression(grouping),
            Mode::Scientific => self.scientific.expression(grouping),
            Mode::Statistics => format!("{} · {}", lang.text().count, self.stats.count()),
            Mode::Programmer => self.programmer.state.expression(),
            _ => unreachable!(),
        };
        let value = self.display(mode, lang, grouping);
        let width = super::base_size(mode).0 - 2.0 * (MARGIN + PAD_DISPLAY);
        let font = (width / (value.chars().count().max(1) as f32 * 0.68))
            .clamp(FONT_LABEL as f32, FONT_DISPLAY as f32);
        let memory = if self.memory == 0.0 { "" } else { "M" };
        col()
            .key("readout")
            .h(DISPLAY_H)
            .px(PAD_DISPLAY)
            .radius(RADIUS_PANEL)
            .fill(ui.colors.card)
            .border(1.0, ui.colors.card_border)
            .justify_center()
            .child(
                row()
                    .h(EXPRESSION_H)
                    .center_y()
                    .gap(GAP)
                    .child(text(memory).color(ui.accent).font(type_::TITLE))
                    .child(
                        row().grow(1.0).justify_end().child(
                            text(expression)
                                .font(type_::LABEL)
                                .color(ui.colors.text_secondary)
                                .truncate_head(),
                        ),
                    ),
            )
            .child(
                row().justify_end().center_y().child(
                    text(value)
                        .key("result")
                        .color(ui.colors.text)
                        .font(TextStyle::new(font, 500.0))
                        .truncate_head()
                        .selectable(true),
                ),
            )
    }

    pub(super) fn view(&self, mode: Mode, lang: Lang, grouping: bool, ui: Ui) -> El {
        let body = col()
            .grow(1.0)
            .min_h(0.0)
            .gap(GAP)
            .child(self.readout(mode, lang, grouping, ui));
        let pad = |name, keys: &[KeySpec], cols, rows| self.grid(name, keys, cols, rows, lang, ui);
        let standard = || pad("key", &self.standard_keys, KEYPAD_COLS, KEYPAD_ROWS).grow(1.0);
        match mode {
            Mode::Standard => body.child(standard()),
            Mode::Statistics => {
                body.child(pad("stats", &self.statistics_keys, KEYPAD_COLS, KEYPAD_ROWS).grow(1.0))
            }
            Mode::Scientific => {
                let t = lang.text();
                let mut angles = row().h(KEY_CELL_H).gap(GAP_TIGHT);
                for (id, label, angle) in [
                    ("degrees", t.angle_degrees, AngleMode::Degrees),
                    ("radians", t.angle_radians, AngleMode::Radians),
                    ("grads", t.angle_grads, AngleMode::Gradians),
                ] {
                    angles = angles.child(
                        ui.button(id, label, angle == self.scientific.angle, move |s| {
                            s.apply(Action::SetAngle(angle))
                        })
                        .grow(1.0)
                        .h(KEY_CELL_H),
                    );
                }
                let extra = col().grow(1.0).gap(KEY_GAP).child(angles).child(
                    pad("sci", &self.scientific_keys, KEYPAD_COLS, SCIENTIFIC_ROWS).grow(1.0),
                );
                body.child(
                    row()
                        .grow(1.0)
                        .gap(COLUMN_GAP)
                        .child(extra)
                        .child(standard()),
                )
            }
            Mode::Programmer => body
                .child(self.bits(ui))
                .child(self.selectors(lang, ui))
                .child(pad("prog", &self.programmer_keys, KEYPAD_COLS_WIDE, KEYPAD_ROWS).grow(1.0)),
            _ => unreachable!(),
        }
    }

    fn selectors(&self, lang: Lang, ui: Ui) -> El {
        let t = lang.text();
        let state = &self.programmer.state;
        let mut bases = row().grow(1.0).gap(GAP_TIGHT);
        let mut words = row().grow(1.0).gap(GAP_TIGHT);
        for (base, label) in [(16, t.hex), (10, t.dec), (8, t.oct), (2, t.bin)] {
            bases = bases.child(
                ui.button(
                    &format!("base-{base}"),
                    label,
                    state.base == base,
                    move |s| s.apply(Action::ProgBase(base)),
                )
                .grow(1.0),
            );
        }
        for (word, label) in [(64, t.qword), (32, t.dword), (16, t.word), (8, t.byte)] {
            words = words.child(
                ui.button(
                    &format!("word-{word}"),
                    label,
                    state.word == word,
                    move |s| s.apply(Action::ProgWord(word)),
                )
                .grow(1.0),
            );
        }
        row().h(HEADER).gap(COLUMN_GAP).child(bases).child(words)
    }

    fn bits(&self, ui: Ui) -> El {
        let state = &self.programmer.state;
        let mut bits = col().h(PROGRAMMER_BITS_H).gap(GAP_HAIRLINE);
        for start in [32, 0] {
            let mut line = row().grow(1.0).gap(GAP_TIGHT);
            for group in (0..8).rev() {
                let mut nibble = row().grow(1.0).gap(1.0);
                for offset in (0..4).rev() {
                    let bit = start + group * 4 + offset;
                    let enabled = bit < u32::from(state.word);
                    let on = state.value & (1u64 << bit) != 0;
                    let mut cell = el()
                        .key(format!("bit-{bit}"))
                        .grow(1.0)
                        .center()
                        .radius(RADIUS_ITEM)
                        .fill(if on {
                            ui.accent.alpha(0.18)
                        } else {
                            ui.colors.card
                        })
                        .child(
                            text(if on { "1" } else { "0" })
                                .font(type_::LABEL)
                                .color(ui.colors.text),
                        );
                    if enabled {
                        cell = cell
                            .role("switch")
                            .label(format!("2^{bit}"))
                            .checked(on)
                            .focusable(true)
                            .focus_ring(1.0, 0.0, ui.accent)
                            .hover(ui.colors.control_track)
                            .on_press(move |s: &mut State| s.apply(Action::ProgBit(bit)));
                    } else {
                        cell = cell.opacity(0.35);
                    }
                    nibble = nibble.child(cell);
                }
                line = line.child(nibble);
            }
            bits = bits.child(line);
        }
        bits
    }

    fn grid(
        &self,
        name: &str,
        keys: &[KeySpec],
        cols: usize,
        rows: usize,
        lang: Lang,
        ui: Ui,
    ) -> El {
        let tracks = [GridTrack::fr(1.0); KEYPAD_COLS_WIDE];
        let mut grid = el()
            .key(name)
            .gap(KEY_GAP)
            .grid_columns(&tracks[..cols])
            .grid_rows(&tracks[..rows]);
        // Place two-cell 0 and = with shared edges. A one-bit occupancy
        // mask per slot keeps both normal and 8-column layouts unambiguous.
        let mut used = 0u64;
        for (i, spec) in keys.iter().enumerate() {
            let slot = used.trailing_ones() as usize;
            let (x, y) = (slot % cols, slot / cols);
            debug_assert!(x + spec.span_x <= cols && y + spec.span_y <= rows);
            for dy in 0..spec.span_y {
                let mask = ((1u64 << spec.span_x) - 1) << (slot + dy * cols);
                debug_assert_eq!(used & mask, 0);
                used |= mask;
            }
            if spec.style == KeyStyle::Blank {
                continue;
            }
            let label = match spec.action {
                Action::StatsAdd => lang.text().stats_add,
                Action::Decimal | Action::StatsDecimal if lang == Lang::Ru => ",",
                _ => spec.label,
            };
            let enabled = spec.enabled
                && match spec.action {
                    Action::ProgDigit(ch) => digit_allowed(self.programmer.state.base, ch),
                    Action::ParenOpen | Action::ParenClose => name != "prog",
                    _ => true,
                };
            let active = match spec.action {
                Action::Inv => self.scientific.inv,
                Action::ToggleExp => self.scientific.scientific_notation,
                _ => false,
            };
            let t = ui.colors;
            let (bg, fg) = match spec.style {
                KeyStyle::Equals => (ui.accent, if ui.dark { Color::BLACK } else { Color::WHITE }),
                _ if active => (ui.accent.alpha(0.22), t.text),
                KeyStyle::Operator => (ui.accent.alpha(0.11), t.text),
                KeyStyle::Memory => (t.control_track, t.text_secondary),
                _ => (t.card, t.text),
            };
            let size =
                if label.chars().count() >= BUTTON_SMALL_LABEL || spec.style == KeyStyle::Memory {
                    FONT_BUTTON_SMALL
                } else {
                    FONT_BUTTON
                };
            let mut button = el()
                .key(format!("{name}-{i}"))
                .role("button")
                .label(label)
                .grid_place(x, spec.span_x, y, spec.span_y)
                .center()
                .radius(RADIUS_PANEL)
                .fill(bg)
                .border(1.0, t.card_border)
                .child(
                    text(label)
                        .font(TextStyle::new(size as f32, 500.0))
                        .color(fg)
                        .truncate(),
                );
            if enabled {
                let action = spec.action;
                button = button
                    .focusable(true)
                    .focus_ring(1.5, 1.0, ui.accent)
                    .hover(t.control_track)
                    .press(t.control_off)
                    .press_scale(0.96)
                    .on_press(move |s: &mut State| s.apply(action));
            } else {
                button = button.opacity(0.38);
            }
            grid = grid.child(button);
        }
        debug_assert_eq!(used.count_ones() as usize, rows * cols);
        grid
    }
}
