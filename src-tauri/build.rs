fn main() {
    println!("cargo:rerun-if-changed=binaries/source2.exe");
    tauri_build::build()
}
