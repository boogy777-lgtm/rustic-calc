//! Respect the Windows accessibility setting for client-area animations.

use windows_sys::Win32::UI::WindowsAndMessaging as wm;

pub fn animations_enabled() -> bool {
    let mut enabled = 0i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL into the supplied buffer.
    // The local remains live for the duration of this synchronous call.
    let ok = unsafe {
        wm::SystemParametersInfoW(
            wm::SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    ok != 0 && enabled != 0
}
