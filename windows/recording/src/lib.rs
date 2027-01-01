//! What the program that stays open says to the one that records, and the other way around.
//!
//! `screenshot-recorder.exe` is the only program that uses Media Foundation, sounds, cameras and the graphics card for
//! video. It is started for one purpose, talks over its standard input and output, and gives everything back when it ends:
//! with `--record` it makes a movie, with `--replay` it keeps the last seconds of a display, and with `--export` it makes
//! something else of a movie. `--devices` prints the microphones and cameras as `Devices` and ends, and `--repair <file>`
//! makes a movie whole that was left behind by a sudden end, and prints it as `Recorded`.
//!
//! A message is one line of JSON, and some have bytes behind them. When the standard input ends, nobody wants anything
//! any more: what was recorded so far stays in its folder and can be rescued.

mod job;
mod messages;
mod movie;

pub use job::{Codec, LEAST_SIDE, RecordJob, Recorded, Sound, Source, movie_size};
pub use messages::{CameraLook, Device, Devices, Ending, FromRecorder, NamedDevice, Problem, ToRecorder};
pub use movie::{FromExport, MovieAbout, MovieFormat, MovieJob, ToExport};

/// What a movie is called in the folder of its job as long as it is being made.
pub const UNFINISHED: &str = "recording.mp4";

/// The program that records, next to the one that is running.
pub const RECORDER: &str = "screenshot-recorder.exe";
