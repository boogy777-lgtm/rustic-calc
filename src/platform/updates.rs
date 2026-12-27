//! Shared desktop updater. The calculator application crate remains pure.
//! Checking is user-initiated; downloading and launching are distinct choices.
#[path = "updates/feed.rs"]
mod feed;
pub use feed::Edition;

#[cfg(windows)]
#[path = "updates/native.rs"]
mod native;

#[cfg(windows)]
pub fn check(edition: Edition, lang: rustic_calc_app::i18n::Lang, current: &'static str) {
    native::check(edition, lang, current);
}

// Rune's headless validation can compile on Linux, but distributed editions
// and their release assets are Windows x64 only.
#[cfg(not(windows))]
pub fn check(_edition: Edition, lang: rustic_calc_app::i18n::Lang, _current: &'static str) {
    use rustic_calc_app::i18n::Lang;
    eprintln!(
        "{}",
        match lang {
            Lang::Ru => "Обновление доступно только для Windows x64.",
            Lang::En => "Updates are available only for Windows x64.",
        }
    );
}
