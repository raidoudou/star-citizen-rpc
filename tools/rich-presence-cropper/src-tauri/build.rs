fn main() {
    // The icons are embedded at build time (Windows resource and window icon):
    // without this, replacing them leaves the old ones in the exe.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build();
}
