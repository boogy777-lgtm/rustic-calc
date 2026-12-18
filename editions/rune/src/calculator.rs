//! All four keypads dispatch the shared commands. Rune owns layout and hit testing.
use super::{State, Ui, classic};
use crate::metrics::*;
use rune::{El, GridTrack, col, el, row, text};
use rustic_calc_app::actions::{self, Action, KeySpec, KeyStyle};
use rustic_calc_app::engine::{Mode, StatsState, parse_number};
use rustic_calc_app::i18n::{self, Lang};
use rustic_calc_app::keypad::{ArithmeticSession, ProgrammerSession, apply_statistics};

pub(super) struct Calculator {
    standard: ArithmeticSession,
    scientific: ArithmeticSession,
    programmer: ProgrammerSession,
    stats: StatsState,
    sidebar: StatsState,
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
            sidebar: StatsState::new(),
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
            _ if classic::has_sidebar(mode) => {
                let current = self.sidebar.current_value();
                apply_statistics(action, lang, &mut self.sidebar, &mut self.memory, current);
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

    pub(super) fn history(&self, mode: Mode) -> &[String] {
        match mode {
            Mode::Standard => self.standard.history(),
            Mode::Scientific => self.scientific.history(),
            Mode::Statistics => &self.stats.history,
            Mode::Programmer => &self.programmer.state.history,
            _ if classic::has_sidebar(mode) => &self.sidebar.history,
            _ => &[],
        }
    }

    fn readout(&self, mode: Mode, lang: Lang, grouping: bool, ui: Ui) -> El {
        let (expression, error) = match mode {
            Mode::Standard => (
                self.standard.expression(grouping),
                self.standard.engine.has_error(),
            ),
            Mode::Scientific => (
                self.scientific.expression(grouping),
                self.scientific.engine.has_error(),
            ),
            Mode::Programmer => (
                self.programmer.state.expression(),
                self.programmer.state.error.is_some(),
            ),
            _ => unreachable!(),
        };
        let value = self.display(mode, lang, grouping);
        let width = ui.width - 2.0 * (MARGIN + PAD_DISPLAY);
        let mut display = ui.display(DISPLAY_H);
        if !expression.is_empty() {
            display = display.child(
                row()
                    .absolute(PAD_DISPLAY, PAD_DISPLAY)
                    .w(width)
                    .h(EXPRESSION_H)
                    .center_y()
                    .child(
                        text(expression)
                            .font(Ui::font(FONT_SMALL))
                            .color(Ui::color(ui.palette.muted))
                            .truncate(),
                    ),
            );
        }
        // Split a long binary result at the same group boundary as Win32.
        if mode == Mode::Programmer
            && self.programmer.state.base == 2
            && Ui::measure(&value, FONT_DISPLAY_SMALL) > width
        {
            let groups: Vec<_> = value.split_whitespace().collect();
            let split = groups.len().saturating_sub(8);
            let line = (DISPLAY_H - 2.0 * PAD_DISPLAY - EXPRESSION_H) / 2.0;
            return display
                .justify_end()
                .py(PAD_DISPLAY)
                .child(
                    ui.result(
                        "result-high",
                        &groups[..split].join(" "),
                        error,
                        FONT_DISPLAY_SMALL,
                    )
                    .h(line),
                )
                .child(
                    ui.result(
                        "result",
                        &groups[split..].join(" "),
                        error,
                        FONT_DISPLAY_SMALL,
                    )
                    .h(line),
                );
        }
        display.child(ui.fitted_result(&value, error, width))
    }

    pub(super) fn sidebar(&self, mode: Mode, lang: Lang, ui: Ui) -> El {
        let t = lang.text();
        let stats = if mode == Mode::Statistics {
            &self.stats
        } else {
            &self.sidebar
        };
        let caption = |label: &str| {
            text(label)
                .font(Ui::font(FONT_SMALL))
                .color(Ui::color(ui.palette.muted))
        };
        let mut panel = ui
            .panel()
            .key("history-panel")
            .grow(1.0)
            .min_h(0.0)
            .child(caption(t.running_history).h(HISTORY_TOP - PAD_PANEL));
        let mut lines = col().grow(1.0).min_h(0.0).clip_y();
        // Preserve the footer and show only complete entries, including the latest result.
        let history_h =
            ui.height - ui.menu_height - 2.0 * (MARGIN + GAP) - SIDEBAR_DISPLAY_H - KEYPAD_H;
        let capacity = ((history_h - HISTORY_TOP - HISTORY_BOTTOM + HISTORY_LINE_STEP
            - HISTORY_LINE_H)
            / HISTORY_LINE_STEP)
            .floor() as usize;
        let result = (capacity > 0 && !stats.result_text.is_empty()).then_some(&stats.result_text);
        let visible = capacity
            .saturating_sub(usize::from(result.is_some()))
            .min(HISTORY_VISIBLE);
        let recent = stats.history.iter().rev().take(visible).rev();
        for line in recent.chain(result) {
            lines = lines.child(
                text(line)
                    .font(Ui::font(FONT_SMALL))
                    .color(Ui::color(ui.palette.text))
                    .h(HISTORY_LINE_STEP)
                    .truncate()
                    .selectable(true),
            );
        }
        panel = panel.child(lines);
        if mode == Mode::Statistics {
            panel = panel
                .child(caption(&format!("{} = {}", t.count, stats.count())).h(HISTORY_FOOTER_H));
        }
        let value = i18n::runtime_error(lang, &stats.display());
        col()
            .key("statistics")
            .w(SIDEBAR_W)
            .gap(GAP)
            .child(panel)
            .child(ui.display(SIDEBAR_DISPLAY_H).child(ui.fitted_result(
                &value,
                stats.error.is_some(),
                SIDEBAR_W - 2.0 * PAD_DISPLAY,
            )))
            .child(self.grid(
                "stats",
                &self.statistics_keys,
                KEYPAD_COLS,
                KEYPAD_ROWS,
                lang,
                ui,
            ))
    }

    pub(super) fn view(&self, mode: Mode, lang: Lang, grouping: bool, ui: Ui) -> El {
        if mode == Mode::Statistics {
            return row()
                .grow(1.0)
                .justify_center()
                .child(self.sidebar(mode, lang, ui));
        }
        let body = col()
            .grow(1.0)
            .min_w(0.0)
            .gap(GAP)
            .child(self.readout(mode, lang, grouping, ui));
        let outgoing = ui
            .slide_from
            .filter(|m| mode == Mode::Standard && matches!(m, Mode::Programmer | Mode::Scientific));
        let strip = |child: El, h: f32| {
            if ui.slide_from.is_none() {
                return child;
            }
            let width = if mode == Mode::Standard && outgoing.is_none() {
                KEYPAD_W
            } else {
                WIDE_CONTENT_W
            };
            let compact = classic::client_size(Mode::Standard, ui.scale).0;
            let inset = classic::slide::keypad_right_inset(ui.width, compact)
                .max((ui.width - WIDE_CONTENT_W) * 0.5);
            let x = ui.width - MARGIN - width - inset;
            el().h(h).clip_x().child(child.absolute(x, 0.0).w(width))
        };
        let row_keys = || row().gap(COLUMN_GAP).justify_center().h(KEYPAD_H);
        let programmer = || {
            row_keys().child(self.selectors(lang, ui)).child(self.grid(
                "prog",
                &self.programmer_keys,
                KEYPAD_COLS_WIDE,
                KEYPAD_ROWS,
                lang,
                ui,
            ))
        };
        if mode == Mode::Programmer {
            return body
                .child(strip(self.bits(ui), PROGRAMMER_BITS_H))
                .child(strip(programmer(), KEYPAD_H));
        }
        let mut keys = row_keys();
        // Keep only the outgoing functions visible as the window closes.
        // They are inert; the new numeric grid is live from the first frame.
        if outgoing == Some(Mode::Programmer) {
            // The dividing gap is inside the eight-column programmer grid.
            keys = keys.gap(KEY_GAP).child(
                el().inert()
                    .clip_x()
                    .w(WIDE_CONTENT_W - KEYPAD_W - KEY_GAP)
                    .h(KEYPAD_H)
                    .child(programmer().absolute(0.0, 0.0).w(WIDE_CONTENT_W)),
            );
        }
        if mode == Mode::Scientific || outgoing == Some(Mode::Scientific) {
            let t = lang.text();
            let mut angles = ui.panel().h(KEYPAD_H - SCIENTIFIC_GRID_H - GAP_TIGHT);
            let mut choices = row().grow(1.0).gap(SELECTOR_GAP);
            for (id, (angle, label)) in ["degrees", "radians", "grads"]
                .into_iter()
                .zip(classic::angles(t))
            {
                choices = choices.child(
                    ui.selector(id, label, angle == self.scientific.angle, move |s| {
                        s.apply(Action::SetAngle(angle))
                    })
                    .w(0.0),
                );
            }
            angles = angles.child(choices);
            let functions = col()
                .w(KEYPAD_W)
                .gap(GAP_TIGHT)
                .child(angles)
                .child(self.grid(
                    "sci",
                    &self.scientific_keys,
                    KEYPAD_COLS,
                    SCIENTIFIC_ROWS,
                    lang,
                    ui,
                ));
            keys = keys.child(if outgoing.is_some() {
                functions.inert()
            } else {
                functions
            });
        }
        body.child(strip(
            keys.child(self.grid(
                "key",
                &self.standard_keys,
                KEYPAD_COLS,
                KEYPAD_ROWS,
                lang,
                ui,
            )),
            KEYPAD_H,
        ))
    }

    fn selectors(&self, lang: Lang, ui: Ui) -> El {
        let t = lang.text();
        let state = &self.programmer.state;
        let panel = |title: &str| {
            ui.panel()
                .h((KEYPAD_H - GAP_BLOCK) * 0.5)
                .gap(SELECTOR_GAP)
                .child(
                    text(title)
                        .h(FIELD_LABEL_H)
                        .font(Ui::font(FONT_BODY))
                        .color(Ui::color(ui.palette.muted)),
                )
        };
        let mut bases = panel(t.base);
        let mut words = panel(t.word_size);
        for (base, label) in classic::bases(t) {
            bases = bases.child(ui.selector(
                &format!("base-{base}"),
                label,
                state.base == base,
                move |s| s.apply(Action::ProgBase(base)),
            ));
        }
        for (word, label) in classic::words(t) {
            words = words.child(ui.selector(
                &format!("word-{word}"),
                label,
                state.word == word,
                move |s| s.apply(Action::ProgWord(word)),
            ));
        }
        col()
            .w(PROGRAMMER_BASE_W)
            .gap(GAP_BLOCK)
            .child(bases)
            .child(words)
    }

    fn bits(&self, ui: Ui) -> El {
        let state = &self.programmer.state;
        let p = ui.palette;
        let edge = |bit: u32| {
            text(bit.to_string())
                .font(Ui::font(FONT_SMALL))
                .color(Ui::color(p.muted))
        };
        let mut bits = ui
            .display(PROGRAMMER_BITS_H)
            .key("bits")
            .px(BIT_GLYPH_INSET)
            .gap(BIT_ROW_GAP);
        for start in [32, 0] {
            let mut line = row()
                .h(BIT_CELL_H)
                .center_y()
                .child(row().w(BIT_EDGE_LABEL_W).child(edge(start + 31)));
            for group in (0..4).rev() {
                if group != 3 {
                    line = line.child(
                        el().w(BIT_GROUP_GAP).center().child(
                            el().w(1.0)
                                .h(BIT_CELL_H - 2.0 * GAP_HAIRLINE)
                                .fill(Ui::color(p.panel_border)),
                        ),
                    );
                }
                for offset in (0..8).rev() {
                    let bit = start + group * 8 + offset;
                    let mut cell = el()
                        .key(format!("bit-{bit}"))
                        .grow(1.0)
                        .w(0.0)
                        .h(BIT_CELL_H)
                        .center();
                    if bit < u32::from(state.word) {
                        let on = state.value & (1u64 << bit) != 0;
                        cell = cell
                            .role("switch")
                            .label(format!("2^{bit}"))
                            .checked(on)
                            .focusable(true)
                            .focus_ring(1.0, 0.0, Ui::color(p.control_focus_border))
                            .hover_group_pointer()
                            .hover_fill(Ui::color(p.selection_bg))
                            .on_press(move |s: &mut State| s.apply(Action::ProgBit(bit)))
                            .child(
                                text(if on { "1" } else { "0" })
                                    .font(Ui::font(FONT_SMALL))
                                    .color(Ui::color(if on { p.bit_on } else { p.bit_off }))
                                    .group_color(Ui::color(p.selection_text)),
                            );
                    }
                    line = line.child(cell);
                }
            }
            bits =
                bits.child(line.child(row().w(BIT_EDGE_LABEL_W).justify_end().child(edge(start))));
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
            .w(if cols == KEYPAD_COLS_WIDE {
                KEYPAD_WIDE_W
            } else {
                KEYPAD_W
            })
            .h(if rows == SCIENTIFIC_ROWS {
                SCIENTIFIC_GRID_H
            } else {
                KEYPAD_H
            })
            .grid_columns(&tracks[..cols])
            .grid_rows(&tracks[..rows]);
        for (i, (spec, slot)) in keys
            .iter()
            .zip(classic::key_placements(keys, cols, rows))
            .enumerate()
        {
            if spec.style == KeyStyle::Blank {
                continue;
            }
            let label = match spec.action {
                Action::StatsAdd => lang.text().stats_add,
                _ => spec.label,
            };
            let enabled = if name == "prog" {
                classic::programmer_key_enabled(spec, self.programmer.state.base)
            } else {
                spec.enabled
            };
            let active = matches!(spec.action, Action::Inv) && self.scientific.inv;
            let mut button = ui
                .key(
                    &format!("{name}-{i}"),
                    label,
                    spec.style,
                    enabled,
                    active,
                    false,
                )
                .grid_place(slot.col, spec.span_x, slot.row, spec.span_y);
            if enabled {
                let action = spec.action;
                button = button
                    .on_press(move |s: &mut State| s.calculator.apply(s.mode, s.lang, action));
            }
            grid = grid.child(button);
        }
        grid
    }
}

impl Ui {
    fn display(self, height: f32) -> El {
        col()
            .key("readout")
            .h(height)
            .px(PAD_DISPLAY)
            .radius(RADIUS_CONTROL)
            .fill(Self::color(self.palette.display_bg))
            .border(1.0, Self::color(self.palette.border))
            .justify_center()
    }

    fn fitted_result(self, value: &str, error: bool, width: f32) -> El {
        let size = [FONT_DISPLAY, FONT_DISPLAY_MID]
            .into_iter()
            .find(|&size| Self::measure(value, size) <= width)
            .unwrap_or(FONT_DISPLAY_SMALL);
        self.result("result", value, error, size)
    }

    fn result(self, key: &str, value: &str, error: bool, size: i32) -> El {
        let p = self.palette;
        row().justify_end().center_y().child(
            text(value)
                .key(key)
                .color(Self::color(if error { p.error } else { p.text }))
                .font(Self::font(size))
                .truncate_head()
                .selectable(true),
        )
    }
}
