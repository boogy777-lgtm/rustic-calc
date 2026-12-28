#[allow(dead_code)]
#[path = "../../../build.rs"]
mod winres;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(blood_rune)");
    println!("cargo:rustc-cfg=blood_rune");
    println!("cargo:rerun-if-env-changed=RUSTIC_BLOOD_LIB");
    let lib = std::env::var("RUSTIC_BLOOD_LIB")
        .expect("Build the native kernel first with scripts/Build-BloodRune.ps1");
    println!("cargo:rustc-link-search=native={lib}");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rerun-if-changed={lib}/rustic_blood.lib");
        winres::compile_resources_with_common_controls(
            std::path::Path::new("../../../assets"),
            "Rustic Calc (Blood + Rune)",
            "RusticCalc-BloodRune.exe",
        );
    }
}
