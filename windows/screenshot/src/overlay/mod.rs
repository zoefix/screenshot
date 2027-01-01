//! What covers the monitors while something is selected.

mod access;
mod badge;
mod bar;
mod curtain;
mod glass;
mod hints;
mod icons;
mod input_method;
mod loupe;
mod marks;
mod palette;
pub mod placement;
mod ruler;
mod shade;

pub use access::{About, Part, Seen, Stop, distance, name_of, size};
pub use bar::{Button, parts, show_tip, tool_name};
pub use curtain::{Curtain, Drawn, Words, pixels};
pub use glass::Glass;
pub use hints::Sheet;
pub use icons::Icon;
pub use input_method::{Said, hear, is_allowed, place_candidates, said};
pub use marks::{Marks, pieces};
pub use palette::Pick;
