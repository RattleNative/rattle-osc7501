//! Rust compatibility build of the Rattle OSC 7501 library.
include!(concat!(env!("OUT_DIR"), "/lib.rs"));

#[cfg(target_arch = "wasm32")]
mod adapter;
