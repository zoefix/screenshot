//! Makes sure that nobody can give the program other libraries than those of the system.

use std::env;

/// These are loaded when something in them is called for the first time. Only translations need them, so whoever only
/// reads a picture has nothing in memory that could draw or reach the network.
const LATER: [&str; 4] = ["d2d1.dll", "dwrite.dll", "windowscodecs.dll", "winhttp.dll"];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        // Those that are loaded before the program begins. It sees to the others itself.
        println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        println!("cargo::rustc-link-arg-bins=delayimp.lib");
        for library in LATER {
            println!("cargo::rustc-link-arg-bins=/DELAYLOAD:{library}");
        }
    }
}
