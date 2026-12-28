//! Differential tests link both numerical implementations into the test executable.
use crate::engine::{Op, ProgOp, Statistic, prog_mask};
use crate::{kernel, reference, units};

fn compare(actual: f64, expected: f64) {
    if expected.is_nan() {
        assert!(actual.is_nan());
    } else if !expected.is_finite() || expected == 0.0 {
        assert_eq!(actual.to_bits(), expected.to_bits());
    } else {
        assert!(
            (actual - expected).abs() <= 2e-14 * expected.abs(),
            "{actual} != {expected}"
        );
    }
}

#[test]
fn binary_operations_match_rust() {
    for op in [
        Op::Add,
        Op::Sub,
        Op::Mul,
        Op::Div,
        Op::Pow,
        Op::Root,
        Op::Mod,
    ] {
        for a in [-4.25, -0.0, 0.0, 0.5, 1.0, 16.0, 123.25, f64::MAX] {
            for b in [-3.0, -0.5, 0.25, 1.0, 2.0, 3.75] {
                compare(kernel::binary(op, a, b), reference::binary(op, a, b));
            }
        }
    }
}

#[test]
fn programmer_wrap_mask_shift_and_rotate_match_rust() {
    use ProgOp::*;
    for width in [8, 16, 32, 64] {
        let mask = prog_mask(width);
        let bits = u64::from(width);
        for op in [Add, Sub, Mul, Div, Mod, And, Or, Xor, Lsh, Rsh, Rol, Ror] {
            for a in [0, 1, 0x55, mask >> 1, mask >> 1 << 1, mask] {
                for b in [0, 1, 2, bits - 1, bits, bits + 1, mask] {
                    if b == 0 && matches!(op, Div | Mod) {
                        continue;
                    }
                    assert_eq!(
                        kernel::word(op, a, b, width),
                        reference::word(op, a, b, width),
                        "{width} {op:?} {a} {b}"
                    );
                }
            }
        }
    }
}

#[test]
fn all_ordered_unit_pairs_match_rust() {
    for category in units::categories() {
        for from in &category.units {
            for to in &category.units {
                for x in [-40.0, 0.0, 12.5, 1e-8, 100.0, 1e308] {
                    assert_eq!(
                        kernel::convert(x, from, to).to_bits(),
                        reference::convert(x, from, to).to_bits(),
                        "{x}: {} -> {}",
                        from.name,
                        to.name
                    );
                }
            }
        }
    }
}

#[test]
fn statistics_and_six_fuel_targets_match_rust() {
    for data in [
        &[0.0, 0.0][..],
        &[0.25, -3.0, 172.0, 0.25],
        &[1e14, 1.0, -1e14],
    ] {
        for op in [
            Statistic::Sum,
            Statistic::SumSquares,
            Statistic::Population,
            Statistic::Sample,
        ] {
            compare(
                kernel::statistic(op, data).unwrap(),
                reference::statistic(op, data).unwrap(),
            );
        }
    }
    for l100 in [true, false] {
        for target in 0..3 {
            compare(
                kernel::fuel(l100, target, 350.0, 25.0, 7.5),
                reference::fuel(l100, target, 350.0, 25.0, 7.5),
            );
        }
    }
}
