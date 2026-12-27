// The camera helper uses five GStreamer functions; no development package needed.
fn main() {
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    // Building for ARM64 on the PC: dev-tools/arm64/cross-env.sh.
    let other = std::env::var("HOST") != std::env::var("TARGET");
    let root = std::env::var("PKG_CONFIG_SYSROOT_DIR").ok().filter(|_| other).unwrap_or_default();
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_SYSROOT_DIR");
    println!("cargo:rustc-link-arg-bin=satchel-camera={root}/usr/lib/{arch}-linux-gnu/libgstreamer-1.0.so.0");
    println!("cargo:rerun-if-changed=build.rs");
}
