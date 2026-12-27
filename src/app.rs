use crate::actions::Action;
use crate::engine::Mode;
use crate::i18n::Lang;
use crate::platform::{self, WindowHandler};
#[cfg(test)]
use crate::ui::classic::menu_required_width;
use crate::ui::classic::slide::{WidthSlide, FRAME_INTERVAL};
use crate::ui::classic::{self, Command};
use crate::ui::palette::{self, Palette, ThemeMode};
use crate::ui::{metrics, Canvas, Fonts, Hit, Rect, Ui};
use crate::views::{Shared, ViewManager};
use rustic_calc_app::startup::mode_shortcut;
use std::time::Instant;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{
    DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC,
};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const SCREENSHOT_TIMER: usize = 1;
const WIDTH_TIMER: usize = 2;

pub struct App {
    hwnd: HWND,
    dpi: u32,
    fonts: Fonts,
    manager: ViewManager,
    shared: Shared,
    hits: Vec<Hit>,
    hot: Option<u64>,
    pressed: Option<u64>,
    hot_menu: Option<usize>,
    pressed_menu: Option<usize>,
    last_menu: Option<usize>,
    menu_hits: Vec<Rect>,
    mode: Mode,
    width_slide: Option<(WidthSlide, Mode)>,
    screenshot: Option<String>,
    palette: &'static Palette,
    system_dark: bool,
    control_brush: HBRUSH,
}

impl App {
    pub fn new(mode: Mode, screenshot: Option<String>, lang: Lang, theme: ThemeMode) -> Self {
        let mut shared = Shared::new();
        shared.lang = lang;
        shared.theme = theme;
        let system_dark = platform::system_prefers_dark();
        let palette = palette::resolve(theme, system_dark);
        let dark = theme.is_dark(system_dark);
        shared.dark = dark;
        platform::set_control_palette(palette);
        Self {
            hwnd: std::ptr::null_mut(),
            dpi: crate::ui::dpi::BASE_DPI,
            fonts: Fonts::new(crate::ui::dpi::BASE_DPI),
            manager: ViewManager::new(),
            shared,
            hits: Vec::new(),
            hot: None,
            pressed: None,
            hot_menu: None,
            pressed_menu: None,
            last_menu: None,
            menu_hits: Vec::new(),
            mode,
            width_slide: None,
            screenshot,
            palette,
            system_dark,
            control_brush: platform::solid_brush(palette.control_bg),
        }
    }

    fn menu_bar_height(&self) -> i32 {
        platform::menu_bar_height(self.dpi, self.fonts.body_height)
    }

    pub fn preferred_client_size(&self, mode: Mode) -> (i32, i32) {
        let (w, h) = classic::client_size(mode, crate::ui::DpiScale::new(self.dpi).factor());
        (w as i32, h as i32)
    }

    fn preferred_size_px(&self) -> (i32, i32) {
        let (w, h) = self.preferred_client_size(self.mode);
        (platform::scale(w, self.dpi), platform::scale(h, self.dpi))
    }

    fn draw_menu_bar(&mut self, canvas: &mut Canvas, width: i32) {
        let bar_h = self.menu_bar_height();
        if bar_h <= 0 || width <= 0 {
            return;
        }
        let scale = self.shared.scale;
        let labels = classic::menu_labels(self.shared.lang);
        let widths = labels.map(|label| canvas.measure(label, self.fonts.body));
        let rects = menu_layout(&widths, width, bar_h, scale);
        let line_ink = canvas.ink_bounds(&labels.join(" "), self.fonts.body);
        canvas.round_rect(
            Rect::new(0, 0, width, bar_h),
            0,
            self.palette.panel,
            self.palette.panel,
        );
        self.menu_hits.clear();
        for (index, label) in labels.iter().enumerate() {
            let rect = rects[index];
            let button = menu_button_rect(rect, scale);
            if menu_title_selected(
                index,
                self.hot_menu,
                self.pressed_menu,
                self.last_menu,
                platform::root_is_open(),
            ) {
                canvas.round_rect(
                    button,
                    crate::ui::dpi::dp_to_px(crate::ui::metrics::RADIUS_ITEM, scale),
                    self.palette.selection_bg,
                    self.palette.selection_bg,
                );
            }
            canvas.text_ink_centered(button, label, self.fonts.body, self.palette.text, line_ink);
            self.menu_hits.push(rect);
        }
        canvas.hline(0, width, bar_h - 1, self.palette.panel_border);
    }

    fn menu_index_at(&self, x: i32, y: i32) -> Option<usize> {
        if y >= self.menu_bar_height() {
            return None;
        }
        self.menu_hits.iter().position(|rect| rect.contains(x, y))
    }

    fn menu_items(&self, index: usize) -> Vec<platform::MenuItem> {
        fn native(item: classic::MenuItem) -> platform::MenuItem {
            let id = match item.command {
                Command::Mode(mode) => platform::mode_command(mode),
                Command::Language(Lang::Ru) => platform::CMD_LANG_RU,
                Command::Language(Lang::En) => platform::CMD_LANG_EN,
                Command::Theme(ThemeMode::System) => platform::CMD_THEME_SYSTEM,
                Command::Theme(ThemeMode::White) => platform::CMD_THEME_WHITE,
                Command::Theme(ThemeMode::Dark) => platform::CMD_THEME_DARK,
                Command::History => platform::CMD_HISTORY,
                Command::Grouping => platform::CMD_GROUPING,
                Command::Copy => platform::CMD_COPY,
                Command::Paste => platform::CMD_PASTE,
                Command::Help => platform::CMD_HELP,
                Command::About => platform::CMD_ABOUT,
                Command::CheckUpdates => platform::CMD_UPDATES,
                Command::Separator => return platform::MenuItem::separator(),
                Command::Worksheets => {
                    return platform::MenuItem::submenu(
                        item.label,
                        item.submenu.into_iter().map(native).collect(),
                    )
                }
            };
            platform::MenuItem::item(item.label, item.accel, id, item.checked, item.enabled)
        }
        classic::menu_items(
            index,
            self.mode,
            self.shared.lang,
            self.shared.theme,
            self.shared.show_history,
            self.shared.grouping,
            index == 1 && platform::clipboard_has_text(),
        )
        .into_iter()
        .map(native)
        .collect()
    }

    fn open_menu(&mut self, index: usize) {
        let Some(rect) = self.menu_hits.get(index).copied() else {
            return;
        };
        let items = self.menu_items(index);
        let style = platform::MenuStyle {
            panel: self.palette.panel,
            border: self.palette.panel_border,
            text: self.palette.text,
            muted: self.palette.muted,
            selection: self.palette.selection_bg,
            selection_text: self.palette.selection_text,
            disabled: self.palette.disabled_text,
            body: self.fonts.body,
            small: self.fonts.small,
            scale: self.shared.scale,
        };
        // The menu bar's bottom border is the last pixel of the bar, so the
        // popup starts exactly at `rect.bottom()` without covering it.
        self.last_menu = Some(index);
        self.hot_menu = None;
        self.pressed_menu = None;
        platform::show_menu(self.hwnd, items, rect.x, rect.bottom(), style);
        platform::redraw(self.hwnd);
    }

    fn set_language(&mut self, lang: Lang) {
        if self.shared.lang == lang {
            return;
        }
        self.shared.lang = lang;
        platform::set_window_title(self.hwnd, lang.text().app_title);
        if let Some(view) = self.manager.active_mut() {
            view.on_exit(&mut self.shared);
            view.on_enter(&mut self.shared);
        }
        platform::invalidate(self.hwnd);
    }

    fn set_theme(&mut self, mode: ThemeMode) {
        if self.shared.theme == mode {
            return;
        }
        self.shared.theme = mode;
        self.apply_palette(palette::resolve(mode, self.system_dark));
        self.sync_theme();
        platform::redraw(self.hwnd);
    }

    fn dark_mode(&self) -> bool {
        self.shared.theme.is_dark(self.system_dark)
    }

    fn sync_theme(&mut self) {
        let dark = self.dark_mode();
        self.shared.dark = dark;
        platform::set_dark_titlebar(self.hwnd, dark);
        platform::theme_children(self.hwnd, dark);
    }

    fn apply_palette(&mut self, palette: &'static Palette) {
        self.palette = palette;
        platform::delete_brush(self.control_brush);
        self.control_brush = platform::solid_brush(palette.control_bg);
        platform::set_control_palette(palette);
    }

    fn switch_mode(&mut self, mode: Mode) {
        if self.manager.active_mode() == Some(mode) {
            return;
        }
        let animate = self.screenshot.is_none()
            && platform::can_slide_width(self.hwnd)
            && classic::animations_enabled();
        self.activate_mode(mode, animate.then(Instant::now));
    }

    fn activate_mode(&mut self, mode: Mode, start: Option<Instant>) {
        let previous = self.mode;
        let keep_width = matches!(
            (previous, mode),
            (Mode::Scientific, Mode::Programmer) | (Mode::Programmer, Mode::Scientific)
        );
        self.mode = mode;
        self.shared.show_history = false;
        let (preferred, h) = self.preferred_size_px();
        let current = platform::client_size(self.hwnd).0;
        // A wide-to-wide change only adjusts height. Keep a custom width or
        // let the ongoing slide reach its destination on the original clock.
        let w = if keep_width {
            self.shared.client.w.max(preferred)
        } else {
            preferred
        };
        if !keep_width || start.is_none() {
            self.stop_slide();
            // Retarget from the last presented physical width, even on a reversal.
            self.width_slide = start
                .and_then(|now| WidthSlide::new(current as f32, w as f32, now))
                .filter(|_| {
                    platform::set_timer(self.hwnd, WIDTH_TIMER, FRAME_INTERVAL.as_millis() as u32)
                })
                .map(|slide| (slide, previous));
        }
        let initial = if self.width_slide.is_some() {
            current
        } else {
            w
        };
        platform::set_client_size_px(self.hwnd, initial, h, self.dpi);
        self.shared.client = client_rect(self.hwnd, self.menu_bar_height());
        // Lay out native child controls once at the destination size.
        if self.width_slide.is_some() {
            self.shared.client.w = w;
        }
        self.manager.activate(mode, &mut self.shared);
        self.hits.clear();
        self.hot = None;
        self.pressed = None;
        platform::invalidate(self.hwnd);
    }

    fn stop_slide(&mut self) {
        if self.width_slide.take().is_some() {
            platform::kill_timer(self.hwnd, WIDTH_TIMER);
            self.shared.slide_width = None;
        }
    }

    fn advance_slide(&mut self, now: Instant) {
        let Some((slide, _)) = self.width_slide else {
            return; // A cancelled timer may still have a queued WM_TIMER.
        };
        let (width, finished) = slide.sample(now);
        if finished {
            self.stop_slide();
        }
        let (current, height) = platform::client_size(self.hwnd);
        let width = width.round() as i32;
        if width != current {
            platform::set_client_size_px(self.hwnd, width, height, self.dpi);
        }
        if finished || width != current {
            platform::invalidate(self.hwnd);
        }
    }

    fn copy(&mut self) {
        let text = self
            .manager
            .active_ref()
            .map(|view| view.display(&self.shared))
            .unwrap_or_default();
        platform::copy_text(self.hwnd, &text);
    }

    fn paste(&mut self) {
        if platform::paste_to_focus(self.hwnd) {
            return;
        }
        if let Some(text) = platform::paste_text(self.hwnd) {
            for ch in text.chars() {
                if let Some(view) = self.manager.active_mut() {
                    view.char(ch, &mut self.shared);
                }
            }
            platform::invalidate(self.hwnd);
        }
    }

    fn toggle_history(&mut self) {
        if !classic::has_history_popup(self.mode) {
            return;
        }
        self.shared.show_history = !self.shared.show_history;
        self.hot = None;
        self.pressed = None;
        platform::invalidate(self.hwnd);
    }

    fn toggle_grouping(&mut self) {
        self.shared.grouping = !self.shared.grouping;
        platform::invalidate(self.hwnd);
    }

    fn show_help(&self) {
        let t = self.shared.text();
        platform::message_box(self.hwnd, t.help_text, t.help_title);
    }

    fn show_about(&self) {
        let t = self.shared.text();
        platform::message_box(self.hwnd, t.about_text, t.about_title);
    }

    fn handle_menu(&mut self, id: u16) -> bool {
        if id == platform::CMD_MENU_PREVIOUS || id == platform::CMD_MENU_NEXT {
            let current = self.last_menu.unwrap_or(0);
            let count = self.menu_hits.len();
            if count != 0 {
                let next = if id == platform::CMD_MENU_NEXT {
                    (current + 1) % count
                } else {
                    (current + count - 1) % count
                };
                self.open_menu(next);
            }
            return true;
        }
        let mode = rustic_calc_app::startup::MODES
            .into_iter()
            .find(|&mode| platform::mode_command(mode) == id);
        if let Some(mode) = mode {
            self.switch_mode(mode);
            return true;
        }
        match id {
            platform::CMD_HISTORY => self.toggle_history(),
            platform::CMD_GROUPING => self.toggle_grouping(),
            platform::CMD_COPY => self.copy(),
            platform::CMD_PASTE => self.paste(),
            platform::CMD_HELP => self.show_help(),
            platform::CMD_ABOUT => self.show_about(),
            platform::CMD_UPDATES => platform::updates::check(
                platform::updates::Edition::Win32,
                self.shared.lang,
                env!("CARGO_PKG_VERSION"),
            ),
            platform::CMD_EXIT => platform::destroy_window(self.hwnd),
            platform::CMD_LANG_RU => self.set_language(Lang::Ru),
            platform::CMD_LANG_EN => self.set_language(Lang::En),
            platform::CMD_THEME_SYSTEM => self.set_theme(ThemeMode::System),
            platform::CMD_THEME_WHITE => self.set_theme(ThemeMode::White),
            platform::CMD_THEME_DARK => self.set_theme(ThemeMode::Dark),
            _ => return false,
        }
        true
    }
}

// Prefer roomy spacing, but distribute the available width before clipping text.
fn menu_layout(widths: &[i32], width: i32, height: i32, scale: f32) -> Vec<Rect> {
    let s = |dp| crate::ui::dpi::dp_to_px(dp, scale);
    let inset = s(crate::ui::metrics::MENU_EDGE_PAD);
    let desired_gap = s(crate::ui::metrics::MENU_ITEM_GAP);
    let desired_pad = s(crate::ui::metrics::MENU_TEXT_PAD_X);
    let n = widths.len() as i32;
    if n == 0 {
        return Vec::new();
    }
    let free = (width - inset * 2 - widths.iter().sum::<i32>()).max(0);
    let gap = desired_gap.min(free / (n * 2 + (n - 1)).max(1));
    let pad = desired_pad.min((free - gap * (n - 1)).max(0) / (2 * n));
    // When a compact window constrains padding, balance the rounding remainder
    // across the two outer edges. Wide menu bars retain native left alignment.
    let used = widths.iter().sum::<i32>() + pad * 2 * n + gap * (n - 1);
    let mut x = if pad < desired_pad {
        (width - used).max(0) / 2
    } else {
        inset
    };
    widths
        .iter()
        .map(|&w| {
            let r = Rect::new(x, 0, w + pad * 2, height);
            x = r.right() + gap;
            r
        })
        .collect()
}

#[cfg(test)]
mod menu_fit_tests {
    use super::{
        dismiss_click_switches, menu_button_rect, menu_layout, menu_required_width,
        menu_title_selected,
    };

    use super::App;
    use crate::{
        actions::Action,
        engine::Mode,
        i18n::Lang,
        platform::{self, WindowHandler},
        ui::palette::ThemeMode,
    };
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Gdi::{GetDC, ReleaseDC, HDC},
        UI::WindowsAndMessaging::*,
    };

    struct PaintWindow(HWND, HDC);
    impl Drop for PaintWindow {
        fn drop(&mut self) {
            unsafe {
                ReleaseDC(self.0, self.1);
                DestroyWindow(self.0);
            }
        }
    }

    fn paint_window() -> PaintWindow {
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                windows_sys::w!("Calc1 hidden paint test"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                640,
                480,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        let window = PaintWindow(hwnd, unsafe { GetDC(hwnd) });
        assert!(!window.1.is_null());
        window
    }

    #[test]
    fn native_slide_keeps_equals_visible_on_reversal_and_stops_for_external_resize() {
        use crate::ui::classic::slide::DURATION;
        use std::time::Instant;

        let window = paint_window();
        let mut app = App::new(Mode::Standard, None, Lang::Ru, ThemeMode::White);
        // SAFETY: this test owns the hidden window until all frames are painted.
        let dpi = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(window.0) };
        app.on_created(window.0, dpi);
        let equals = |app: &mut App| {
            app.on_paint(window.1);
            app.hits
                .iter()
                .find(|h| matches!(h.action, Action::Equals | Action::ProgEquals))
                .unwrap()
                .rect
        };
        let compact = platform::client_size(window.0).0;
        let key = equals(&mut app);
        let start = Instant::now();
        app.activate_mode(Mode::Scientific, Some(start));
        let wide = app.preferred_size_px().0;
        assert_eq!(platform::client_size(window.0).0, compact);
        assert!((equals(&mut app).x - key.x).abs() <= 2);

        let midway = start + DURATION / 2;
        app.advance_slide(midway);
        let current = platform::client_size(window.0).0;
        assert!(compact < current && current < wide);
        let moving = equals(&mut app);
        assert_eq!((moving.w, moving.h), (key.w, key.h));
        assert!(moving.x > key.x && moving.right() <= current);

        app.activate_mode(Mode::Standard, Some(midway));
        assert_eq!(platform::client_size(window.0).0, current);
        assert!((equals(&mut app).x - moving.x).abs() <= 2);
        assert!(!app.hits.iter().any(|h| matches!(h.action, Action::Inv)));
        app.advance_slide(midway + DURATION);
        assert_eq!(equals(&mut app), key);
        assert!(app.width_slide.is_none());

        app.activate_mode(Mode::Scientific, None);
        let manual = wide + 90;
        let height = platform::client_size(window.0).1;
        platform::set_client_size_px(window.0, manual, height, dpi);
        app.on_resize(manual, height);
        let right = equals(&mut app).right();
        app.activate_mode(Mode::Programmer, Some(start));
        assert!(app.width_slide.is_none());
        assert_eq!(platform::client_size(window.0).0, manual);
        assert_eq!(equals(&mut app).right(), right);
        app.activate_mode(Mode::Scientific, Some(start));
        assert!(app.width_slide.is_none());
        assert_eq!(platform::client_size(window.0).0, manual);

        app.activate_mode(Mode::Standard, Some(start));
        app.on_resize(wide, 640);
        app.on_timer(super::WIDTH_TIMER);
        assert!(app.width_slide.is_none());
        assert_eq!(app.shared.client.w, wide);
        app.on_destroy();
    }

    #[test]
    fn native_equals_paints_hover_press_and_release_into_a_gdi_bitmap() {
        let window = paint_window();
        let mut app = App::new(Mode::Standard, None, Lang::Ru, ThemeMode::White);
        app.on_created(window.0, 96);
        let (w, h) = platform::client_size(window.0);
        let frame = crate::ui::Canvas::new(window.1, w, h).unwrap();
        let dc = frame.buffer_dc();
        app.on_paint(dc);
        let key = app
            .hits
            .iter()
            .find(|h| matches!(h.action, Action::Equals))
            .unwrap()
            .rect;
        // Sample below the gloss and above the glyph, away from antialiased edges.
        let (x, y) = (key.x + key.w / 2, key.y + key.h / 4);
        // SAFETY: frame owns the selected bitmap and DC throughout this test.
        let pixel = || unsafe { windows_sys::Win32::Graphics::Gdi::GetPixel(dc, x, y) };
        assert_eq!(pixel(), app.palette.eq_bottom);
        app.on_mouse_move(x, y);
        app.on_paint(dc);
        assert_eq!(pixel(), app.palette.eq_hover);
        app.on_lbutton_down(x, y);
        app.on_paint(dc);
        assert_eq!(pixel(), app.palette.eq_pressed);
        app.on_lbutton_up(x, y);
        app.on_paint(dc);
        assert_eq!(pixel(), app.palette.eq_hover);
        app.on_mouse_leave();
        app.on_paint(dc);
        assert_eq!(pixel(), app.palette.eq_bottom);
        app.on_destroy();
    }

    #[test]
    fn paints_reuse_hit_storage_and_remove_targets_from_the_previous_mode() {
        let window = paint_window();
        let mut app = App::new(Mode::Programmer, None, Lang::Ru, ThemeMode::White);
        app.on_created(window.0, 96);
        app.on_paint(window.1);
        assert!(app
            .hits
            .iter()
            .any(|hit| matches!(hit.action, Action::ProgBit(_))));
        let storage = app.hits.as_ptr();
        let capacity = app.hits.capacity();
        let count = app.hits.len();

        app.on_paint(window.1);
        assert_eq!(app.hits.as_ptr(), storage);
        assert_eq!(app.hits.capacity(), capacity);
        assert_eq!(app.hits.len(), count);

        app.switch_mode(Mode::Standard);
        app.on_paint(window.1);
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_H};
        assert!(app.on_char('7'));
        assert!(app.on_key(VK_H, true));
        assert!(app.shared.show_history);
        app.on_paint(window.1);
        assert!(app.on_key(VK_ESCAPE, false));
        assert!(!app.shared.show_history);
        assert_eq!(app.manager.active_ref().unwrap().display(&app.shared), "7");
        assert!(app.on_key(VK_H, true));
        let key = app.hits[0].rect;
        app.on_lbutton_down(key.x + 1, key.y + 1);
        assert!(app.pressed.is_none());
        assert!(!app.shared.show_history);
        assert_eq!(app.hits.as_ptr(), storage);
        assert_eq!(app.hits.capacity(), capacity);
        assert!(!app.hits.is_empty());
        assert!(app.hits.len() < count);
        assert!(!app
            .hits
            .iter()
            .any(|hit| matches!(hit.action, Action::ProgBit(_))));
        app.on_destroy();
    }

    #[test]
    fn native_date_edits_survive_dpi_round_trip_without_size_accumulation() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_1, VK_E, VK_RETURN};

        let window = paint_window();
        let hwnd = window.0;
        let mut app = App::new(Mode::DateCalculation, None, Lang::Ru, ThemeMode::White);
        app.on_created(hwnd, 96);
        let original_size = app.preferred_client_size(Mode::DateCalculation);
        let value: Vec<u16> = "01.01.2030\0".encode_utf16().collect();
        let edit = unsafe { GetDlgItem(hwnd, 301) };
        assert!(!edit.is_null());
        unsafe {
            SetWindowTextW(edit, value.as_ptr());
        }
        app.on_command(
            301,
            windows_sys::Win32::UI::WindowsAndMessaging::EN_CHANGE as u16,
        );
        for dpi in [144, 192, 240, 288, 384, 168, 120, 72, 96] {
            app.on_dpi(dpi);
            assert_eq!(app.shared.scale, crate::ui::DpiScale::new(dpi).factor());
            let edit = unsafe { GetDlgItem(hwnd, 301) };
            assert_eq!(platform::get_text(edit), "01.01.2030");
        }
        assert_eq!(
            app.preferred_client_size(Mode::DateCalculation),
            original_size
        );

        // Exercise the adapter against hidden native edits, not the user's keyboard.
        assert!(app.on_key(VK_1, true));
        assert!(app.on_key(VK_E, true));
        let from_edit = unsafe { GetDlgItem(hwnd, 301) };
        assert_eq!(platform::get_text(from_edit), "01.01.2030");
        let to_edit = unsafe { GetDlgItem(hwnd, 302) };
        let to: Vec<u16> = "08.01.2030\0".encode_utf16().collect();
        assert!(!to_edit.is_null());
        unsafe { SetWindowTextW(to_edit, to.as_ptr()) };
        assert!(app.on_command(302, EN_CHANGE as u16));
        assert!(app.on_key(VK_RETURN, false));
        let active = app.manager.active_ref().unwrap();
        assert_eq!(
            active.display(&app.shared),
            format!("7 {}", app.shared.text().days_suffix),
        );
        app.on_destroy();
    }

    #[test]
    fn actual_ru_en_fonts_have_full_line_height_and_frame_clearance() {
        use crate::{
            i18n::Lang,
            platform,
            ui::{metrics, Fonts},
        };
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let fonts = Fonts::new(dpi);
            let scale = crate::ui::DpiScale::new(dpi).factor();
            let s = |v: f32| (v * scale).round() as i32;
            for lang in [Lang::Ru, Lang::En] {
                let t = lang.text();
                let widths: Vec<_> = [
                    t.menu_view,
                    t.menu_edit,
                    t.menu_language,
                    t.menu_theme,
                    t.menu_help,
                ]
                .iter()
                .map(|label| platform::text_width(std::ptr::null_mut(), fonts.body, label))
                .collect();
                let width = menu_required_width(&widths, scale);
                let height = platform::menu_bar_height(dpi, fonts.body_height);
                let rects = menu_layout(&widths, width, height, scale);
                assert_eq!(height, s(super::classic::menu_height(scale)));
                let shared_widths = super::classic::menu_widths(lang, scale);
                for (rect, measured) in rects.iter().zip(shared_widths) {
                    assert_eq!(rect.w, s(measured));
                }
                let (client_w, _) =
                    super::classic::client_size(crate::engine::Mode::Standard, scale);
                assert!(s(client_w) >= width);
                assert_eq!(rects[0].x, s(metrics::MENU_EDGE_PAD));
                assert_eq!(
                    width - rects.last().unwrap().right(),
                    s(metrics::MENU_EDGE_PAD)
                );
                for (hit, text_width) in rects.iter().zip(&widths) {
                    let button = menu_button_rect(*hit, scale);
                    assert_eq!(
                        button.h,
                        fonts.body_height + s(metrics::MENU_TEXT_PAD_Y) * 2
                    );
                    assert_eq!(button.w - text_width, s(metrics::MENU_TEXT_PAD_X) * 2);
                }
            }
        }
    }

    #[test]
    fn open_title_survives_hover_and_dismissal_does_not_reopen_same_title() {
        let selected = |open, hot, index| menu_title_selected(index, hot, None, Some(0), open);
        assert!(selected(true, None, 0));
        assert!(selected(true, Some(1), 0));
        assert!(!selected(false, None, 0));
        assert!(!dismiss_click_switches(Some(0), Some(0)));
        assert!(!dismiss_click_switches(Some(0), None));
        assert!(dismiss_click_switches(Some(0), Some(1)));
        assert!(menu_title_selected(1, None, None, Some(1), true));
        assert!(!menu_title_selected(0, None, None, Some(1), true));
    }

    #[test]
    fn measured_labels_fit_compact_bar_at_supported_scales() {
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let scale = crate::ui::DpiScale::new(dpi).factor();
            // Representative measured widths including a long Russian Help label.
            let labels: Vec<_> = [29, 55, 35, 38, 55]
                .into_iter()
                .map(|w| (w as f32 * scale).round() as i32)
                .collect();
            let width = (307.0 * scale).round() as i32;
            let rects = menu_layout(&labels, width, 30, scale);
            assert!(rects.last().unwrap().right() <= width - (4.0 * scale).round() as i32);
            for (r, label) in rects.iter().zip(labels) {
                assert!(r.w >= label);
            }
            assert!(rects.windows(2).all(|w| w[0].right() <= w[1].x));
            let left = rects[0].x;
            let right = width - rects.last().unwrap().right();
            assert!((left - right).abs() <= 1);
        }
    }
}

/// Keep the full-height mouse target, but never paint selection over the
/// separator or its breathing room. Popup anchoring still uses the full bar.
pub(crate) fn menu_button_rect(hit: Rect, scale: f32) -> Rect {
    let gap = crate::ui::dpi::dp_to_px(crate::ui::metrics::MENU_FOOT_GAP, scale);
    Rect::new(hit.x, hit.y + gap, hit.w, (hit.h - gap * 2 - 1).max(0))
}

fn client_rect(hwnd: HWND, menu_bar_h: i32) -> Rect {
    let (w, h) = platform::client_size(hwnd);
    Rect::new(0, menu_bar_h, w, (h - menu_bar_h).max(0))
}

impl WindowHandler for App {
    fn on_created(&mut self, hwnd: HWND, dpi: u32) {
        let dpi = crate::ui::DpiScale::new(dpi).dpi();
        self.hwnd = hwnd;
        self.dpi = dpi;
        self.fonts = Fonts::new(dpi);
        self.shared.attach(hwnd, dpi, self.fonts.body);
        let (w, h) = self.preferred_size_px();
        platform::set_client_size_px(hwnd, w, h, dpi);
        self.shared.client = client_rect(hwnd, self.menu_bar_height());
        platform::set_window_title(hwnd, self.shared.text().app_title);
        self.sync_theme();
        self.manager.activate(self.mode, &mut self.shared);
        if self.screenshot.is_some() {
            platform::set_timer(hwnd, SCREENSHOT_TIMER, 700);
        }
    }

    fn on_paint(&mut self, hdc: HDC) {
        let (w, h) = platform::client_size(self.hwnd);
        let Some(mut canvas) = Canvas::new(hdc, w, h) else {
            return;
        };
        canvas.gradient(
            Rect::new(0, 0, w, h),
            self.palette.bg_top,
            self.palette.bg_bottom,
        );
        self.draw_menu_bar(&mut canvas, w);
        self.shared.slide_width = self.width_slide.map(|_| w);
        let palette = self.palette;
        let scale = self.shared.scale;
        let App {
            manager,
            shared,
            fonts,
            hits,
            hot,
            pressed,
            ..
        } = self;
        if self.mode == Mode::Standard {
            if let Some((_, previous @ (Mode::Scientific | Mode::Programmer))) = self.width_slide {
                // Paint the departing columns only. The active UI below clears
                // these hits and assigns stable IDs to the working numeric keys.
                let mut ui = Ui::new(&mut canvas, fonts, palette, scale, None, None, hits);
                manager.paint_extras(previous, &mut ui, shared);
            }
        }
        let mut ui = Ui::new(&mut canvas, fonts, palette, scale, *hot, *pressed, hits);
        if let Some(view) = manager.active_mut() {
            view.paint(&mut ui, shared);
            if shared.show_history && classic::has_history_popup(view.mode()) {
                let w = ui.s(metrics::SIDEBAR_W);
                let m = ui.s(metrics::MARGIN);
                let history = view.history();
                let recent = &history[history.len().saturating_sub(metrics::HISTORY_VISIBLE)..];
                ui.history(
                    Rect::new(
                        shared.slide_width.unwrap_or(shared.client.right()) - w - m,
                        shared.client.y + m,
                        w,
                        ui.s(metrics::HISTORY_POPUP_H),
                    ),
                    recent,
                    shared.text().menu_history,
                    None,
                );
            }
        }
        canvas.present();
    }

    fn on_resize(&mut self, width: i32, height: i32) {
        // Only external resizes reach here. Never fight a user drag or maximize.
        self.stop_slide();
        if width <= 0 || height <= 0 {
            return;
        }
        let bar_h = self.menu_bar_height();
        self.shared.client = Rect::new(0, bar_h, width, (height - bar_h).max(0));
        if let Some(view) = self.manager.active_mut() {
            view.on_resize(&mut self.shared);
        }
        platform::invalidate(self.hwnd);
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        if let Some(index) = self.menu_index_at(x, y) {
            platform::set_hand_cursor(false);
            if platform::root_is_open() && self.last_menu != Some(index) {
                platform::close_menus();
                self.open_menu(index);
                return;
            }
            if self.hot_menu != Some(index) {
                self.hot_menu = Some(index);
                self.hot = None;
                platform::invalidate(self.hwnd);
            }
            return;
        }
        if self.shared.show_history {
            platform::set_hand_cursor(false);
            return;
        }
        if self.hot_menu.take().is_some() {
            platform::invalidate(self.hwnd);
        }
        let id = Ui::hit_at(&self.hits, x, y).map(|hit| hit.id);
        platform::set_hand_cursor(id.is_some());
        if id != self.hot {
            if self.hot.is_none() {
                platform::track_mouse_leave(self.hwnd);
            }
            self.hot = id;
            platform::invalidate(self.hwnd);
        }
    }

    fn on_mouse_leave(&mut self) {
        if self.hot.take().is_some() {
            platform::invalidate(self.hwnd);
        }
    }

    fn on_lbutton_down(&mut self, x: i32, y: i32) {
        // The first click after an open popup dismisses it, exactly like a
        // native menu. Do not also press the menu title or a key underneath.
        // Clicking a different menu-bar title still switches to that menu.
        if platform::take_dismiss_click() {
            let target = self.menu_index_at(x, y);
            let switch = dismiss_click_switches(self.last_menu, target);
            if !switch {
                self.hot_menu = None;
                self.pressed_menu = None;
                self.pressed = None;
                platform::invalidate(self.hwnd);
                return;
            }
        }
        if let Some(index) = self.menu_index_at(x, y) {
            self.hot_menu = Some(index);
            self.pressed_menu = Some(index);
            self.hot = None;
            self.pressed = None;
            platform::invalidate(self.hwnd);
            return;
        }
        self.pressed_menu = None;
        if self.shared.show_history {
            self.toggle_history();
            return;
        }
        let id = Ui::hit_at(&self.hits, x, y).map(|hit| hit.id);
        self.hot = id;
        self.pressed = id;
        platform::invalidate(self.hwnd);
    }

    fn on_lbutton_up(&mut self, x: i32, y: i32) {
        if let Some(index) = self.pressed_menu {
            self.pressed_menu = None;
            if self.menu_index_at(x, y) == Some(index) {
                self.open_menu(index);
            } else {
                self.hot_menu = None;
                platform::invalidate(self.hwnd);
            }
            return;
        }
        if self.shared.show_history {
            return;
        }
        let hit = Ui::hit_at(&self.hits, x, y);
        let pressed = self.pressed;
        self.pressed = None;
        if let Some(hit) = hit {
            if pressed == Some(hit.id) {
                if let Some(view) = self.manager.active_mut() {
                    view.action(hit.action, &mut self.shared);
                }
            }
        }
        self.hot = Ui::hit_at(&self.hits, x, y).map(|hit| hit.id);
        platform::invalidate(self.hwnd);
    }

    fn on_key(&mut self, vk: u16, ctrl: bool) -> bool {
        if !ctrl && vk == VK_ESCAPE && self.shared.show_history {
            self.toggle_history();
            return true;
        }
        if !ctrl && vk == VK_F10 {
            self.open_menu(0);
            return true;
        }
        if !ctrl
            && vk == VK_RETURN
            && matches!(
                self.mode,
                Mode::DateCalculation | Mode::Worksheet(_) | Mode::Coordinates
            )
        {
            if let Some(view) = self.manager.active_mut() {
                view.action(Action::Calculate, &mut self.shared);
                platform::invalidate(self.hwnd);
            }
            return true;
        }
        if ctrl {
            // Accept only Win32 letter/digit virtual keys, not ASCII lowercase
            // values that overlap other virtual keys such as the numeric pad.
            if let VK_0..=VK_9 | VK_A..=VK_Z = vk {
                if let Some(mode) = mode_shortcut(vk as u8) {
                    self.switch_mode(mode);
                    return true;
                }
            }
            match vk {
                VK_C => {
                    self.copy();
                    return true;
                }
                VK_V => {
                    self.paste();
                    return true;
                }
                VK_H => {
                    self.toggle_history();
                    return true;
                }
                _ => {}
            }
        }
        if vk == VK_F1 {
            self.show_help();
            return true;
        }
        if let Some(view) = self.manager.active_mut() {
            if view.key(vk, ctrl, &mut self.shared) {
                platform::invalidate(self.hwnd);
                return true;
            }
        }
        false
    }

    fn on_char(&mut self, ch: char) -> bool {
        if ch < ' ' {
            return false;
        }
        if let Some(view) = self.manager.active_mut() {
            let handled = view.char(ch, &mut self.shared);
            if handled {
                platform::invalidate(self.hwnd);
            }
            handled
        } else {
            false
        }
    }

    fn on_command(&mut self, id: u16, code: u16) -> bool {
        if self.handle_menu(id) {
            return true;
        }
        if let Some(view) = self.manager.active_mut() {
            let handled = view.command(id, code, &mut self.shared);
            if handled {
                if let Some(rect) = view.command_rect(id, &self.shared) {
                    platform::invalidate_rect(
                        self.hwnd,
                        rect.x,
                        rect.y,
                        rect.right(),
                        rect.bottom(),
                    );
                } else {
                    platform::invalidate(self.hwnd);
                }
            }
            handled
        } else {
            false
        }
    }

    fn on_timer(&mut self, id: usize) {
        if id == WIDTH_TIMER {
            self.advance_slide(Instant::now());
            return;
        }
        if id != SCREENSHOT_TIMER {
            return;
        }
        platform::kill_timer(self.hwnd, SCREENSHOT_TIMER);
        if let Some(path) = self.screenshot.take() {
            if let Err(err) = platform::capture_window_png(self.hwnd, &path) {
                let _ = std::fs::write(format!("{path}.error"), err);
            }
        }
        platform::destroy_window(self.hwnd);
    }

    fn on_focus(&mut self) {}

    fn on_wheel(&mut self, _delta: i16) {}

    fn on_dpi(&mut self, dpi: u32) {
        let dpi = crate::ui::DpiScale::new(dpi).dpi();
        if self.dpi == dpi {
            return;
        }
        self.stop_slide();
        // Popup MenuStyle borrows HFONTs. Destroy it before dropping old fonts.
        platform::close_menus();
        self.menu_hits.clear();
        self.hot_menu = None;
        self.pressed_menu = None;
        self.dpi = dpi;
        if let Some(view) = self.manager.active_mut() {
            view.on_exit(&mut self.shared);
        }
        self.fonts = Fonts::new(dpi);
        self.shared.attach(self.hwnd, dpi, self.fonts.body);
        self.shared.client = client_rect(self.hwnd, self.menu_bar_height());
        if let Some(view) = self.manager.active_mut() {
            view.on_enter(&mut self.shared);
        }
        platform::invalidate(self.hwnd);
    }

    fn on_setting_change(&mut self) {
        if self.width_slide.is_some() && !classic::animations_enabled() {
            self.stop_slide();
            let (w, h) = self.preferred_size_px();
            platform::set_client_size_px(self.hwnd, w, h, self.dpi);
            platform::invalidate(self.hwnd);
        }
        let system_dark = platform::system_prefers_dark();
        if system_dark == self.system_dark {
            return;
        }
        self.system_dark = system_dark;
        if self.shared.theme == ThemeMode::System {
            let palette = palette::resolve(ThemeMode::System, system_dark);
            self.apply_palette(palette);
            self.sync_theme();
            platform::redraw(self.hwnd);
        }
    }

    fn min_client_size(&self) -> (i32, i32) {
        self.preferred_client_size(self.mode)
    }

    fn control_colors(&self) -> (u32, u32) {
        (self.palette.control_bg, self.palette.control_text)
    }

    fn measure_combo_item(&mut self, item: &mut MEASUREITEMSTRUCT) -> bool {
        item.itemHeight = self.shared.s(crate::ui::metrics::COMBO_ITEM_H).max(1) as u32;
        true
    }

    fn draw_combo_item(&mut self, item: &mut DRAWITEMSTRUCT) -> bool {
        let is_field = item.itemID == u32::MAX;
        let text = if is_field {
            let index = platform::combo_selected(item.hwndItem);
            platform::combo_item_text(item.hwndItem, index)
        } else {
            platform::combo_item_text(item.hwndItem, item.itemID as usize)
        };
        let selected = !is_field && item.itemState & ODS_SELECTED != 0;
        let (bg, fg) = if selected {
            (self.palette.selection_bg, self.palette.selection_text)
        } else {
            (self.palette.control_bg, self.palette.control_text)
        };
        platform::fill_rect(item.hDC, item.rcItem, bg);
        let pad = self.shared.s(crate::ui::metrics::PAD_PANEL);
        let arrow = if is_field {
            platform::combo_arrow_width(item.hwndItem)
        } else {
            0
        };
        let mut rect = item.rcItem;
        rect.left += pad;
        rect.right -= arrow + pad;
        platform::draw_text(
            item.hDC,
            &mut rect,
            &text,
            self.fonts.body,
            fg,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        true
    }

    fn control_brush(&self) -> HBRUSH {
        self.control_brush
    }

    fn on_destroy(&mut self) {
        self.stop_slide();
        platform::kill_timer(self.hwnd, SCREENSHOT_TIMER);
        platform::close_menus();
        self.manager.shutdown(&mut self.shared);
        platform::delete_brush(self.control_brush);
        self.control_brush = std::ptr::null_mut();
    }
}

fn menu_title_selected(
    index: usize,
    hot: Option<usize>,
    pressed: Option<usize>,
    last: Option<usize>,
    open: bool,
) -> bool {
    hot == Some(index) || pressed == Some(index) || (open && last == Some(index))
}

fn dismiss_click_switches(last: Option<usize>, target: Option<usize>) -> bool {
    matches!(target, Some(index) if last != Some(index))
}
