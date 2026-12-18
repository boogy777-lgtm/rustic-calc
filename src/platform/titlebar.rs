use std::ffi::c_void;
use windows_sys::Win32::Foundation::{BOOL, HWND};
use windows_sys::Win32::Graphics::Dwm;

/// Applies the immersive dark title bar when available.
pub fn set_dark_titlebar(hwnd: HWND, dark: bool) {
    let value: BOOL = if dark { 1 } else { 0 };
    // The local BOOL remains valid for the duration of this synchronous DWM call.
    unsafe {
        Dwm::DwmSetWindowAttribute(
            hwnd,
            Dwm::DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &value as *const BOOL as *const c_void,
            std::mem::size_of::<BOOL>() as u32,
        );
    }
}
