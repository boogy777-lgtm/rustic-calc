//! Translate Win32 metrics and COLORREF values to Slint logical lengths and colors.
use crate::{
    classic::{self, color, metrics as m, palette},
    AppWindow, Face, KeyPaint, MenuHeading, Sizes, Skin,
};
use rustic_calc_app::{actions::KeyStyle, engine::Mode, i18n::Lang};
use slint::{Color, LogicalSize, ModelRc, VecModel};

fn ink(c: color::Color) -> Color {
    Color::from_rgb_u8(color::red(c), color::green(c), color::blue(c))
}

pub fn skin(p: &palette::Palette) -> Skin {
    Skin {
        top: ink(p.bg_top),
        bottom: ink(p.bg_bottom),
        panel: ink(p.panel),
        panel_border: ink(p.panel_border),
        screen: ink(p.display_bg),
        border: ink(p.border),
        text: ink(p.text),
        muted: ink(p.muted),
        error: ink(p.error),
        disabled: ink(p.disabled_text),
        selected: ink(p.selection_bg),
        selected_text: ink(p.selection_text),
        pressed: ink(p.key_pressed),
        edit: ink(p.control_bg),
        edit_text: ink(p.control_text),
        edit_hover: ink(p.control_hover_border),
        edit_focus: ink(p.control_focus_border),
        bit_on: ink(p.bit_on),
        bit_off: ink(p.bit_off),
    }
}

pub fn face(
    p: &palette::Palette,
    label: &str,
    style: KeyStyle,
    enabled: bool,
    primary: bool,
) -> Face {
    let paint = |pressed, hot| {
        let source = classic::key_face(p, style, enabled, pressed, hot, primary);
        KeyPaint {
            fill: ink(source.fill),
            border: ink(source.border),
            text: ink(source.text),
            gloss: source.gloss.map(ink).unwrap_or_default(),
            offset_y: source.offset_y,
        }
    };
    Face {
        normal: paint(false, false),
        hover: paint(false, true),
        pressed: paint(true, false),
        size: classic::key_font(label) as f32,
    }
}

pub fn sizes() -> Sizes {
    Sizes {
        family: m::FONT_FAMILY.into(),
        body: m::FONT_BODY as f32,
        small: m::FONT_SMALL as f32,
        title: m::FONT_TITLE as f32,
        display: m::FONT_DISPLAY as f32,
        middle: m::FONT_DISPLAY_MID as f32,
        reduced: m::FONT_DISPLAY_SMALL as f32,
        margin: m::MARGIN,
        gap: m::GAP,
        tight: m::GAP_TIGHT,
        key_gap: m::GAP_KEYPAD,
        column_gap: m::COLUMN_GAP,
        key_w: m::KEY_CELL_W,
        key_h: m::KEY_CELL_H,
        pad: m::PAD_PANEL,
        display_pad: m::PAD_DISPLAY,
        result_pad: m::PAD_RESULT,
        panel_radius: m::RADIUS_PANEL,
        radius: m::RADIUS_CONTROL,
        item_radius: m::RADIUS_ITEM,
        gloss_radius: m::RADIUS_GLOSS,
        gloss_h: m::GLOSS_H,
        screen_h: m::DISPLAY_H,
        expression_h: m::EXPRESSION_H,
        sidebar_h: m::SIDEBAR_DISPLAY_H,
        history_top: m::HISTORY_TOP,
        history_bottom: m::HISTORY_BOTTOM,
        history_height: m::HISTORY_POPUP_H,
        history_title: m::HISTORY_TITLE_H,
        history_footer: m::HISTORY_FOOTER_H,
        grid_w: m::KEYPAD_W,
        grid_h: m::KEYPAD_H,
        wide_w: m::KEYPAD_WIDE_W,
        wide_content_w: m::WIDE_CONTENT_W,
        scientific_h: m::SCIENTIFIC_GRID_H,
        bits_h: m::PROGRAMMER_BITS_H,
        base_w: m::PROGRAMMER_BASE_W,
        selector_gap: m::SELECTOR_GAP,
        bit_inset: m::BIT_GLYPH_INSET,
        bit_h: m::BIT_CELL_H,
        bit_gap: m::BIT_ROW_GAP,
        bit_edge: m::BIT_EDGE_LABEL_W,
        bit_pad: m::BIT_EDGE_PAD,
        bit_group: m::BIT_GROUP_GAP,
        label_h: m::FIELD_LABEL_H,
        menu_foot: m::MENU_FOOT_GAP,
        popup_edge: m::POPUP_EDGE_PAD,
        popup_row: m::POPUP_ROW_H,
        popup_check: m::POPUP_CHECK_W,
        popup_arrow: m::POPUP_ARROW_W,
        popup_separator: m::POPUP_SEPARATOR_H,
        combo_list: m::COMBO_LIST_H,
        combo_item: m::COMBO_ITEM_H,
    }
}

pub fn layout(ui: &AppWindow, mode: Mode, lang: Lang, scale: f32) -> LogicalSize {
    let (width, height) = classic::client_size(mode, scale);
    ui.set_client_width(width);
    ui.set_client_height(height);
    ui.set_menu_height(classic::menu_height(scale));
    let px = |dp: f32| (dp * scale).round() / scale;
    let mut left = px(m::MENU_EDGE_PAD);
    let mut headings = Vec::new();
    for (title, w) in classic::menu_labels(lang)
        .into_iter()
        .zip(classic::menu_widths(lang, scale))
    {
        headings.push(MenuHeading {
            title: title.into(),
            left,
            w,
        });
        left += w + px(m::MENU_ITEM_GAP);
    }
    ui.set_headings(ModelRc::new(VecModel::from(headings)));
    LogicalSize::new(width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_enabled_equals_has_an_orange_press_and_label_offset() {
        for p in [&palette::LIGHT, &palette::WHITE, &palette::DARK] {
            let eq = face(p, "=", KeyStyle::Equals, true, false);
            assert_eq!(eq.normal.gloss, ink(p.eq_top));
            assert_eq!(eq.hover.fill, ink(p.eq_hover));
            assert_eq!(eq.hover.border, ink(p.eq_hover_border));
            assert_eq!(eq.hover.offset_y, 0.);
            assert_eq!(eq.pressed.fill, ink(p.eq_pressed));
            assert_eq!(eq.pressed.border, ink(p.eq_pressed_border));
            assert_eq!(eq.pressed.offset_y, m::EQUALS_PRESS_OFFSET);
            assert_eq!((eq.hover.gloss.alpha(), eq.pressed.gloss.alpha()), (0, 0));

            let disabled = face(p, "=", KeyStyle::Equals, false, false);
            assert_eq!(disabled.normal, disabled.hover);
            assert_eq!(disabled.normal, disabled.pressed);
            let digit = face(p, "0", KeyStyle::Normal, true, false);
            assert_eq!(digit.pressed.fill, ink(p.key_pressed));
            assert_eq!(digit.pressed.offset_y, 0.);
        }
    }
}
