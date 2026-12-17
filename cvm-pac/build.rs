use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_CVM012X").is_some() && env::var_os("CARGO_FEATURE_RT").is_some() {
        let device = "src/gen/cvm012x/device.x";
        println!("cargo:rerun-if-changed={device}");
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::copy(device, out.join("device.x"))
            .expect("Run `make -C svd pac` before building cvm-pac");
        println!("cargo:rustc-link-search={}", out.display());
    }
}
