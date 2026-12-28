use rustic_calc_app::engine::{
    format_number, format_prog, format_scientific, parse_number, Op, ProgOp, ProgrammerState,
    StandardEngine,
};

#[test]
fn numeric_display_preserves_rounding_grouping_and_exponents() {
    for (value, plain, grouped) in [
        (0.0, "0", "0"),
        (-0.0, "0", "0"),
        (1.0, "1", "1"),
        (-1_234_567.875, "−1234567,875", "−1 234 567,875"),
        (1.0 / 3.0, "0,3333333333333333", "0,3333333333333333"),
        (1e-16, "0,0000000000000001", "0,0000000000000001"),
        (-1.25e-20, "−1,25e−20", "−1,25e−20"),
        (1e16, "1e+16", "1e+16"),
        (f64::INFINITY, "Overflow", "Overflow"),
        (f64::NAN, "Invalid input", "Invalid input"),
    ] {
        assert_eq!(format_number(value, false), plain, "{value:?}");
        assert_eq!(format_number(value, true), grouped, "{value:?}");
    }
    assert_eq!(format_scientific(-0.00125, true), "−1,25e−3");
    assert_eq!(format_scientific(1_234.5, false), "1,2345e+3");
    assert_eq!(format_scientific(-0.0, true), "0e+0");
    assert_eq!(format_scientific(f64::MAX, false), "1,797693134862316e+308");
}

#[test]
fn incomplete_entry_keeps_the_decimal_point_zeroes_and_exponent() {
    let mut engine = StandardEngine::new();
    for digit in "1234567".chars() {
        engine.digit(digit);
    }
    engine.decimal();
    assert_eq!(engine.display(true), "1 234 567,");
    engine.digit('0');
    assert_eq!(engine.display(true), "1 234 567,0");
    engine.toggle_sign();
    assert_eq!(engine.display(true), "−1 234 567,0");
    engine.exp_entry();
    assert_eq!(engine.display(true), "−1234567,0e");
    engine.digit('2');
    assert_eq!(engine.display(true), "−1234567,0e2");
}

#[test]
fn parser_retains_localized_and_incomplete_input_behavior() {
    for (text, expected) in [
        ("-1234567.875", -1_234_567.875),
        ("  -1.25e-3\t", -0.00125),
        ("−1 234 567,875", -1_234_567.875),
        (
            "\u{2003}−1\u{00a0}234\u{202f}567,875\u{2003}",
            -1_234_567.875,
        ),
        ("1,25e−3", 0.00125),
        ("1 \t2", 12.0),
        ("1\u{000b}2", 12.0),
    ] {
        assert_eq!(parse_number(text), Some(expected), "{text:?}");
    }
    for text in ["", " \t", "-", "−", "1e", "1,2.3", "1,2,3", "abc", "١٢"] {
        assert_eq!(parse_number(text), None, "{text:?}");
    }
    assert!(parse_number("NaN").unwrap().is_nan());
    assert_eq!(parse_number("inf"), Some(f64::INFINITY));
}

#[test]
fn programmer_grouping_handles_full_words_and_signed_limits() {
    assert_eq!(
        format_prog(0x1234_5678_9abc_def0, 16, 64),
        "1234 5678 9ABC DEF0"
    );
    assert_eq!(format_prog(0o777_777, 8, 64), "777 777");
    assert_eq!(format_prog(0b1111_0000, 2, 64), "1111 0000");
    assert_eq!(
        format_prog(i64::MIN as u64, 10, 64),
        "−9 223 372 036 854 775 808"
    );
    assert_eq!(format_prog(0xff, 10, 8), "−1");
    assert_eq!(format_prog(0x80, 10, 8), "−128");
}

#[test]
fn rejected_programmer_digits_keep_the_previous_entry_editable() {
    let mut state = ProgrammerState::new();
    for digit in "9223372036854775807".chars() {
        state.digit(digit);
    }
    assert_eq!(state.value, i64::MAX as u64);
    let display = state.display();
    state.digit('9');
    assert_eq!(state.value, i64::MAX as u64);
    assert_eq!(state.display(), display);
    state.backspace();
    state.digit('6');
    assert_eq!(state.value, i64::MAX as u64 - 1);

    state.clear_all();
    state.set_base(16);
    for digit in "ffffffffffffffff".chars() {
        state.digit(digit);
    }
    assert_eq!(state.value, u64::MAX);
    state.digit('F');
    assert_eq!(state.value, u64::MAX);
    assert_eq!(state.display(), "FFFF FFFF FFFF FFFF");
    state.backspace();
    state.digit('0');
    assert_eq!(state.value, u64::MAX - 15);

    state.clear_all();
    state.set_base(10);
    state.set_word(8);
    for digit in "127".chars() {
        state.digit(digit);
    }
    state.digit('8');
    assert_eq!(state.display(), "127");
    state.backspace();
    state.digit('6');
    assert_eq!(state.value, 126);
}

#[test]
fn history_retains_the_last_200_results_including_repeat_equals() {
    let mut standard = StandardEngine::new();
    let mut programmer = ProgrammerState::new();
    standard.digit('1');
    standard.push_op(Op::Add);
    standard.digit('1');
    programmer.digit('1');
    programmer.push_op(ProgOp::Add);
    programmer.digit('1');

    for _ in 0..200 {
        standard.equals();
        programmer.equals();
    }
    assert_eq!(standard.history.len(), 200);
    assert_eq!(standard.history[0], "1 + 1 = 2");
    assert_eq!(standard.history, programmer.history);

    standard.equals();
    programmer.equals();
    assert_eq!(standard.history.len(), 200);
    assert_eq!(standard.history[0], "2 + 1 = 3");
    assert_eq!(standard.history[199], "201 + 1 = 202");
    assert_eq!(standard.last_expression, "201 + 1 =");
    assert_eq!(standard.history, programmer.history);

    standard.unary("square", |n| Ok(n * n));
    assert_eq!(standard.history.len(), 200);
    assert_eq!(standard.history[199], "square(202) = 40804");
    assert_eq!(standard.last_expression, "square(202) =");
}
