//! The app is packed into the program, so the program is built again when the app was.
fn main() {
    println!("cargo:rerun-if-changed=../../../frontend/dist");
}
