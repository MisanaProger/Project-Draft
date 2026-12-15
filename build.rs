//! Значок и сведения о программе для Windows (.exe). На других системах — ничего.

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo.ico")
            .set("ProductName", "Project Draft")
            .set("FileDescription", "Project Draft — начертательная геометрия")
            .set("LegalCopyright", "MIT");
        // без компилятора ресурсов (кросс-сборка без windres) — просто без значка
        if let Err(e) = res.compile() {
            println!("cargo:warning=значок .exe не добавлен: {e}");
        }
    }
}
