use embed_manifest::{embed_manifest, new_manifest};

/// The default manifest declares per-monitor DPI awareness and Windows 10/11 support.
fn main() {
    embed_manifest(new_manifest("ListaUI")).expect("cannot embed the manifest");
    println!("cargo:rerun-if-changed=build.rs");
}
