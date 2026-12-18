use crate::actions::{programmer_keys, Action};
use crate::engine::{Mode, ProgrammerState};
use crate::ui::{classic, metrics, Rect, TextAlign, Ui};
use rustic_calc_app::keypad::{action_for_char, action_for_key, ProgrammerSession};

use super::{keypad_key, Shared, View};

const BIT_PANEL_H: f32 = metrics::PROGRAMMER_BITS_H;

const BASE_PANEL_W: f32 = metrics::PROGRAMMER_BASE_W;
const COLUMN_GAP: f32 = metrics::COLUMN_GAP;

fn selector_layout(panel: Rect, scale: f32) -> (Rect, Vec<Rect>) {
    let s = |v: f32| crate::ui::dpi::dp_to_px(v, scale);
    let inner = panel.inset(s(metrics::PAD_PANEL));
    let title = Rect::new(inner.x, inner.y, inner.w, s(metrics::FIELD_LABEL_H));
    let gap = s(metrics::SELECTOR_GAP);
    let top = title.bottom() + gap;
    let available = inner.bottom() - top - gap * 3;
    let rows = (0..4)
        .map(|i| {
            let start = available * i / 4;
            let end = available * (i + 1) / 4;
            Rect::new(inner.x, top + start + gap * i, inner.w, end - start)
        })
        .collect();
    (title, rows)
}

pub struct ProgrammerView {
    session: ProgrammerSession,
}

impl ProgrammerView {
    pub fn new() -> Self {
        Self {
            session: ProgrammerSession::new(),
        }
    }

    fn bit_panel(ui: &mut Ui, rect: Rect, prog: &ProgrammerState) {
        ui.surface(
            rect,
            ui.s(metrics::RADIUS_CONTROL),
            ui.palette.display_bg,
            ui.palette.border,
        );

        let rows = 2u32;
        let per_row = 32u32;
        let groups = (per_row / 8) as i32;

        let cell_h = ui.s(metrics::BIT_CELL_H);
        let row_gap = ui.s(metrics::BIT_ROW_GAP);
        let block_h = rows as i32 * cell_h + (rows as i32 - 1) * row_gap;
        let top = rect.y + (rect.h - block_h) / 2;

        let pad = ui.s(metrics::BIT_GLYPH_INSET);
        let edge_w = ui.s(metrics::BIT_EDGE_LABEL_W);
        let edge_pad = ui.s(metrics::BIT_EDGE_PAD);
        let group_gap = ui.s(metrics::BIT_GROUP_GAP);
        let bit_x = rect.x + pad + edge_w;
        let bit_w = rect.w - (pad + edge_w) * 2;
        let full_cell = (bit_w - (groups - 1) * group_gap) / per_row as i32;
        let cell_w = full_cell.max(1);
        let row_w = per_row as i32 * cell_w + (groups - 1) * group_gap;
        let start_x = bit_x + (bit_w - row_w) / 2;
        let active_bits = prog.word as u32;

        for row in 0..rows {
            let high = 63 - row * per_row;
            let low = high + 1 - per_row;
            let y = top + row as i32 * (cell_h + row_gap);
            let label_w = edge_w - edge_pad;
            ui.text(
                Rect::new(rect.x + pad, y, label_w, cell_h),
                &high.to_string(),
                ui.fonts.small,
                ui.palette.muted,
                TextAlign::Left,
            );
            ui.text(
                Rect::new(rect.right() - pad - label_w, y, label_w, cell_h),
                &low.to_string(),
                ui.fonts.small,
                ui.palette.muted,
                TextAlign::Right,
            );

            for i in 0..per_row {
                let group = (i / 8) as i32;
                let in_group = (i % 8) as i32;
                let x = start_x + group * (8 * cell_w + group_gap) + in_group * cell_w;
                let bit = high - i;
                let cell = Rect::new(x, y, cell_w, cell_h);
                if bit >= active_bits {
                    continue;
                }
                let on = (prog.value >> bit) & 1 == 1;
                ui.bit(cell, on, bit);
            }

            for group in 1..groups {
                let x = start_x + group * 8 * cell_w + (group - 1) * group_gap + group_gap / 2;
                let inset = ui.s(2.0);
                ui.canvas
                    .vline(x, y + inset, y + cell_h - inset, ui.palette.panel_border);
            }
        }
    }

    fn paint_keys(&self, ui: &mut Ui, shared: &Shared, numeric: Rect, extras_only: bool) {
        let top = numeric.y;
        let prog = &self.session.state;
        let t = shared.text();
        let group_gap = ui.s(metrics::GAP_BLOCK);
        let group_h = (ui.s(metrics::KEYPAD_H) - group_gap) / 2;
        let left = numeric.x - numeric.w - ui.s(COLUMN_GAP);
        let base = Rect::new(left, top, ui.s(BASE_PANEL_W), group_h);
        ui.panel(base);
        let (title, rows) = selector_layout(base, shared.scale);
        ui.form_label(title, t.base);
        for (cell, (base_value, label)) in rows.into_iter().zip(classic::bases(t)) {
            ui.selector_item(
                cell,
                label,
                Action::ProgBase(base_value),
                prog.base == base_value,
            );
        }

        let word_panel = Rect::new(
            base.x,
            base.bottom() + group_gap,
            base.w,
            top + ui.s(metrics::KEYPAD_H) - base.bottom() - group_gap,
        );
        ui.panel(word_panel);
        let (title, rows) = selector_layout(word_panel, shared.scale);
        ui.form_label(title, t.word_size);
        for (cell, (word, label)) in rows.into_iter().zip(classic::words(t)) {
            ui.selector_item(cell, label, Action::ProgWord(word), prog.word == word);
        }

        let key_x = base.right() + ui.s(COLUMN_GAP);
        let key_w = numeric.right() - key_x;
        let mut keys = programmer_keys();
        for key in &mut keys {
            key.enabled = classic::programmer_key_enabled(key, prog.base);
        }
        if extras_only {
            let slots = classic::key_slots(&keys, metrics::KEYPAD_COLS_WIDE, metrics::KEYPAD_ROWS);
            for (key, slot) in keys.iter_mut().zip(slots) {
                if slot.col >= metrics::KEYPAD_COLS_WIDE - metrics::KEYPAD_COLS {
                    key.style = crate::actions::KeyStyle::Blank;
                }
            }
        }
        ui.keypad(
            Rect::new(key_x, top, key_w, ui.s(metrics::KEYPAD_H)),
            &keys,
            metrics::KEYPAD_COLS_WIDE,
            metrics::KEYPAD_ROWS,
            ui.s(metrics::GAP_KEYPAD),
        );
    }
}

impl View for ProgrammerView {
    fn mode(&self) -> Mode {
        Mode::Programmer
    }

    fn on_enter(&mut self, _shared: &mut Shared) {}

    fn paint(&mut self, ui: &mut Ui, shared: &mut Shared) {
        let client = shared.keypad_client();
        let m = ui.s(metrics::MARGIN);
        let gap = ui.s(metrics::GAP);
        let display = shared.calculator_display();
        let text = self.display(shared);
        let prog = &self.session.state;
        let expression = prog.expression();
        let inner = display.inset(ui.s(metrics::PAD_DISPLAY));
        if prog.base == 2 && ui.canvas.measure(&text, ui.fonts.display_small) > inner.w {
            ui.surface(
                display,
                ui.s(metrics::RADIUS_CONTROL),
                ui.palette.display_bg,
                ui.palette.border,
            );
            if !expression.is_empty() {
                ui.caption(
                    Rect::new(inner.x, inner.y, inner.w, ui.s(metrics::EXPRESSION_H)),
                    &expression,
                );
            }
            let groups: Vec<&str> = text.split_whitespace().collect();
            let split = groups.len().saturating_sub(8);
            let first = groups[..split].join(" ");
            let second = groups[split..].join(" ");
            let h = (inner.h - ui.s(metrics::EXPRESSION_H)).max(2) / 2;
            let top = inner.bottom() - h * 2;
            let color = if prog.error.is_some() {
                ui.palette.error
            } else {
                ui.palette.text
            };
            ui.text(
                Rect::new(inner.x, top, inner.w, h),
                &first,
                ui.fonts.display_small,
                color,
                TextAlign::Right,
            );
            ui.text(
                Rect::new(inner.x, top + h, inner.w, h),
                &second,
                ui.fonts.display_small,
                color,
                TextAlign::Right,
            );
        } else {
            ui.display(display, &text, &expression, prog.error.is_some());
        }
        let bits = Rect::new(
            client.x + m,
            display.bottom() + gap,
            client.w - m * 2,
            ui.s(BIT_PANEL_H),
        );
        Self::bit_panel(ui, bits, prog);

        self.paint_keys(ui, shared, shared.numeric_keys(self.mode()), false);
    }

    fn paint_extras(&self, ui: &mut Ui, shared: &Shared, numeric: Rect) {
        self.paint_keys(ui, shared, numeric, true);
    }

    fn action(&mut self, action: Action, shared: &mut Shared) {
        self.session.apply(action, &mut shared.memory);
    }

    fn char(&mut self, ch: char, shared: &mut Shared) -> bool {
        let Some(action) = action_for_char(self.mode(), ch) else {
            return false;
        };
        self.action(action, shared);
        true
    }

    fn key(&mut self, vk: u16, _ctrl: bool, shared: &mut Shared) -> bool {
        let Some(action) = keypad_key(vk).and_then(|key| action_for_key(self.mode(), key)) else {
            return false;
        };
        self.action(action, shared);
        true
    }

    fn history(&self) -> &[String] {
        &self.session.state.history
    }

    fn display(&self, shared: &Shared) -> String {
        self.session.display(shared.lang)
    }
}

#[cfg(test)]
mod selector_tests {
    use super::*;

    #[test]
    fn independent_groups_keep_equal_padding_at_supported_dpis() {
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let scale = crate::ui::DpiScale::new(dpi).factor();
            let s = |v: f32| (v * scale).round() as i32;
            let height = s(metrics::KEYPAD_H);
            let gap = s(metrics::GAP_BLOCK);
            let first_h = (height - gap) / 2;
            let first = Rect::new(0, 0, s(BASE_PANEL_W), first_h);
            let second = Rect::new(0, first.bottom() + gap, first.w, height - first_h - gap);
            assert_eq!(second.bottom(), height);
            assert_eq!(second.y - first.bottom(), gap);
            assert!((first.h - second.h).abs() <= 1);
            for panel in [first, second] {
                let (title, rows) = selector_layout(panel, scale);
                assert_eq!(title.y - panel.y, s(metrics::PAD_PANEL));
                assert_eq!(
                    panel.bottom() - rows.last().unwrap().bottom(),
                    s(metrics::PAD_PANEL)
                );
                assert!(rows.iter().all(|r| r.h >= s(metrics::SELECTOR_ITEM_H) - 1));
                assert!(rows
                    .windows(2)
                    .all(|r| r[1].y - r[0].bottom() == s(metrics::SELECTOR_GAP)));
            }
        }
    }
}
