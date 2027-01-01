//! Puts the version of the app and its description into the program.

#[path = "build/resources.rs"]
mod resources;

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build");
    println!("cargo::rerun-if-changed=../../VERSION");
    println!("cargo::rerun-if-env-changed=SCREENSHOT_TEST_VERSION");
    let mut version = fs::read_to_string("../../VERSION").expect("the file VERSION is there");
    // A test of updating needs an older and a newer one of this program.
    if env::var_os("CARGO_FEATURE_TESTING").is_some() {
        version = env::var("SCREENSHOT_TEST_VERSION").unwrap_or(version);
    }
    let version = version.trim();
    println!("cargo::rustc-env=SCREENSHOT_VERSION={version}");

    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        let file = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo names a folder")).join("updater.res");
        fs::write(&file, resources::compile(version)).expect("the resources can be written");
        println!("cargo::rustc-link-arg-bin=screenshot-updater={}", file.display());
        println!("cargo::rustc-link-arg-bin=screenshot-updater=/MANIFEST:NO");
        // Libraries come from the system's folder only, never from the one where the program happens to be.
        println!("cargo::rustc-link-arg-bin=screenshot-updater=/DEPENDENTLOADFLAG:0x800");
    }
}
