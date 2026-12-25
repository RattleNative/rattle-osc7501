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

    // Serde is only used by the JSON bridge. Keep its attributes out of native Rattle.
    let model = out.join("model.rs");
    let mut source = fs::read_to_string(&model).unwrap();
    let attrs = r#"#[cfg_attr(
    any(target_arch = "wasm32", all(test, feature = "bridge-tests")),
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]"#;
    for item in [
        "pub enum State {",
        "pub enum Kind {",
        "pub struct Report {",
        "pub struct Capabilities {",
        "pub enum Message {",
        "pub enum Terminator {",
    ] {
        assert_eq!(source.matches(item).count(), 1, "expected one {item}");
        source = source.replace(item, &format!("{attrs}\n{item}"));
    }
    fs::write(model, source).unwrap();
}
