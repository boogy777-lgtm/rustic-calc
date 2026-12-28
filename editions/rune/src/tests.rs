use super::*;
use rune::{Mods, Runtime};

fn start(mode: Mode, scale: f32) -> Runtime<State> {
    let options = LaunchOptions {
        mode,
        ..LaunchOptions::parse([])
    };
    let state = State::new(options, Date::new(2026, 12, 18).unwrap());
    let size = window_size(mode, scale);
    let mut rt = app(state, size).headless_runtime(size, Env::new(false, scale));
    rt.frame(0.0);
    rt
}

fn ctrl(rt: &mut Runtime<State>, c: char) {
    rt.key(KeyEvent {
        key: Key::Command(c),
        mods: Mods::CMD,
    });
    rt.frame(0.0);
}

#[test]
fn standard_uses_the_classic_grid_at_150_percent() {
    let mut rt = start(Mode::Standard, 1.5);
    let scale = content_scale::physical_scale(1.5);
    let (w, h) = classic::client_size(Mode::Standard, scale);
    let frame = rt.capture_subtree_pixels("calculator").unwrap();
    let (width, height) = frame.size();
    assert!(
        width.abs_diff((w * scale).round() as u32) <= 1
            && height.abs_diff((h * scale).round() as u32) <= 1
    );
    let seven = rt.presented("key-10").unwrap().0;
    let zero = rt.presented("key-25").unwrap().0;
    let equals = rt.presented("key-24").unwrap().0;
    assert!(zero[2] > 1.9 * seven[2]);
    assert!(equals[3] > 1.9 * seven[3]);
    // 7 + 3 =, followed by a mode change and return to the same session.
    for id in ["key-10", "key-27", "key-22", "key-24"] {
        rt.click(id);
    }
    let display = |s: &State| s.calculator.display(s.mode, s.lang, s.grouping);
    assert_eq!(display(&rt.state), "10");
    ctrl(&mut rt, '2');
    assert_eq!(display(&rt.state), "0");
    ctrl(&mut rt, '1');
    assert_eq!(display(&rt.state), "10");
}

#[test]
fn repeated_monitor_moves_keep_the_same_key_targets_and_restore_the_original_size() {
    let mut rt = start(Mode::Standard, 1.0);
    for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384, 144, 96] {
        let scale = dpi as f32 / 96.0;
        let size = window_size(Mode::Standard, scale);
        rt.set_viewport(size, scale);
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        assert!((rt.input_scale() - content_scale::physical_scale(scale)).abs() < 0.001);
        assert!(
            (rt.viewport().0
                - classic::client_size(Mode::Standard, content_scale::physical_scale(scale)).0)
                .abs()
                < 0.1
        );
        use metrics::{DISPLAY_H, GAP, KEY_CELL_H, KEY_CELL_W, KEYPAD_W};
        let [dx, dy, dw, dh] = rt.presented("readout").unwrap().0;
        let [x, y, w, h] = rt.presented("key-0").unwrap().0;
        let width = rt.viewport().0;
        let tolerance = 1.5 / rt.input_scale();
        for (actual, expected) in [
            (dx, MARGIN),
            (dy, classic::menu_height(rt.input_scale()) + MARGIN),
            (dw, width - 2.0 * MARGIN),
            (dh, DISPLAY_H),
            (x, (width - KEYPAD_W) / 2.0),
            (y, dy + dh + GAP),
            (w, KEY_CELL_W),
            (h, KEY_CELL_H),
        ] {
            assert!(
                (actual - expected).abs() <= tolerance,
                "DPI {dpi} {actual} vs {expected}"
            );
        }
        rt.click("key-7"); // C
        rt.click("key-10");
        assert_eq!(
            rt.state.calculator.display(Mode::Standard, Lang::Ru, false),
            "7"
        );
    }
}

#[test]
fn all_mode_chords_and_options_work_with_a_focused_form() {
    let mut rt = start(Mode::UnitConversion, 1.0);
    rt.click("field-Unit(Value)");
    ctrl(&mut rt, 'g');
    assert_eq!(rt.state.mode, Mode::Coordinates);
    for (shortcut, mode) in startup::MODE_SHORTCUTS {
        ctrl(&mut rt, (shortcut as char).to_ascii_lowercase());
        assert_eq!(rt.state.mode, mode);
    }
    rt.click("menu-0");
    rt.click("item-Mode(Standard)");
    assert_eq!(rt.state.mode, Mode::Standard);
    rt.click("menu-2");
    rt.click("item-Language(En)");
    assert_eq!(rt.state.lang, Lang::En);
    rt.click("menu-3");
    rt.click("item-Theme(Dark)");
    assert_eq!(rt.state.theme, ThemeMode::Dark);
}

#[test]
fn programmer_bit_buttons_respect_word_size() {
    let mut rt = start(Mode::Programmer, 1.0);
    rt.click("word-8");
    rt.click("bit-7");
    rt.click("bit-0");
    rt.click("base-16");
    assert_eq!(
        rt.state
            .calculator
            .display(Mode::Programmer, Lang::En, false),
        "81"
    );
    assert!(rt.find("bit-63").is_some());
}

#[test]
fn coordinate_inputs_share_a_baseline_when_captions_wrap() {
    let mut rt = start(Mode::Coordinates, 1.5);
    for _ in 0..2 {
        let baseline = |key| {
            let [_, y, _, h] = rt.presented(key).unwrap().0;
            y + h
        };
        let height = baseline("field-Coordinate(Height)");
        for id in ["field-Coordinate(Latitude)", "field-Coordinate(Longitude)"] {
            assert!((baseline(id) - height).abs() <= 1.0);
        }
        rt.click("menu-2");
        rt.click("item-Language(En)");
    }
}

#[test]
fn edit_menu_uses_rune_clipboard_and_does_not_replace_the_keypad() {
    let board = rune::clipboard::memory();
    let mut rt = start(Mode::Standard, 1.5);
    rt.use_clipboard(&board);
    rt.click("key-10");
    rt.click("menu-1");
    assert!(rt.find("key-10").is_some());
    rt.click("item-Copy");
    rt.frame(0.0);
    assert_eq!(board.content().unwrap().text(), "7");
    board.set_text("234");
    rt.click("menu-1");
    rt.frame(0.0);
    assert!(rt.state.can_paste);
    rt.click("item-Paste");
    rt.frame(0.0);
    assert_eq!(rt.state.copy_text(), "234");
}

#[test]
fn menus_handle_mouse_keyboard_and_nested_worksheet_commands() {
    let mut rt = start(Mode::Standard, 1.5);
    rt.click("menu-0");
    rt.click("item-Grouping");
    assert!(!rt.state.grouping);
    rt.click("menu-0");
    rt.click("item-Worksheets");
    let [x, y, w, h] = rt.presented("worksheets").unwrap().0;
    let (width, height) = rt.viewport();
    assert!(
        x >= 0.0 && y >= 0.0 && x + w <= width && y + h <= height,
        "{x:?} {y:?} {w:?} {h:?} {width:?} {height:?}"
    );
    let mode = startup::MODES[7];
    rt.click(&format!("item-Mode({mode:?})"));
    assert_eq!(rt.state.mode, mode);
    rt.click("menu-4");
    rt.click("item-About");
    assert!(rt.find("dialog").is_some());
    rt.click("close-dialog");
    assert!(rt.state.panel == Panel::Main);
    rt.key(Key::Function(1).into());
    rt.frame(0.0);
    assert!(rt.state.panel == Panel::Help);
    rt.key(Key::Escape.into());
    rt.frame(0.0);
    rt.click("menu-0");
    for key in [Key::Home, Key::Down, Key::Enter] {
        rt.key(key.into());
        rt.frame(0.0);
    }
    assert_eq!(rt.state.mode, Mode::Scientific);
}

#[test]
fn form_sidebar_is_shared_but_separate_from_standalone_statistics() {
    let mut rt = start(Mode::UnitConversion, 1.0);
    rt.click("stats-10");
    ctrl(&mut rt, '6');
    assert_eq!(rt.state.mode, Mode::DateCalculation);
    rt.click("stats-28");
    assert_eq!(rt.state.calculator.history(rt.state.mode).len(), 1);
    ctrl(&mut rt, '4');
    assert_eq!(rt.state.copy_text(), "0");
    assert!(rt.state.calculator.history(Mode::Statistics).is_empty());
}

#[test]
fn history_opens_at_the_classic_right_inset_and_closes_without_clearing() {
    use metrics::{HISTORY_POPUP_H, SIDEBAR_W};
    let mut rt = start(Mode::Standard, 1.0);
    for id in ["key-10", "key-27", "key-22", "key-24"] {
        rt.click(id);
    }
    ctrl(&mut rt, 'h');
    let [x, y, w, h] = rt.presented("history-popup").unwrap().0;
    assert!((x + w + MARGIN - rt.viewport().0).abs() <= 1.0);
    assert!((y - classic::menu_height(1.0) - MARGIN).abs() <= 1.0);
    assert_eq!((w, h), (SIDEBAR_W, HISTORY_POPUP_H));
    rt.key(Key::Escape.into());
    rt.frame(0.0);
    assert!(!rt.state.history);
    assert_eq!(rt.state.copy_text(), "10");
    ctrl(&mut rt, 'h');
    rt.click("history-popup");
    assert!(!rt.state.history);
}

#[test]
fn all_themes_paint_win32_faces_gloss_and_readout() {
    let mut rt = start(Mode::Standard, 1.0);
    for theme in [ThemeMode::System, ThemeMode::White, ThemeMode::Dark] {
        rt.update(move |s, _| s.theme = theme);
        rt.frame(0.0);
        let p = palette::resolve(theme, false);
        let (width, _, rgba) = rt
            .capture_subtree_pixels("calculator")
            .unwrap()
            .to_rgba()
            .unwrap();
        let sample = |id: &str, dy: usize, expected: u32| {
            let [x, y, _, _] = rt.presented(id).unwrap().0;
            let at = (((y as usize + dy) * width as usize) + x as usize + 10) * 4;
            let actual = &rgba[at..at + 3];
            let rgb = [
                color::red(expected),
                color::green(expected),
                color::blue(expected),
            ];
            assert!(
                actual.iter().zip(rgb).all(|(&a, b)| a.abs_diff(b) <= 2),
                "{theme:?} {id} {actual:?} != {rgb:?}"
            );
        };
        sample("menu-bar", 2, p.panel);
        sample("readout", 8, p.display_bg);
        sample("key-0", 8, p.key_bottom);
        sample("key-10", 2, p.key_top);
        sample("key-13", 8, p.op_bottom);
        sample("key-24", 8, p.eq_bottom);
        sample("key-24", 2, p.eq_top);
    }
}

#[test]
fn native_caption_uses_shared_title_and_tracks_theme_changes() {
    let themes = [
        (ThemeMode::Dark, ColorScheme::Dark),
        (ThemeMode::White, ColorScheme::Light),
        (ThemeMode::System, ColorScheme::System),
    ];
    for (theme, expected) in themes {
        let options = LaunchOptions {
            theme,
            lang: Lang::En,
            ..LaunchOptions::parse([])
        };
        let state = State::new(options, Date::new(2026, 12, 18).unwrap());
        let application = app(state, window_size(Mode::Standard, 1.0));
        #[cfg(not(blood_rune))]
        assert_eq!(application.spec.title, Lang::En.text().app_title);
        #[cfg(blood_rune)]
        assert_eq!(application.spec.title, Lang::En.blood_rune_title());
        assert_eq!(application.color_scheme, expected);
    }
    let mut rt = start(Mode::Standard, 1.0);
    for (theme, expected) in themes {
        rt.click("menu-3");
        rt.click(&format!("item-Theme({theme:?})"));
        assert_eq!(rt.core().effective_color_scheme(), expected);
    }
}

#[test]
fn keyboard_and_menu_switches_do_not_wait_for_a_drawable() {
    let state = State::new(LaunchOptions::parse([]), Date::new(2026, 12, 18).unwrap());
    let application = app(state, window_size(Mode::Standard, 1.0));
    assert_eq!(
        application.keyboard_dispatch,
        rune::KeyboardDispatch::Immediate
    );
    assert_eq!(
        application.pointer_dispatch,
        rune::PointerDispatch::Immediate
    );
}

#[test]
fn first_mode_layout_matches_the_resized_window_without_spring_frames() {
    for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
        let scale = dpi as f32 / 96.0;
        let mut rt = start(Mode::Standard, scale);
        rt.core_mut().host.window_frame.take();
        for (c, id) in [
            ('2', "readout"),
            ('3', "bits"),
            ('4', "history-panel"),
            ('5', "field-Unit(Value)"),
            ('g', "field-Coordinate(Height)"),
            ('1', "key-10"),
        ] {
            if c == '2' {
                rt.click("menu-0");
                rt.click("item-Mode(Scientific)");
            } else {
                ctrl(&mut rt, c);
            }
            let mode = startup::mode_shortcut(c as u8).unwrap();
            assert_eq!(rt.state.mode, mode);
            assert!(rt.settled(), "pending transition in {mode:?} at {dpi} DPI");
            assert!(rt.presented("menu-popup").is_none());
            let first = rt.presented(id).unwrap().0;
            // A native resize arrives after the immediate input pass. Match the
            // host's device-pixel rounding and preserve any running springs.
            let request = rt.core_mut().host.window_frame.take().unwrap();
            let (w, h) = request.size.unwrap();
            assert!(!request.animate);
            let actual = ((w * scale).round() / scale, (h * scale).round() / scale);
            rt.step_viewport(actual, scale);
            rt.frame(1.0 / 60.0);
            let landed = rt.presented(id).unwrap().0;
            for (a, b) in first.into_iter().zip(landed) {
                assert!(
                    (a - b).abs() * rt.input_scale() <= 1.0,
                    "{mode:?} at {dpi} DPI: {first:?} -> {landed:?}"
                );
            }
            // The resize itself is a separate commit. Hover may still be active,
            // but another display tick must not move any of these controls.
            rt.frame(1.0 / 60.0);
            assert_eq!(landed, rt.presented(id).unwrap().0);
            assert!(rt.core().host.window_frame.is_none());
        }
    }
}

#[test]
fn same_size_forms_keep_the_user_viewport_without_native_resize_requests() {
    let mut rt = start(Mode::UnitConversion, 1.5);
    rt.core_mut().host.window_frame.take();
    rt.core_mut().host.window_size_limits.take();
    rt.set_viewport((810.0, 530.0), 1.5);
    rt.frame(0.0);
    let initial = rt.presented("calculator").unwrap().0;
    rt.click("field-Unit(Value)");
    for key in ['6', '7', '8', '9', '0', 'u', '5'] {
        ctrl(&mut rt, key);
        assert!(rt.settled());
        assert_eq!(rt.presented("calculator").unwrap().0, initial);
        assert!(rt.core().host.window_frame.is_none());
        assert!(rt.core().host.window_size_limits.is_none());
    }
}

fn next_native_frame(rt: &mut Runtime<State>, scale: f32) {
    if let Some(frame) = rt.core_mut().host.window_frame.take() {
        let (w, h) = frame.size.unwrap();
        assert!(!frame.animate);
        rt.step_viewport(
            ((w * scale).round() / scale, (h * scale).round() / scale),
            scale,
        );
    }
    rt.frame(1.0 / 60.0);
}

#[test]
fn sliding_frame_keeps_display_and_five_columns_aligned() {
    for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
        assert_slide_at(dpi as f32 / 96.0);
    }
}

fn assert_slide_at(scale: f32) {
    let mut rt = start(Mode::Standard, scale);
    rt.state.viewport.animations_enabled = Some(|| true);
    let compact = classic::client_size(Mode::Standard, rt.input_scale()).0;
    for c in ['2', '3', '1', '3'] {
        let from = rt.viewport().0;
        ctrl(&mut rt, c);
        let mode = rt.state.mode;
        let size = window_size(mode, scale);
        let to = classic::client_size(mode, rt.input_scale()).0;
        let mut frames = 0;
        for _ in 0..10 {
            next_native_frame(&mut rt, scale);
            let visible = rt.viewport().0;
            let (seven, equals) = if mode == Mode::Programmer {
                ("prog-19", "prog-39")
            } else {
                ("key-10", "key-24")
            };
            let [x, _, w, _] = rt.presented(seven).unwrap().0;
            let [ex, _, ew, _] = rt.presented(equals).unwrap().0;
            let [_, _, dw, _] = rt.presented("readout").unwrap().0;
            let inset = classic::slide::keypad_right_inset(visible, compact);
            for (actual, expected) in [
                (dw, visible - 2.0 * MARGIN),
                (x, visible - inset - metrics::KEYPAD_W),
                (ex + ew, visible - inset),
                (w, metrics::KEY_CELL_W),
            ] {
                assert!(
                    (actual - expected).abs() * rt.input_scale() <= 2.0,
                    "{mode:?} at {visible} {actual} vs {expected}"
                );
            }
            if (from - visible).abs() > 1.0 && (to - visible).abs() > 1.0 {
                frames += 1;
            }
        }
        assert_eq!(frames > 1, (from - to).abs() > 1.0);
        assert!((rt.viewport().0 - to).abs() < 1.0);
        assert_eq!(rt.core().host.window_size_limits.unwrap().min, size);
        assert!(rt.core().host.window_frame.is_none());
    }
}

#[test]
fn equals_hover_and_press_use_win32_fills_and_keep_the_hit_target() {
    for theme in [ThemeMode::White, ThemeMode::Dark] {
        let mut rt = start(Mode::Standard, 1.0);
        rt.update(move |s, _| s.theme = theme);
        rt.frame(0.0);
        let p = palette::resolve(theme, false);
        for id in ["key-10", "key-27", "key-22"] {
            rt.click(id);
        }
        let (x, y) = rt.find("key-24").unwrap();
        let [left, top, ..] = rt.presented("key-24").unwrap().0;
        for (i, expected) in [p.eq_hover, p.eq_pressed, p.eq_hover, p.eq_bottom]
            .into_iter()
            .enumerate()
        {
            // Even the top pixel stays inside the hit area when the cap sinks.
            let edge = top + 0.5;
            match i {
                0 => rt.pointer_move(x, edge),
                1 => rt.pointer_down(x, edge),
                2 => rt.pointer_up(x, edge),
                _ => rt.pointer_move(0., 0.),
            }
            rt.frame(1.0 / 60.0);
            let (width, _, pixels) = rt
                .capture_subtree_pixels("calculator")
                .unwrap()
                .to_rgba()
                .unwrap();
            let at = ((top as usize + 8) * width as usize + left as usize + 10) * 4;
            let actual = &pixels[at..at + 3];
            let rgb = [
                color::red(expected),
                color::green(expected),
                color::blue(expected),
            ];
            assert!(
                actual.iter().zip(rgb).all(|(&a, b)| a.abs_diff(b) <= 2),
                "{theme:?} {i} {actual:?} vs {rgb:?}"
            );
            let shift = if i == 1 {
                metrics::EQUALS_PRESS_OFFSET
            } else {
                0.0
            };
            assert_eq!(rt.find("key-24"), Some((x, y + shift)));
        }
        assert_eq!(rt.state.copy_text(), "10");
    }
}

#[test]
fn wide_modes_keep_manual_width_and_only_request_the_new_height() {
    let scale = 1.5;
    let mut rt = start(Mode::Scientific, scale);
    rt.state.viewport.animations_enabled = Some(|| true);
    let initial = window_size(Mode::Scientific, scale);
    let width = (initial.0 * scale).round() / scale + 80.0;
    rt.set_viewport((width, initial.1), scale);
    rt.frame(0.0);
    for c in ['3', '2'] {
        ctrl(&mut rt, c);
        let target = window_size(rt.state.mode, scale);
        let size = rt.core().host.window_frame.as_ref().unwrap().size.unwrap();
        assert!((size.0 - width).abs() < 0.01, "{size:?} vs {width} {c}");
        assert_eq!(size.1, target.1);
        assert_eq!(rt.core().host.window_size_limits.unwrap().min, target);
        next_native_frame(&mut rt, scale);
        assert!(rt.core().host.window_frame.is_none());
        let id = if c == '3' { "prog-39" } else { "key-24" };
        let [x, _, w, _] = rt.presented(id).unwrap().0;
        assert!((x + w - (rt.viewport().0 + metrics::WIDE_CONTENT_W) * 0.5).abs() < 1.0);
    }
}
#[test]
fn rapid_reversal_starts_at_the_visible_width_and_manual_resize_overrides_it() {
    let mut rt = start(Mode::Standard, 1.0);
    rt.state.viewport.animations_enabled = Some(|| true);
    let compact = rt.viewport().0;
    ctrl(&mut rt, '2');
    for _ in 0..4 {
        next_native_frame(&mut rt, 1.0);
    }
    let middle = rt.viewport().0;
    assert!(middle > compact && middle < window_size(Mode::Scientific, 1.0).0);
    ctrl(&mut rt, '1');
    assert_eq!(
        rt.core()
            .host
            .window_frame
            .as_ref()
            .unwrap()
            .size
            .unwrap()
            .0,
        middle
    );
    for _ in 0..2 {
        next_native_frame(&mut rt, 1.0);
    }
    assert!(rt.viewport().0 < middle);
    assert!(rt.presented("degrees").is_some());
    rt.core_mut().host.window_frame.take();
    rt.set_viewport((800.0, 600.0), 1.0);
    rt.frame(0.);
    rt.frame(1. / 60.);
    rt.frame(0.25);
    assert!(rt.core().host.window_frame.is_none());
    assert_eq!(rt.presented("calculator").unwrap().0[2], 800.0);
    assert!(rt.presented("degrees").is_none());
}

#[test]
fn experimental_bundle_cannot_replace_itself_with_a_stable_rune_exe() {
    let mut rt = start(Mode::Standard, 1.0);
    rt.click("menu-4");
    assert_eq!(rt.find("item-CheckUpdates").is_some(), !cfg!(blood_rune));
}
