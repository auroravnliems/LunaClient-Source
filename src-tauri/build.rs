fn main() {
    // Đổi branding/brands.json thì build lại lõi.
    println!("cargo:rerun-if-changed=../branding/brands.json");
    tauri_build::build()
}
