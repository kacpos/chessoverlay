fn main() {
    // GTK layer shell must precede libwayland-client in the dynamic link order
    // so its Wayland function shims are used.
    println!("cargo:rustc-link-lib=dylib=gtk4-layer-shell");
}
