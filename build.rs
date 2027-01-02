/// Adds the icon, the version and the manifest to the program.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets");
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set_manifest_file("assets/manifest.xml")
        .set("CompanyName", "InnoXx")
        .set("ProductName", "ListaUI")
        .set("FileDescription", "ListaUI")
        .set("OriginalFilename", "ListaUI.exe")
        .set("LegalCopyright", "GPL-3.0")
        .compile()
        .expect("cannot add the resources");
}
