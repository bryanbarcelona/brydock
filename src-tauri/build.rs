fn main() {
    // The catalogue is compiled in, so an edit to it has to rebuild.
    println!("cargo:rerun-if-changed=../public/catalog.json");
    tauri_build::build()
}
