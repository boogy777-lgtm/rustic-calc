#![windows_subsystem = "windows"]

#[cfg(windows)]
#[path = "../../../src/platform/appearance.rs"]
mod appearance;

#[allow(dead_code)]
#[path = "../../../src/ui/classic.rs"]
mod classic;

#[path = "../../../src/ui/content_scale.rs"]
mod content_scale;
mod date;
mod png;
mod presentation;
mod slint_app;
#[path = "../../../src/platform/updates.rs"]
mod updates;
mod viewport;

slint::include_modules!();

fn main() {
    let options = rustic_calc_app::startup::LaunchOptions::parse(std::env::args().skip(1));
    let screenshot = options.screenshot.clone();
    if let Err(error) = slint_app::run(options) {
        if let Some(path) = screenshot {
            let _ = std::fs::write(format!("{path}.error"), error.to_string());
        } else {
            eprintln!("{error}");
        }
        std::process::exit(1);
    }
}
