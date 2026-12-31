//! Freezes monitors. The slow part, asking the system for a capture session, happens long before the hot key is pressed.
//!
//! The device draws on the processor. A real one would bring the driver of the graphics card into this process, which
//! stays open for weeks: that costs tens of megabytes that never come back, and the first picture is no faster.

mod device;
mod plain;
mod session;
mod window;

pub use device::Gpu;
pub use plain::{look_at, photograph};
pub use session::{Session, is_discreet};
pub use window::photograph_window;
