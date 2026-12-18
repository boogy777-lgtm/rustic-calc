//! Only the clock and the initial Windows scale come from outside Rune.
use rustic_calc_app::units::Date;

#[cfg(windows)]
pub fn today() -> Date {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut time = std::mem::MaybeUninit::<SYSTEMTIME>::uninit();
    // SAFETY: GetLocalTime writes a complete SYSTEMTIME to this valid out pointer.
    let time = unsafe {
        GetLocalTime(time.as_mut_ptr());
        time.assume_init()
    };
    Date::new(time.wYear.into(), time.wMonth.into(), time.wDay.into()).expect("valid local date")
}

#[cfg(windows)]
pub fn initial_scale() -> f32 {
    // SAFETY: this query has no arguments or lifetime requirements. Rune's
    // actual monitor scale takes over once the window is created.
    unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.0 }
}

// Host-only headless tests and PNG previews use UTC and a 1:1 viewport.
#[cfg(not(windows))]
pub fn today() -> Date {
    use std::time::{SystemTime, UNIX_EPOCH};
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400;
    Date::new(1970, 1, 1)
        .unwrap()
        .add_days(days as i64)
        .unwrap()
}

#[cfg(not(windows))]
pub fn initial_scale() -> f32 {
    1.0
}

#[cfg(windows)]
#[path = "../../../src/platform/appearance.rs"]
mod appearance;
#[cfg(windows)]
pub use appearance::system_prefers_dark;

#[cfg(not(windows))]
pub fn system_prefers_dark() -> bool {
    false
}
