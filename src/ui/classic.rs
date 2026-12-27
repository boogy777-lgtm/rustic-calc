//! Win32 presentation rules shared by every desktop renderer.
//! Distances are logical pixels unless a name explicitly says otherwise.
//! Each adapter only needs the subset it renders.
#![allow(dead_code)]

#[path = "color.rs"]
pub mod color;
#[path = "coordinate_text.rs"]
pub mod coordinate_text;
#[cfg(windows)]
#[path = "../platform/menu_metrics.rs"]
pub(crate) mod menu_metrics;
#[path = "metrics.rs"]
pub mod metrics;
#[cfg(windows)]
#[path = "../platform/motion.rs"]
mod motion;
#[path = "palette.rs"]
pub mod palette;
#[path = "slide.rs"]
pub mod slide;
#[cfg(windows)]
pub use motion::animations_enabled;
#[cfg(not(windows))]
pub fn animations_enabled() -> bool {
    false
}

use self::palette::{Palette, ThemeMode};
use rustic_calc_app::actions::{Action, KeySpec, KeyStyle};
use rustic_calc_app::engine::digit_allowed;
use rustic_calc_app::engine::{AngleMode, Mode};
use rustic_calc_app::i18n::{Lang, Text};
use rustic_calc_app::startup;

pub const DEFAULT_GROUPING: bool = true;
pub const DEFAULT_HISTORY: bool = false;

pub fn programmer_key_enabled(key: &KeySpec, base: u8) -> bool {
    key.enabled
        && match key.action {
            Action::ProgDigit(ch) => digit_allowed(base, ch),
            // The programmer session does not evaluate parenthesized arithmetic.
            Action::None | Action::ParenOpen | Action::ParenClose => false,
            _ => true,
        }
}

pub fn angles(t: &Text) -> [(AngleMode, &'static str); 3] {
    [
        (AngleMode::Degrees, t.angle_degrees),
        (AngleMode::Radians, t.angle_radians),
        (AngleMode::Gradians, t.angle_grads),
    ]
}

pub fn bases(t: &Text) -> [(u8, &'static str); 4] {
    [(16, t.hex), (10, t.dec), (8, t.oct), (2, t.bin)]
}

pub fn words(t: &Text) -> [(u8, &'static str); 4] {
    [(64, t.qword), (32, t.dword), (16, t.word), (8, t.byte)]
}

pub fn has_history_popup(mode: Mode) -> bool {
    matches!(mode, Mode::Standard | Mode::Scientific | Mode::Programmer)
}

pub fn menu_labels(lang: Lang) -> [&'static str; 5] {
    let t = lang.text();
    [
        t.menu_view,
        t.menu_edit,
        t.menu_language,
        t.menu_theme,
        t.menu_help,
    ]
}

#[derive(Clone, Copy)]
struct MenuMetrics {
    widths: [[i32; 5]; 2],
    line: i32,
}

fn menu_metrics(scale: f32) -> MenuMetrics {
    thread_local! {
        static CACHE: std::cell::Cell<Option<(f32, MenuMetrics)>> = const { std::cell::Cell::new(None) };
    }
    CACHE.with(|cache| {
        if let Some((s, result)) = cache.get() {
            if s == scale {
                return result;
            }
        }
        #[cfg(windows)]
        let measured = menu_metrics::measure(scale);
        #[cfg(not(windows))]
        let measured: Option<MenuMetrics> = None;
        // Only used for headless tests or when GDI is unavailable.
        let result = measured.unwrap_or_else(|| MenuMetrics {
            widths: [[24., 46., 31., 31., 49.], [28., 22., 57., 40., 28.]]
                .map(|row| row.map(|v| px(v, scale))),
            line: px(17., scale),
        });
        cache.set(Some((scale, result)));
        result
    })
}

fn px(dp: f32, scale: f32) -> i32 {
    (dp * scale).round() as i32
}

pub fn menu_widths(lang: Lang, scale: f32) -> [f32; 5] {
    let index = match lang {
        Lang::Ru => 0,
        Lang::En => 1,
    };
    let padding = 2 * px(metrics::MENU_TEXT_PAD_X, scale);
    menu_metrics(scale).widths[index].map(|w| (w + padding) as f32 / scale)
}

pub fn bar_height_px(line: i32, scale: f32) -> i32 {
    line + 2 * px(metrics::MENU_TEXT_PAD_Y, scale) + 2 * px(metrics::MENU_FOOT_GAP, scale) + 1
}

pub fn menu_height(scale: f32) -> f32 {
    bar_height_px(menu_metrics(scale).line, scale) as f32 / scale
}

pub fn menu_required_width(widths: &[i32], scale: f32) -> i32 {
    let count = widths.len() as i32;
    widths.iter().sum::<i32>()
        + count * px(metrics::MENU_TEXT_PAD_X, scale) * 2
        + (count - 1).max(0) * px(metrics::MENU_ITEM_GAP, scale)
        + px(metrics::MENU_EDGE_PAD, scale) * 2
}

/// Conservative conversion of a measured physical minimum, not geometry.
pub fn minimum_dp(measured_px: i32, scale: f32) -> f32 {
    (measured_px as f32 / scale).ceil()
}

/// Fit both localizations. Round measured minima up, like Win32's outer frame.
pub fn client_size(mode: Mode, scale: f32) -> (f32, f32) {
    let (w, h) = mode_client_size(mode, menu_height(scale).ceil() as i32);
    let menu = menu_metrics(scale)
        .widths
        .map(|r| menu_required_width(&r, scale));
    (
        (w as f32).max(minimum_dp(menu[0].max(menu[1]), scale)),
        h as f32,
    )
}

pub fn has_sidebar(mode: Mode) -> bool {
    matches!(
        mode,
        Mode::UnitConversion | Mode::DateCalculation | Mode::Worksheet(_)
    )
}

pub fn mode_client_size(mode: Mode, menu_height: i32) -> (i32, i32) {
    let (width, height) = match mode {
        Mode::Standard => (
            metrics::MARGIN * 2.0 + metrics::KEYPAD_W,
            metrics::COMPACT_CONTENT_H,
        ),
        Mode::Scientific | Mode::Programmer => (
            metrics::MARGIN * 2.0 + metrics::WIDE_CONTENT_W,
            if mode == Mode::Programmer {
                metrics::PROGRAMMER_CONTENT_H
            } else {
                metrics::COMPACT_CONTENT_H
            },
        ),
        Mode::Statistics => (
            metrics::MARGIN * 2.0 + metrics::SIDEBAR_W,
            metrics::FORM_CONTENT_H,
        ),
        Mode::Coordinates => (metrics::COORDINATE_CONTENT_W, metrics::COORDINATE_CONTENT_H),
        Mode::UnitConversion | Mode::DateCalculation | Mode::Worksheet(_) => (
            metrics::MARGIN * 3.0
                + metrics::SIDEBAR_W
                + metrics::KEYPAD_W * 2.0
                + metrics::COLUMN_GAP,
            metrics::FORM_CONTENT_H,
        ),
    };
    // Reserve content independently from the font-measured menu bar.
    (width as i32, height as i32 + menu_height)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Mode(Mode),
    Language(Lang),
    Theme(ThemeMode),
    History,
    Grouping,
    Copy,
    Paste,
    Help,
    About,
    CheckUpdates,
    Worksheets,
    Separator,
}

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub label: &'static str,
    pub accel: &'static str,
    pub command: Command,
    pub checked: bool,
    pub enabled: bool,
    pub submenu: Vec<MenuItem>,
}

pub fn menu_items(
    index: usize,
    mode: Mode,
    lang: Lang,
    theme: ThemeMode,
    history: bool,
    grouping: bool,
    can_paste: bool,
) -> Vec<MenuItem> {
    let t = lang.text();
    let item = |label, accel, command| MenuItem {
        label,
        accel,
        command,
        checked: match command {
            Command::Mode(m) => m == mode,
            Command::Language(l) => l == lang,
            Command::Theme(th) => th == theme,
            Command::History => history,
            Command::Grouping => grouping,
            _ => false,
        },
        enabled: match command {
            Command::Paste => can_paste,
            Command::History => has_history_popup(mode),
            Command::Separator => false,
            _ => true,
        },
        submenu: Vec::new(),
    };
    let select = |i: usize| {
        let m = startup::MODES[i];
        let shortcut = [
            "Ctrl+1", "Ctrl+2", "Ctrl+3", "Ctrl+4", "Ctrl+5", "Ctrl+6", "Ctrl+7", "Ctrl+8",
            "Ctrl+9", "Ctrl+0", "Ctrl+G",
        ][i];
        item(startup::mode_title(m, lang), shortcut, Command::Mode(m))
    };
    let separator = || item("", "", Command::Separator);
    match index {
        0 => vec![
            select(0),
            select(1),
            select(2),
            select(3),
            separator(),
            select(4),
            select(5),
            MenuItem {
                submenu: (6..10).map(select).collect(),
                ..item(t.menu_worksheets, "", Command::Worksheets)
            },
            select(10),
            separator(),
            item(t.menu_history, "Ctrl+H", Command::History),
            item(t.menu_grouping, "", Command::Grouping),
        ],
        1 => vec![
            item(t.menu_copy, "Ctrl+C", Command::Copy),
            item(t.menu_paste, "Ctrl+V", Command::Paste),
        ],
        2 => vec![
            item(t.lang_russian, "", Command::Language(Lang::Ru)),
            item(t.lang_english, "", Command::Language(Lang::En)),
        ],
        3 => vec![
            item(t.theme_system, "", Command::Theme(ThemeMode::System)),
            item(t.theme_white, "", Command::Theme(ThemeMode::White)),
            item(t.theme_dark, "", Command::Theme(ThemeMode::Dark)),
        ],
        4 => vec![
            item(t.menu_help_item, "F1", Command::Help),
            item(t.menu_about, "", Command::About),
            item(t.menu_updates, "", Command::CheckUpdates),
        ],
        _ => Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyFace {
    pub fill: u32,
    pub border: u32,
    pub text: u32,
    pub gloss: Option<u32>,
    /// Label depression in logical pixels. The button hit rectangle stays put.
    pub offset_y: f32,
}

pub fn key_face(
    p: &Palette,
    style: KeyStyle,
    enabled: bool,
    pressed: bool,
    hot: bool,
    primary: bool,
) -> KeyFace {
    if !enabled {
        return KeyFace {
            fill: p.disabled_bg,
            border: p.disabled_border,
            text: p.disabled_text,
            gloss: None,
            offset_y: 0.0,
        };
    }
    if style == KeyStyle::Equals && (pressed || hot) {
        return KeyFace {
            fill: if pressed { p.eq_pressed } else { p.eq_hover },
            border: if pressed {
                p.eq_pressed_border
            } else {
                p.eq_hover_border
            },
            text: p.text,
            gloss: None,
            offset_y: if pressed {
                metrics::EQUALS_PRESS_OFFSET
            } else {
                0.0
            },
        };
    }
    let (base, border, text, top) = match style {
        KeyStyle::Normal | KeyStyle::Blank => (p.key_bottom, p.border, p.text, p.key_top),
        KeyStyle::Operator => (p.op_bottom, p.border, p.text, p.op_top),
        KeyStyle::Equals => (p.eq_bottom, p.eq_border, p.text, p.eq_top),
        KeyStyle::Memory => (p.key_bottom, p.border, p.muted, p.key_top),
    };
    let fill = if pressed {
        p.key_pressed
    } else if hot {
        p.key_hover
    } else if primary {
        p.selection_bg
    } else {
        base
    };
    KeyFace {
        fill,
        border,
        text,
        gloss: (!(pressed || hot || primary)).then_some(top),
        offset_y: 0.0,
    }
}

pub fn key_font(label: &str) -> i32 {
    if label.chars().count() > metrics::BUTTON_SMALL_LABEL {
        metrics::FONT_BUTTON_SMALL
    } else {
        metrics::FONT_BUTTON
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub col: usize,
    pub row: usize,
}

pub fn key_placements(
    keys: &[KeySpec],
    cols: usize,
    rows: usize,
) -> impl Iterator<Item = Slot> + '_ {
    let mut occupied = vec![false; cols * rows];
    keys.iter().map_while(move |key| {
        let slot = occupied.iter().position(|used| !used)?;
        let col = slot % cols;
        let row = slot / cols;
        let span_x = key.span_x.max(1).min(cols - col);
        let span_y = key.span_y.max(1).min(rows - row);
        for r in row..row + span_y {
            occupied[r * cols + col..r * cols + col + span_x].fill(true);
        }
        Some(Slot { col, row })
    })
}

pub fn key_slots(keys: &[KeySpec], cols: usize, rows: usize) -> Vec<Slot> {
    key_placements(keys, cols, rows).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustic_calc_app::actions;

    #[test]
    fn win32_menu_preserves_all_modes_shortcuts_and_states_in_both_languages() {
        for lang in [Lang::Ru, Lang::En] {
            for active in startup::MODES {
                let menu =
                    |index| menu_items(index, active, lang, ThemeMode::Dark, false, true, false);
                let items = menu(0);
                let modes = items
                    .iter()
                    .flat_map(|item| std::iter::once(item).chain(&item.submenu))
                    .filter_map(|item| {
                        let Command::Mode(m) = item.command else {
                            return None;
                        };
                        assert_eq!(item.label, startup::mode_title(m, lang));
                        assert_eq!(item.checked, m == active);
                        assert_eq!(
                            startup::mode_shortcut(*item.accel.as_bytes().last().unwrap()),
                            Some(m)
                        );
                        Some(m)
                    })
                    .collect::<Vec<_>>();
                assert_eq!(modes, startup::MODES);
                assert!(items.last().unwrap().checked);
                assert_eq!(items[10].enabled, has_history_popup(active));
                assert!(!menu(1)[1].enabled);
                assert_eq!(menu(2)[0].checked, lang == Lang::Ru);
                assert!(menu(3)[2].checked);
                assert_eq!(menu(4)[0].accel, "F1");
                assert_eq!(menu(4)[2].command, Command::CheckUpdates);
                assert_eq!(menu(4)[2].label, lang.text().menu_updates);
                assert!(menu(4)[2].enabled);
            }
        }
    }

    #[test]
    fn client_always_fits_the_win32_content_and_both_menus() {
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let s = dpi as f32 / 96.0;
            let scale = if s > 1.0 { s.cbrt() } else { s };
            for mode in startup::MODES {
                let (w, h) = client_size(mode, scale);
                let (min_w, body) = mode_client_size(mode, 0);
                assert!(w >= min_w as f32);
                assert_eq!(h, body as f32 + menu_height(scale).ceil());
                for lang in [Lang::Ru, Lang::En] {
                    let widths = menu_widths(lang, scale);
                    let required = widths.map(|v| px(v, scale)).iter().sum::<i32>()
                        + 4 * px(metrics::MENU_ITEM_GAP, scale)
                        + 2 * px(metrics::MENU_EDGE_PAD, scale);
                    assert!(px(w, scale) >= required);
                }
            }
        }
    }

    #[test]
    fn scientific_and_programmer_share_a_width_and_keep_the_same_five_numeric_columns() {
        use metrics::*;
        assert_eq!(WIDE_CONTENT_W + 2.0 * MARGIN, 604.0);
        assert_eq!(PROGRAMMER_BASE_W, KEY_CELL_W * 2.0 + KEY_GAP);
        assert_eq!(
            PROGRAMMER_BASE_W + COLUMN_GAP + KEYPAD_WIDE_W,
            KEYPAD_W * 2.0 + COLUMN_GAP
        );
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let monitor = dpi as f32 / 96.0;
            let scale = monitor.min(monitor.cbrt());
            let science = client_size(Mode::Scientific, scale);
            let programmer = client_size(Mode::Programmer, scale);
            assert_eq!(science.0, programmer.0);
            assert_eq!(programmer.1 - science.1, GAP + PROGRAMMER_BITS_H);
        }
    }

    #[test]
    fn preserve_zero_equals_decimal_and_programmer_availability() {
        let keys = actions::standard_keys();
        let slots = key_slots(&keys, metrics::KEYPAD_COLS, metrics::KEYPAD_ROWS);
        assert_eq!(slots.len(), keys.len());
        for (label, col, row, w, h) in [("0", 0, 5, 2, 1), (".", 2, 5, 1, 1), ("=", 4, 4, 1, 2)] {
            let i = keys.iter().position(|k| k.label == label).unwrap();
            assert_eq!(slots[i], Slot { col, row });
            assert_eq!((keys[i].span_x, keys[i].span_y), (w, h));
        }
        let programmer = actions::programmer_keys();
        for base in [2, 8, 10, 16] {
            let digits = programmer
                .iter()
                .filter(|k| {
                    matches!(k.action, Action::ProgDigit(_)) && programmer_key_enabled(k, base)
                })
                .count();
            assert_eq!(digits, base as usize);
            let disabled = programmer
                .iter()
                .filter(|k| {
                    matches!(
                        k.action,
                        Action::None | Action::ParenOpen | Action::ParenClose
                    )
                })
                .all(|k| !programmer_key_enabled(k, base));
            assert!(disabled);
        }
    }

    #[test]
    fn key_states_follow_the_selected_palette() {
        assert_eq!(color::to_rgb(color::rgb(0x12, 0x34, 0x56)), 0x123456);
        for p in [&palette::LIGHT, &palette::WHITE, &palette::DARK] {
            let equals =
                |enabled, pressed, hot| key_face(p, KeyStyle::Equals, enabled, pressed, hot, false);
            let normal = equals(true, false, false);
            assert_eq!(
                (normal.fill, normal.border, normal.gloss),
                (p.eq_bottom, p.eq_border, Some(p.eq_top))
            );
            let hover = equals(true, false, true);
            let down = equals(true, true, true);
            assert_eq!((hover.fill, hover.border), (p.eq_hover, p.eq_hover_border));
            assert_eq!(
                (down.fill, down.border),
                (p.eq_pressed, p.eq_pressed_border)
            );
            assert_eq!(down, equals(true, true, false));
            assert_ne!(hover.fill, normal.fill);
            assert_ne!(hover.fill, down.fill);
            assert!(color::red(down.fill) > color::green(down.fill));
            assert!(color::green(down.fill) > color::blue(down.fill));
            assert_eq!((normal.offset_y, hover.offset_y), (0., 0.));
            assert_eq!(down.offset_y, metrics::EQUALS_PRESS_OFFSET);
            assert_eq!((hover.gloss, down.gloss), (None, None));
            assert_eq!(equals(false, true, true).offset_y, 0.);
            let digit = key_face(p, KeyStyle::Normal, true, true, true, false);
            assert_eq!((digit.fill, digit.offset_y), (p.key_pressed, 0.));
            assert_eq!(equals(false, true, true).fill, p.disabled_bg);
            assert_eq!(equals(false, true, true).gloss, None);
            assert_eq!(
                key_face(p, KeyStyle::Memory, true, false, false, false).text,
                p.muted
            );
            assert_eq!(
                key_face(p, KeyStyle::Operator, true, false, false, true).fill,
                p.selection_bg
            );
        }
    }
}
