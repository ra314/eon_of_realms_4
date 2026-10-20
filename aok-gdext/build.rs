//! Marks Cargo's target directory with `.gdignore`, so the Godot project at the repository root
//! does not scan build output. The extension library is still loaded from there (`aok.gdextension`).

use std::path::PathBuf;

fn main() {
    let mut dir = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    while !dir.join("CACHEDIR.TAG").exists() {
        if !dir.pop() {
            return;
        }
    }
    let _ = std::fs::write(dir.join(".gdignore"), "");
}
