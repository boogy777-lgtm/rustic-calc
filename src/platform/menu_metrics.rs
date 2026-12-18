//! Measure the two Win32 menu bars once per content scale, without an HWND.
use super::metrics;
use super::{Lang, MenuMetrics};
use windows_sys::Win32::Foundation::SIZE;
use windows_sys::Win32::Graphics::Gdi::*;

pub fn make_font(size: i32, weight: i32, scale: f32) -> HFONT {
    let height = -((size as f32 * scale).round() as i32).max(1);
    let family = metrics::FONT_FAMILY
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect::<Vec<u16>>();
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            family.as_ptr(),
        )
    }
}

pub(super) fn measure(scale: f32) -> Option<MenuMetrics> {
    let font = make_font(metrics::FONT_BODY, FW_NORMAL as i32, scale);
    if font.is_null() {
        return None;
    }
    // Only the copied dimensions survive this call. Restore the selected
    // object before deleting either the temporary font or its memory DC.
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            DeleteObject(font);
            return None;
        }
        let old = SelectObject(dc, font);
        let mut metric: TEXTMETRICW = std::mem::zeroed();
        let ok = !old.is_null() && GetTextMetricsW(dc, &mut metric) != 0;
        let widths = [Lang::Ru, Lang::En].map(|lang| {
            super::menu_labels(lang).map(|name| {
                let text: Vec<_> = name.encode_utf16().collect();
                let mut size = std::mem::zeroed::<SIZE>();
                GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size);
                size.cx
            })
        });
        SelectObject(dc, old);
        DeleteDC(dc);
        DeleteObject(font);
        (ok && widths.iter().flatten().all(|w| *w > 0)).then_some(MenuMetrics {
            widths,
            line: metric.tmHeight,
        })
    }
}
