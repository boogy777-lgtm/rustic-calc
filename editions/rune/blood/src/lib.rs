//! Build the same Rust sessions against Blood's native arithmetic exports.
//! The ordinary calc-app crate never links or loads the experimental DLL.
mod kernel;
// The imported files belong to the 2021 edition. Format them in calc-app,
// so the 2024 edition of the Rune host cannot rewrite their style.
#[rustfmt::skip]
#[path = "../../../../crates/calc-app/src/shared.rs"]
mod shared;
pub use shared::*;

#[cfg(test)]
mod parity;
#[cfg(test)]
#[rustfmt::skip]
#[path = "../../../../crates/calc-app/src/kernel.rs"]
mod reference;

#[cfg(test)]
mod timing;
