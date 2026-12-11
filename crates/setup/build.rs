use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=cadthumb_setup.res");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let res = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
            .join("cadthumb_setup.res");
        println!("cargo:rustc-link-arg={}", res.display());
    }
}
