//! Native GPUI rendering of the shared Win32 calculator controls.
use super::*;
use metrics::*;

pub(super) fn tint(value: u32) -> gpui::Hsla {
    rgb(color::to_rgb(value)).into()
}

pub(super) fn text_width(window: &Window, text: &str, font_size: i32) -> f32 {
    if text.is_empty() {
        return 0.;
    }
    let mut run = window.text_style().to_run(text.len());
    // Measurement happens before the root's inherited style is installed.
    run.font = gpui::font(FONT_FAMILY);
    let scale = dp(1.).to_pixels(window.rem_size());
    let line = window
        .text_system()
        .layout_line(text, scale * font_size as f32, &[run], None);
    line.width / scale
}

pub(super) fn fit_font(window: &Window, text: &str, width_dp: f32, fonts: &[i32]) -> Pixels {
    let mut chosen = FONT_DISPLAY_SMALL as f32;
    for &font in fonts {
        let measured = text_width(window, text, font);
        if measured <= width_dp {
            return dp(font as f32).to_pixels(window.rem_size());
        }
        // Keep every digit available even when the smallest preset overflows.
        chosen = font as f32 * width_dp.max(1.) / measured.max(1.);
    }
    dp(chosen).to_pixels(window.rem_size())
}

pub(super) fn classic_button(
    label: impl Into<gpui::SharedString>,
    style: KeyStyle,
    enabled: bool,
    primary: bool,
    p: &'static Palette,
) -> gpui::Div {
    let label = label.into();
    let face = classic::key_face(p, style, enabled, false, false, primary);
    let hot = classic::key_face(p, style, enabled, false, true, primary);
    let font = classic::key_font(&label);
    div()
        .group("classic-button")
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .rounded(dp(RADIUS_CONTROL))
        .border_1()
        .border_color(tint(face.border))
        .bg(tint(face.fill))
        .text_color(tint(face.text))
        .text_size(dp(font as f32))
        .when_some(face.gloss, |button, gloss| {
            let shine = div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(dp(GLOSS_H))
                .rounded(dp(RADIUS_GLOSS))
                .bg(tint(gloss))
                .group_hover("classic-button", |s| s.invisible());
            if style == KeyStyle::Equals {
                // Keep the bevel down even if a held pointer leaves the key.
                button.child(
                    shine
                        .id("gloss")
                        .group_active("classic-button", |s| s.invisible()),
                )
            } else {
                button.child(shine)
            }
        })
        .when(enabled, |button| {
            button.hover(|s| s.bg(tint(hot.fill)).border_color(tint(hot.border)))
        })
        .child(label)
}

fn keypad(
    id: &'static str,
    keys: Vec<KeySpec>,
    columns: usize,
    rows: usize,
    invert: bool,
    p: &'static Palette,
    cx: &mut Context<GpuiCalc>,
) -> gpui::Div {
    let slots = classic::key_placements(&keys, columns, rows);
    let step_x = KEY_CELL_W + KEY_GAP;
    let step_y = KEY_CELL_H + KEY_GAP;
    let mut grid = div()
        .relative()
        .flex_shrink_0()
        .w(dp(columns as f32 * step_x - KEY_GAP))
        .h(dp(rows as f32 * step_y - KEY_GAP));
    for (index, (key, slot)) in keys.iter().zip(slots).enumerate() {
        if key.style == KeyStyle::Blank {
            continue;
        }
        let action = key.action;
        let active = invert && matches!(action, Action::Inv);
        let pressed = classic::key_face(p, key.style, key.enabled, true, false, false);
        let button = classic_button(key.label, key.style, key.enabled, active, p)
            .id((id, index))
            .absolute()
            .left(dp(slot.col as f32 * step_x))
            .top(dp(slot.row as f32 * step_y))
            .w(dp(key.span_x as f32 * step_x - KEY_GAP))
            .h(dp(key.span_y as f32 * step_y - KEY_GAP))
            .when(active, |s| s.bg(tint(pressed.fill)))
            .when(key.enabled, |button| {
                button
                    .active(|s| {
                        // Centering halves the top inset. Only the label moves.
                        s.bg(tint(pressed.fill))
                            .border_color(tint(pressed.border))
                            .pt(dp(2. * pressed.offset_y))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply(action);
                        cx.notify();
                    }))
            });
        grid = grid.child(button);
    }
    grid
}

fn panel(p: &'static Palette) -> gpui::Div {
    div()
        .bg(tint(p.panel))
        .rounded(dp(RADIUS_PANEL))
        .border_1()
        .border_color(tint(p.panel_border))
        .p(dp(PAD_PANEL - 1.))
}

fn readout(p: &'static Palette) -> gpui::Div {
    div()
        .bg(tint(p.display_bg))
        .rounded(dp(RADIUS_CONTROL))
        .border_1()
        .border_color(tint(p.border))
        .w_full()
        .flex_shrink_0()
}

fn binary_lines(text: &str) -> Option<[String; 2]> {
    let groups: Vec<_> = text.split_whitespace().collect();
    if groups.len() <= 8 {
        return None;
    }
    let split = groups.len() - 8;
    Some([groups[..split].join(" "), groups[split..].join(" ")])
}

fn display(
    text: String,
    expression: String,
    error: bool,
    binary: bool,
    width: f32,
    height: f32,
    p: &'static Palette,
    window: &Window,
) -> gpui::Div {
    let available = width - 2. * PAD_DISPLAY;
    let split = if binary && text_width(window, &text, FONT_DISPLAY_SMALL) > available {
        binary_lines(&text)
    } else {
        None
    };
    let mut body = readout(p)
        .h(dp(height))
        .flex()
        .justify_end()
        .items_center()
        .px(dp(PAD_DISPLAY - 1.))
        .overflow_hidden();
    if !expression.is_empty() {
        body = body.child(
            div()
                .absolute()
                .top(dp(PAD_DISPLAY - 1.))
                .left(dp(PAD_DISPLAY - 1.))
                .right(dp(PAD_DISPLAY - 1.))
                .line_height(dp(EXPRESSION_H))
                .text_size(dp(FONT_SMALL as f32))
                .text_color(tint(p.muted))
                .truncate()
                .child(expression),
        );
    }
    // A non-wrapping text run may measure only the glyphs. Anchor the
    // container at the right edge and align each binary row independently.
    let value = div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_end()
        .whitespace_nowrap()
        .text_color(tint(if error { p.error } else { p.text }));
    if let Some(lines) = split {
        let line_h = (height - PAD_DISPLAY * 2. - EXPRESSION_H) / 2.;
        body.child(
            value
                .mt(dp(EXPRESSION_H))
                .text_size(dp(FONT_DISPLAY_SMALL as f32))
                .line_height(dp(line_h))
                .children(lines),
        )
    } else {
        let font = fit_font(
            window,
            &text,
            available,
            &[FONT_DISPLAY, FONT_DISPLAY_MID, FONT_DISPLAY_SMALL],
        );
        body.child(value.text_size(font).line_height(font * 1.15).child(text))
    }
}

fn selector(
    id: &'static str,
    title: Option<&'static str>,
    choices: &[(&'static str, Action, bool)],
    p: &'static Palette,
    cx: &mut Context<GpuiCalc>,
) -> gpui::Div {
    let mut group = panel(p).flex().gap(dp(SELECTOR_GAP));
    if let Some(title) = title {
        group = group.flex_col().flex_1().child(
            div()
                .h(dp(FIELD_LABEL_H))
                .text_color(tint(p.muted))
                .child(title),
        );
    } else {
        group = group.h(dp(KEYPAD_H - SCIENTIFIC_GRID_H - GAP_TIGHT));
    }
    for (index, &(label, action, selected)) in choices.iter().enumerate() {
        group = group.child(
            div()
                .id((id, index))
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .rounded(dp(RADIUS_ITEM))
                .when(selected, |s| {
                    s.bg(tint(p.selection_bg))
                        .border_1()
                        .border_color(tint(p.border))
                        .text_color(tint(p.selection_text))
                })
                .hover(|s| {
                    s.bg(tint(p.selection_bg))
                        .text_color(tint(p.selection_text))
                })
                .active(|s| s.bg(tint(p.key_pressed)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.apply(action);
                    cx.notify();
                })),
        );
    }
    group
}

fn programmer_keys(base: u8) -> Vec<KeySpec> {
    let mut keys = actions::programmer_keys();
    for key in &mut keys {
        key.enabled = classic::programmer_key_enabled(key, base);
    }
    keys
}

impl GpuiCalc {
    fn bit_panel(&self, p: &'static Palette, cx: &mut Context<Self>) -> gpui::Div {
        let prog = &self.programmer.state;
        let mut bits = readout(p)
            .h(dp(PROGRAMMER_BITS_H))
            .flex()
            .flex_col()
            .justify_center()
            .gap(dp(BIT_ROW_GAP))
            .px(dp(BIT_GLYPH_INSET - 1.))
            .text_size(dp(FONT_SMALL as f32))
            .text_color(tint(p.muted));
        for high in [63u32, 31] {
            let mut row = div()
                .flex()
                .items_center()
                .h(dp(BIT_CELL_H))
                .child(div().w(dp(BIT_EDGE_LABEL_W)).child(high.to_string()));
            for offset in 0..32 {
                if offset > 0 && offset % 8 == 0 {
                    row = row.child(
                        div().w(dp(BIT_GROUP_GAP)).flex().justify_center().child(
                            div()
                                .h(dp(BIT_CELL_H - GAP_TIGHT))
                                .w(px(1.))
                                .bg(tint(p.panel_border)),
                        ),
                    );
                }
                let bit = high - offset;
                let on = prog.value & (1u64 << bit) != 0;
                row = row.child(
                    div()
                        .flex_1()
                        .h_full()
                        .flex()
                        .justify_center()
                        .items_center()
                        .when(bit < u32::from(prog.word), |cell| {
                            cell.text_color(tint(if on { p.bit_on } else { p.bit_off }))
                                .rounded(dp(RADIUS_GLOSS))
                                .hover(|s| {
                                    s.bg(tint(p.selection_bg))
                                        .text_color(tint(p.selection_text))
                                })
                                .child(if on { "1" } else { "0" })
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        this.apply(Action::ProgBit(bit));
                                        cx.notify();
                                    }),
                                )
                        }),
                );
            }
            bits = bits.child(
                row.child(
                    div()
                        .w(dp(BIT_EDGE_LABEL_W))
                        .text_right()
                        .child((high - 31).to_string()),
                ),
            );
        }
        bits
    }

    fn program_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.lang.text();
        let base = self.programmer.state.base;
        let word = self.programmer.state.word;
        let bases = classic::bases(t).map(|(n, label)| (label, Action::ProgBase(n), n == base));
        let words = classic::words(t).map(|(n, label)| (label, Action::ProgWord(n), n == word));
        div()
            .flex()
            .gap(dp(COLUMN_GAP))
            .child(
                div()
                    .w(dp(PROGRAMMER_BASE_W))
                    .h(dp(KEYPAD_H))
                    .flex()
                    .flex_col()
                    .gap(dp(GAP_BLOCK))
                    .child(selector("base", Some(t.base), &bases, p, cx))
                    .child(selector("word", Some(t.word_size), &words, p, cx)),
            )
            .child(keypad(
                "programmer",
                programmer_keys(base),
                KEYPAD_COLS_WIDE,
                KEYPAD_ROWS,
                false,
                p,
                cx,
            ))
    }

    fn scientific_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> gpui::Div {
        let t = self.lang.text();
        let session = &self.arithmetic[arithmetic_index(Mode::Scientific).unwrap()];
        let angles = classic::angles(t)
            .map(|(mode, label)| (label, Action::SetAngle(mode), session.angle == mode));
        div()
            .flex()
            .flex_col()
            .gap(dp(GAP_TIGHT))
            .child(selector("angle", None, &angles, p, cx))
            .child(keypad(
                "scientific",
                actions::scientific_keys(),
                KEYPAD_COLS,
                SCIENTIFIC_ROWS,
                session.inv,
                p,
                cx,
            ))
    }

    fn calculator_keys(
        &self,
        width: f32,
        p: &'static Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let keys = if self.mode == Mode::Programmer {
            self.program_controls(p, cx)
        } else {
            let mut row = div().flex().justify_center().gap(dp(COLUMN_GAP));
            if self.mode == Mode::Scientific {
                row = row.child(self.scientific_controls(p, cx));
            } else if let Some(slide) = self.slide {
                // Mask the outgoing functions during collapse. Standard keys
                // are already live, including the decimal point.
                let outgoing = match slide.from {
                    Mode::Scientific => Some((self.scientific_controls(p, cx), COLUMN_GAP)),
                    // A–F border the digit keys within the same eight-column grid.
                    Mode::Programmer => {
                        Some((self.program_controls(p, cx).w(dp(WIDE_CONTENT_W)), KEY_GAP))
                    }
                    _ => None,
                };
                if let Some((extra, gap)) = outgoing {
                    row = row.gap(dp(gap)).child(
                        div()
                            .relative()
                            .w(dp(WIDE_CONTENT_W - KEYPAD_W - gap))
                            .overflow_hidden()
                            .child(extra)
                            .child(div().absolute().top_0().left_0().size_full().occlude()),
                    );
                }
            }
            row.child(keypad(
                "standard",
                actions::standard_keys(),
                KEYPAD_COLS,
                KEYPAD_ROWS,
                false,
                p,
                cx,
            ))
        };
        let Some(slide) = self.slide else {
            return keys;
        };
        let compact = classic::client_size(
            Mode::Standard,
            content_scale::physical_scale(window.scale_factor()),
        )
        .0;
        let inset = (classic::slide::keypad_right_inset(width + 2. * MARGIN, compact) - MARGIN)
            .min((width - KEYPAD_W) / 2.);
        let wide = |mode| matches!(mode, Mode::Scientific | Mode::Programmer);
        let row_width = if wide(self.mode) || wide(slide.from) {
            WIDE_CONTENT_W
        } else {
            KEYPAD_W
        };
        // Only the readout stretches. Reveal fixed-size columns from
        // the left while the numeric keypad travels with the right edge.
        div()
            .relative()
            .mx(dp(inset))
            .h(dp(KEYPAD_H))
            .flex_shrink_0()
            .overflow_hidden()
            .child(keys.absolute().right_0().w(dp(row_width)))
    }

    pub(super) fn render_calculator(
        &self,
        width: f32,
        p: &'static Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let column = div().flex().flex_col().w_full().gap(dp(GAP));
        let keys = self.calculator_keys(width, p, window, cx);
        if self.mode == Mode::Programmer {
            let prog = &self.programmer.state;
            return column
                .child(display(
                    self.result_text(),
                    prog.expression(),
                    prog.error.is_some(),
                    prog.base == 2,
                    width,
                    DISPLAY_H,
                    p,
                    window,
                ))
                .child(self.bit_panel(p, cx))
                .child(keys);
        }
        let index = arithmetic_index(self.mode).expect("arithmetic mode has a session");
        let session = &self.arithmetic[index];
        column
            .child(display(
                self.result_text(),
                session.expression(self.grouping),
                session.engine.has_error(),
                false,
                width,
                DISPLAY_H,
                p,
                window,
            ))
            .child(keys)
    }

    pub(super) fn render_sidebar(
        &self,
        stats: &StatsState,
        show_count: bool,
        p: &'static Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let t = self.lang.text();
        let lines = stats
            .history
            .iter()
            .rev()
            .take(HISTORY_VISIBLE)
            .rev()
            .chain((!stats.result_text.is_empty()).then_some(&stats.result_text));
        let history = panel(p)
            .w_full()
            .flex_1()
            .text_size(dp(FONT_SMALL as f32))
            .child(
                div()
                    .text_color(tint(p.muted))
                    .line_height(dp(HISTORY_TITLE_H))
                    .child(t.running_history),
            )
            .child(
                div()
                    .id("side-history")
                    .absolute()
                    .top(dp(HISTORY_TOP))
                    .bottom(dp(HISTORY_BOTTOM))
                    .left(dp(PAD_PANEL - 1.))
                    .right(dp(PAD_PANEL - 1.))
                    .overflow_y_scroll()
                    .children(lines.map(|line| {
                        div()
                            .line_height(dp(HISTORY_LINE_STEP))
                            .truncate()
                            .child(line.clone())
                    })),
            )
            .when(show_count, |s| {
                s.child(
                    div()
                        .absolute()
                        .left(dp(PAD_PANEL - 1.))
                        .bottom(dp(PAD_PANEL - 1.))
                        .text_color(tint(p.muted))
                        .line_height(dp(HISTORY_FOOTER_H))
                        .child(format!("{} = {}", t.count, stats.count())),
                )
            });
        div()
            .w(dp(SIDEBAR_W))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(dp(GAP))
            .child(history)
            .child(display(
                stats.display(),
                String::new(),
                stats.error.is_some(),
                false,
                SIDEBAR_W,
                SIDEBAR_DISPLAY_H,
                p,
                window,
            ))
            .child(keypad(
                "statistics",
                actions::stats_keys(t.stats_add),
                KEYPAD_COLS,
                KEYPAD_ROWS,
                false,
                p,
                cx,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programmer_disables_illegal_digits_after_base_change() {
        for base in [2, 8, 10, 16] {
            let keys = programmer_keys(base);
            assert_eq!(
                keys.iter()
                    .filter(|key| key.enabled && matches!(key.action, Action::ProgDigit(_)))
                    .count(),
                usize::from(base)
            );
        }
    }

    #[test]
    fn long_binary_readouts_keep_the_low_eight_groups_together() {
        assert_eq!(binary_lines("1010 0011"), None);
        let bits = "1010 0000 0000 0000 0000 0000 0000 0000 0001";
        assert_eq!(
            binary_lines(bits).unwrap(),
            ["1010", "0000 0000 0000 0000 0000 0000 0000 0001"]
        );
    }
}
