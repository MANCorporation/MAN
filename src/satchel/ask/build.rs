// The camera helper uses five GStreamer functions; no development package needed.
fn main() {
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    println!("cargo:rustc-link-arg-bin=satchel-camera=/usr/lib/{arch}-linux-gnu/libgstreamer-1.0.so.0");
    println!("cargo:rerun-if-changed=build.rs");
}
