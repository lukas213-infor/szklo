//! Wbudowuje bibliotekę szklo_tap.dll do szklo.exe, żeby był jeden plik do uruchomienia.
//! Najpierw trzeba zbudować bibliotekę: `cargo build --release -p szklo_tap`.

use std::path::PathBuf;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(ma_tap)");
    println!("cargo:rerun-if-env-changed=SZKLO_TAP_DLL");

    let sciezka = std::env::var("SZKLO_TAP_DLL").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
            .join("target")
            .join("release")
            .join("szklo_tap.dll")
    });
    println!("cargo:rerun-if-changed={}", sciezka.display());

    if sciezka.exists() {
        println!("cargo:rustc-env=SZKLO_TAP_DLL={}", sciezka.display());
        println!("cargo:rustc-cfg=ma_tap");
    } else {
        println!(
            "cargo:warning=Brak {} – szklo.exe nie ukryje tła paska Windows 11. \
             Zbuduj najpierw: cargo build --release -p szklo_tap",
            sciezka.display()
        );
    }
}
