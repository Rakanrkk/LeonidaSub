use std::{env, fs, path::PathBuf};

fn main() {
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
    }
    let empty = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("empty");
    fs::write(&empty, []).unwrap();
    for name in ["LEONIDA_PROGRAM", "LEONIDA_LIBRARY"] {
        println!("cargo:rerun-if-env-changed={name}");
        let path = match env::var_os(name) {
            Some(value) => {
                let path = PathBuf::from(value).canonicalize().unwrap();
                println!("cargo:rerun-if-changed={}", path.display());
                path
            }
            None => empty.clone(),
        };
        println!("cargo:rustc-env={name}={}", path.display());
    }
}
