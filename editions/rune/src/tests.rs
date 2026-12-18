use super::*;
use rune::{Mods, Runtime};

fn start(mode: Mode, scale: f32) -> Runtime<State> {
    let options = LaunchOptions {
        mode,
        ..LaunchOptions::parse([])
    };
    let state = State::new(options, Date::new(2026, 12, 18).unwrap());
    let size = window_size(mode, content_scale::logical_scale(scale));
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
    assert_eq!(base_size(Mode::Standard), (307.0, 424.0));
    let frame = rt.capture_subtree_pixels("calculator").unwrap();
    let (width, height) = frame.size();
    assert!(width.abs_diff(351) <= 1 && height.abs_diff(485) <= 1);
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
        let size = window_size(Mode::Standard, content_scale::logical_scale(scale));
        rt.set_viewport(size, scale);
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
        assert!((rt.input_scale() - content_scale::physical_scale(scale)).abs() < 0.001);
        assert!((rt.viewport().0 - 307.0).abs() < 0.1);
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
    rt.click("modes");
    rt.click("mode-0");
    assert_eq!(rt.state.mode, Mode::Standard);
    rt.click("language");
    assert_eq!(rt.state.lang, Lang::En);
    rt.click("options");
    rt.click("dark");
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
        rt.click("language");
    }
}
