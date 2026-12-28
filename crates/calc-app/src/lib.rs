//! Calculator logic and session state shared by desktop frontends.
#![forbid(unsafe_code)]

mod kernel;
#[path = "shared.rs"]
mod shared;
pub use shared::*;
