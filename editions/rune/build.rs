#[allow(dead_code)]
#[path = "../../build.rs"]
mod winres;

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winres::compile_resources_with_common_controls(
            std::path::Path::new("../../assets"),
            "Rustic Calc (Rune)",
            "RusticCalc-Rune.exe",
        );
    }
}
