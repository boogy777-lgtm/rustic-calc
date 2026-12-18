//! Native Rune elements styled from the same semantic controls as Win32.
use super::{State, classic, color, metrics::*, palette};
use rune::{Color, El, TextStyle, col, el, text, tok::Family};
use rustic_calc_app::actions::KeyStyle;

#[derive(Clone, Copy)]
pub(super) struct Ui {
    pub palette: &'static palette::Palette,
    pub width: f32,
    pub height: f32,
    pub menu_height: f32,
    pub scale: f32,
}

impl Ui {
    pub fn color(value: color::Color) -> Color {
        Color::srgb(color::to_rgb(value))
    }

    pub fn font(size: i32) -> TextStyle {
        let weight = if size == FONT_TITLE { 600.0 } else { 400.0 };
        TextStyle::new(size as f32, weight).family(Family::Named(FONT_FAMILY))
    }

    pub fn measure(label: &str, size: i32) -> f32 {
        rune::text::measure(label, &[], Self::font(size), None).0
    }

    pub fn panel(self) -> El {
        col()
            .radius(RADIUS_PANEL)
            .fill(Self::color(self.palette.panel))
            .border(1.0, Self::color(self.palette.panel_border))
            .padding(PAD_PANEL)
    }

    pub fn button(
        self,
        key: &str,
        label: &str,
        primary: bool,
        on_press: impl Fn(&mut State) + 'static,
    ) -> El {
        self.key(key, label, KeyStyle::Normal, true, false, primary)
            .h(FIELD_H)
            .on_press(on_press)
    }

    pub fn key(
        self,
        key: &str,
        label: &str,
        style: KeyStyle,
        enabled: bool,
        active: bool,
        primary: bool,
    ) -> El {
        let p = self.palette;
        let face = classic::key_face(p, style, enabled, active, false, primary);
        let mut button = el()
            .key(key)
            .role("button")
            .label(label)
            .center()
            .radius(RADIUS_CONTROL)
            .fill(Self::color(face.fill))
            .border(1.0, Self::color(face.border));
        if let Some(gloss) = face.gloss {
            button = button.hover_group_pointer().child(
                el().absolute(0.0, 1.0).w_full().h(GLOSS_H).px(1.0).child(
                    el().w_full()
                        .h_full()
                        .radius(RADIUS_GLOSS)
                        .fill(Self::color(gloss))
                        .group_fill(Color::TRANSPARENT),
                ),
            );
        }
        if enabled {
            button = button
                .focusable(true)
                .focus_ring(1.0, 1.0, Self::color(p.control_focus_border))
                .hover_fill(Self::color(p.key_hover))
                .press_fill(Self::color(p.key_pressed));
        }
        button.child(
            text(label)
                .font(Self::font(classic::key_font(label)))
                .color(Self::color(face.text))
                .truncate(),
        )
    }

    pub fn selector(
        self,
        key: &str,
        label: &str,
        selected: bool,
        on_press: impl Fn(&mut State) + 'static,
    ) -> El {
        let p = self.palette;
        let mut item = el()
            .key(key)
            .role("radio")
            .label(label)
            .checked(selected)
            .focusable(true)
            .focus_ring(1.0, 0.0, Self::color(p.control_focus_border))
            .grow(1.0)
            .center()
            .radius(RADIUS_ITEM)
            .hover_fill(Self::color(p.selection_bg))
            .press_fill(Self::color(p.key_pressed))
            .on_press(on_press);
        if selected {
            item = item
                .fill(Self::color(p.selection_bg))
                .border(1.0, Self::color(p.border));
        }
        item.child(
            text(label)
                .font(Self::font(FONT_BODY))
                .color(Self::color(if selected {
                    p.selection_text
                } else {
                    p.text
                })),
        )
    }
}
