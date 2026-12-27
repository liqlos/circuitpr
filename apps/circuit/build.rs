use std::{env, fs, path::PathBuf};

fn main() {
    let bundle = "../studio/dist/index.html";
    println!("cargo:rerun-if-changed={bundle}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let html = fs::read(bundle).unwrap_or_default();
    fs::write(out.join("ui.html"), html).unwrap();
}
