//! The boundary between the shared core and the platform apps.
//!
//! Control calls go through UniFFI, pixels through the C ABI in `include/screenshot_core.h`.

mod animation;
mod control;
mod erase;
mod history;
mod marks;
#[cfg(target_vendor = "apple")]
mod memory;
mod pixels;
mod redact;
mod stitch;
mod text;
mod translate;

uniffi::setup_scaffolding!("screenshot_core");

/// Version of the core library, shown in diagnostics.
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// Version of the C ABI. Bumped whenever `screenshot_core.h` changes incompatibly.
#[unsafe(no_mangle)]
pub extern "C" fn sc_abi_version() -> u32 {
    2
}
