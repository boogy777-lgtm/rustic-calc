//! Native operations for validated inputs. No runtime backend selection.
use crate::engine::{prog_mask, Op, ProgOp, Statistic};
use crate::units::Unit;

pub(crate) fn binary(op: Op, a: f64, b: f64) -> f64 {
    match op {
        Op::Add => a + b,
        Op::Sub => a - b,
        Op::Mul => a * b,
        Op::Div => a / b,
        Op::Pow => a.powf(b),
        Op::Root => a.powf(1.0 / b),
        Op::Mod => a % b,
    }
}

pub(crate) fn word(op: ProgOp, a: u64, b: u64, word: u8) -> Option<u64> {
    let mask = prog_mask(word);
    let result = match op {
        ProgOp::Add => a.wrapping_add(b),
        ProgOp::Sub => a.wrapping_sub(b),
        ProgOp::Mul => a.wrapping_mul(b),
        ProgOp::Div => a / b,
        ProgOp::Mod => a % b,
        ProgOp::And => a & b,
        ProgOp::Or => a | b,
        ProgOp::Xor => a ^ b,
        ProgOp::Lsh => {
            if b >= word as u64 {
                0
            } else {
                a << b
            }
        }
        ProgOp::Rsh => {
            if b >= word as u64 {
                0
            } else {
                a >> b
            }
        }
        ProgOp::Rol => {
            let bits = word as u32;
            let shift = (b % bits as u64) as u32;
            if shift == 0 {
                a
            } else {
                ((a << shift) | (a >> (bits - shift))) & mask
            }
        }
        ProgOp::Ror => {
            let bits = word as u32;
            let shift = (b % bits as u64) as u32;
            if shift == 0 {
                a
            } else {
                ((a >> shift) | (a << (bits - shift))) & mask
            }
        }
    };
    Some(result & mask)
}

pub(crate) fn statistic(op: Statistic, data: &[f64]) -> Option<f64> {
    Some(match op {
        Statistic::Sum => data.iter().sum(),
        Statistic::SumSquares => data.iter().map(|v| v * v).sum(),
        Statistic::Population | Statistic::Sample => {
            let mean = data.iter().sum::<f64>() / data.len() as f64;
            let divisor = data.len() - usize::from(op == Statistic::Sample);
            let variance =
                data.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / divisor as f64;
            variance.sqrt()
        }
    })
}

pub(crate) fn convert(value: f64, from: &Unit, to: &Unit) -> f64 {
    let base = value * from.factor + from.offset;
    (base - to.offset) / to.factor
}

pub(crate) fn fuel(l100: bool, target: usize, distance: f64, fuel: f64, rate: f64) -> f64 {
    match (l100, target) {
        (false, 0) => fuel * rate,
        (false, 1) => distance / rate,
        (false, 2) => distance / fuel,
        (true, 0) => fuel * 100.0 / rate,
        (true, 1) => distance * rate / 100.0,
        (true, 2) => fuel * 100.0 / distance,
        _ => unreachable!("validated fuel worksheet target"),
    }
}
