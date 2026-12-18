use windows_sys::Win32::System::Registry;

/// Windows app mode for the native frontend and offscreen Rune screenshots.
pub fn system_prefers_dark() -> bool {
    let mut data = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: NUL-terminated static names, a DWORD-sized output buffer and
    // valid size pointer. A missing value leaves the default light appearance.
    let status = unsafe {
        Registry::RegGetValueW(
            Registry::HKEY_CURRENT_USER,
            windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            Registry::RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    status == 0 && data == 0
}
