#[allow(dead_code)]
#[path = "../../build.rs"]
mod winres;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(blood_rune)");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winres::compile_resources_with_common_controls(
            std::path::Path::new("../../assets"),
            "Rustic Calc (Rune)",
            "RusticCalc-Rune.exe",
        );
    }
}
