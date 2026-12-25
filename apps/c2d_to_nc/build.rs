//! Intègre l'icône et les informations de version dans l'exécutable Windows, et prépare l'À propos
//! commun aux logiciels FeBe (`build_commun.rs`).
//! Sans outil de ressources (rc.exe absent), le build continue avec un simple avertissement.

include!("build_commun.rs");

fn main() {
    a_propos_commun(
        "../../../_commun",
        "../../assets",
        "../../Cargo.lock",
        &["eframe", "egui", "geo", "rusqlite", "flate2", "serde_json", "rfd", "image"],
    );
    let icon = "../../assets/c2d_to_nc.ico";
    println!("cargo:rerun-if-changed={icon}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(icon)
        .set("ProductName", "c2d_to_nc")
        .set("FileDescription", "c2d_to_nc - projet .c2d vers G-code Grbl")
        .set("LegalCopyright", "(c) 2026 Emmanuel Firre - GPL-3.0-or-later");
    if let Err(e) = res.compile() {
        println!("cargo:warning=icône non intégrée : {e}");
    }
}
