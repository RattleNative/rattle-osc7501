//! Build the same contract-free sources used for LLVM coverage.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo::rerun-if-changed=../tests/compat.sh");
    println!("cargo::rerun-if-changed=../osc7501/src");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let status = Command::new("bash")
        .arg("../tests/compat.sh")
        .arg(&out)
        .status()
        .expect("Run the compatibility build with Bash");
    assert!(status.success());
    // An included module cannot introduce crate-level documentation.
    let root = out.join("lib.rs");
    let source = fs::read_to_string(&root).unwrap();
    fs::write(root, source.replacen("//!", "//", 1)).unwrap();
}
