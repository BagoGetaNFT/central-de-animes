fn main() {
    println!("cargo:rerun-if-changed=telas");
    tauri_build::build()
}
