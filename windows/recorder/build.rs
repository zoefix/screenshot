//! Puts the version and the manifest into the program, and lets it begin on editions of Windows that lack some
//! libraries.

#[path = "build/resources.rs"]
mod resources;

use std::env;
use std::fs;
use std::path::PathBuf;

/// These are loaded when something in them is called for the first time. Those of Media Foundation do not exist in the
/// editions of Windows with an N in their name, and the others are not needed for everything that the program does.
const LATER: [&str; 6] = ["avrt.dll", "d3dcompiler_47.dll", "mf.dll", "mfplat.dll", "mfreadwrite.dll", "mmdevapi.dll"];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build");
    println!("cargo::rerun-if-changed=../../VERSION");
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        let version = fs::read_to_string("../../VERSION").expect("the file VERSION is there");
        let file = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo names a folder")).join("recorder.res");
        fs::write(&file, resources::compile(version.trim())).expect("the resources can be written");
        println!("cargo::rustc-link-arg-bins={}", file.display());
        println!("cargo::rustc-link-arg-bins=/MANIFEST:NO");
        // Libraries come from the system's folder only, never from the one where the program happens to be. Those that
        // are loaded later follow what the program itself says about that.
        println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        println!("cargo::rustc-link-arg-bins=delayimp.lib");
        for library in LATER {
            println!("cargo::rustc-link-arg-bins=/DELAYLOAD:{library}");
        }
    }
}
