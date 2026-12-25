//! Rust compatibility build of the Rattle OSC 7501 library.
include!(concat!(env!("OUT_DIR"), "/lib.rs"));

#[cfg(any(target_arch = "wasm32", all(test, feature = "bridge-tests")))]
mod adapter;
