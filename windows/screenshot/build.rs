//! Puts the icon, the version and the manifest into the program, and takes over the texts that all platforms share.

#[path = "build/resources.rs"]
mod resources;
#[path = "build/texts.rs"]
mod texts;

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build");
    println!("cargo::rerun-if-changed=resources");
    println!("cargo::rerun-if-changed=../../VERSION");
    let version = fs::read_to_string("../../VERSION").expect("the file VERSION is there");
    println!("cargo::rustc-env=SCREENSHOT_VERSION={}", version.trim());
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo names a folder"));
        fs::write(output.join("texts.rs"), texts::generate()).expect("the texts can be written");

        let file = output.join("Screenshot.res");
        fs::write(&file, resources::compile()).expect("the resources can be written");
        println!("cargo::rustc-link-arg-bins={}", file.display());
        // Libraries come from the system's folder only, never from the one where the program happens to be.
        println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        println!("cargo::rustc-link-arg-bins=/MANIFEST:NO");
    }
}
