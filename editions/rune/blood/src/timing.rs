//! Optional release-mode comparison in a single process. No timing thresholds.
use crate::engine::Statistic;
use crate::units::{CategoryId, categories};
use crate::{kernel, reference};
use std::hint::black_box;
use std::time::Instant;

fn sample<T>(count: u32, mut operation: impl FnMut(u32) -> T) -> f64 {
    let start = Instant::now();
    for i in 0..count {
        black_box(operation(i));
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(count)
}

fn paired<T>(label: &str, count: u32, rust: impl Fn(u32) -> T, blood: impl Fn(u32) -> T) {
    sample(count, &rust);
    sample(count, &blood);
    let mut native = [0.0; 12];
    let mut ffi = [0.0; 12];
    for i in 0..native.len() {
        if i % 2 == 0 {
            native[i] = sample(count, &rust);
            ffi[i] = sample(count, &blood);
        } else {
            ffi[i] = sample(count, &blood);
            native[i] = sample(count, &rust);
        }
    }
    println!("KERNEL_NS {label} {count} rust {native:?} blood {ffi:?}");
    native.sort_by(f64::total_cmp);
    ffi.sort_by(f64::total_cmp);
    let median = |times: &[f64; 12]| (times[5] + times[6]) / 2.0;
    println!(
        "{label} median ns/call: Rust {:.3}, Blood + FFI {:.3}",
        median(&native),
        median(&ffi)
    );
}

#[test]
#[ignore = "explicit release benchmark, run separately from regression tests"]
fn compare_kernels() {
    assert!(!cfg!(debug_assertions), "use --release to measure kernels");
    let category = categories()
        .into_iter()
        .find(|c| c.id == CategoryId::DcsSignals)
        .unwrap();
    let from = &category.units[1]; // 4–20 mA
    let to = &category.units[0]; // percent
    assert_eq!(reference::convert(4.0, from, to), 0.0);
    assert_eq!(kernel::convert(20.0, from, to), 100.0);
    let ma = |i| 4.0 + f64::from(i & 1023) / 64.0;
    paired(
        "ma_to_percent",
        1_000_000,
        |i| reference::convert(black_box(ma(i)), black_box(from), black_box(to)),
        |i| kernel::convert(black_box(ma(i)), black_box(from), black_box(to)),
    );
    let samples: Vec<_> = (0..4096).map(ma).collect();
    paired(
        "population_4096",
        1000,
        |_| reference::statistic(Statistic::Population, black_box(&samples)).unwrap(),
        |_| kernel::statistic(Statistic::Population, black_box(&samples)).unwrap(),
    );
}
