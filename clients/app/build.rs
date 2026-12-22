fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=drivon.manifest");
    // The program's icon, version and manifest are resources only Windows has.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("icon.ico")
            .set_manifest_file("drivon.manifest")
            .set("ProductName", "DriVon")
            .set("FileDescription", "DriVon")
            .set("LegalCopyright", "MIT. Based on Freefall (c) its contributors.");
        if let Err(e) = r.compile() {
            println!("cargo:warning=no icon or manifest in the program: {e}");
        }
    }
}
