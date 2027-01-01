//! Arranges the monitors of a throwaway test machine. Never run it on a computer that somebody uses.
//!
//! displays <width>x<height>@<scale in percent>[+hdr] ...
//!
//! The monitors are taken in the order of the display configuration and put next to each other.

#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
use windows_only::arrange;

#[cfg(windows)]
mod windows_only;

#[cfg(windows)]
fn main() {
    arrange();
}

#[cfg(not(windows))]
fn main() {}
