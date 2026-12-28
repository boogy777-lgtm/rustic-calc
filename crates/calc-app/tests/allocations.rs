//! Allocation budgets for display and input paths shared by all three frontends.
//! Run with `cargo test -p rustic-calc-app --test allocations -- --nocapture`.
use rustic_calc_app::engine::{
    format_number, format_prog, format_scientific, parse_number, ProgrammerState, StandardEngine,
    WorksheetKind,
};
use rustic_calc_app::worksheet::{WorksheetField, WorksheetSession};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

struct CountingAllocator;

thread_local! {
    // Only the measured test thread contributes; harness allocations and other
    // tests cannot make the budget depend on scheduling.
    static ALLOCATIONS: Cell<Option<usize>> = const { Cell::new(None) };
}

fn record_allocation() {
    let _ = ALLOCATIONS.try_with(|counter| {
        if let Some(count) = counter.get() {
            counter.set(Some(count + 1));
        }
    });
}

// SAFETY: this test allocator forwards every pointer and layout unchanged to
// System. The thread-local counter only records allocation/reallocation calls.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record_allocation();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn budget<T>(name: &str, per_iteration: usize, mut operation: impl FnMut() -> T) {
    const ITERATIONS: usize = 1_000;
    black_box(operation()); // Allocate reusable state before measuring steady input.
    ALLOCATIONS.with(|counter| counter.set(Some(0)));
    for _ in 0..ITERATIONS {
        black_box(operation());
    }
    let count = ALLOCATIONS.with(|counter| counter.replace(None).unwrap());
    println!("{name}: {count} allocation/reallocation calls / {ITERATIONS} iterations");
    assert!(
        count <= per_iteration * ITERATIONS,
        "{name}: {count} allocations exceed the budget of {per_iteration} per iteration"
    );
}

#[test]
fn display_strings_allocate_once() {
    budget("grouped decimal", 1, || {
        format_number(black_box(-1_234_567.875), true)
    });
    budget("scientific", 1, || {
        format_scientific(black_box(-0.00125), false)
    });
    budget("automatic scientific", 1, || {
        format_number(black_box(-1.25e-20), false)
    });
    budget("programmer binary", 1, || {
        format_prog(black_box(u64::MAX), 2, 64)
    });
    budget("programmer decimal", 1, || {
        format_prog(black_box(i64::MIN as u64), 10, 64)
    });
    let mut engine = StandardEngine::new();
    for digit in "1234567".chars() {
        engine.digit(digit);
    }
    engine.decimal();
    engine.digit('8');
    budget("entry display", 1, || engine.display(true));
}

#[test]
fn parsing_allocates_only_for_normalization() {
    budget("parse ASCII", 0, || parse_number(black_box("-1234567.875")));
    budget("parse localized", 1, || {
        parse_number(black_box("−1 234 567,875"))
    });
}

#[test]
fn programmer_input_reuses_its_buffer() {
    let mut state = ProgrammerState::new();
    budget("type 19 decimal digits (warm)", 0, || {
        state.clear_all();
        for digit in black_box("1234567890123456789").chars() {
            state.digit(digit);
        }
        state.value
    });
}

#[test]
fn rejected_worksheet_does_not_allocate_an_error_message() {
    let mut sheet = WorksheetSession::new(WorksheetKind::FuelMpg);
    sheet.set_text(WorksheetField::DistanceMiles, "10".into());
    sheet.set_text(WorksheetField::FuelGallons, "0".into());
    assert!(sheet.calculate().is_err());
    budget("rejected worksheet calculation", 1, || sheet.calculate());
}
