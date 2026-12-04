fn main() {
    println!("cargo:rustc-check-cfg=cfg(network, values(\"local\", \"test\"))");
    println!("cargo:rerun-if-env-changed=CONTRACT_ASSETS_DIR");
    if let Ok(path) = std::env::var("CONTRACT_ASSETS_DIR") {
        println!("cargo:rerun-if-changed={path}");
    }
}
