//! Runs a service that only pretends to have a model, so that translations can be tried without a real one and without
//! a key. It says where it is, and then goes on until somebody stops it. Put the address into the settings as that of a
//! model on this computer, or of another compatible service, with any name for the model.

use std::error::Error;
use std::process::ExitCode;
use std::time::Duration;
use std::{env, fs, thread};

use screenshot_translator::pretend::{Habits, Pretend};

const USAGE: &str = "\
Usage: pretend [--port <number>] [--words <file>] [--busy <count>] [--refuse <part>]... [--slow <milliseconds>]

--port    Where it listens. Any free port without this.
--words   A JSON object with translations by their originals. Everything else comes back between ⟪ and ⟫.
--busy    So many requests at the beginning are too many for it, and may come again after a second.
--refuse  Does not accept image_url, response_format, reasoning_effort, temperature, max_tokens or stream.
--slow    How long it takes for each piece of an answer.";

fn main() -> ExitCode {
    let run = || -> Result<(), Box<dyn Error>> {
        let (port, habits) = read(env::args().skip(1))?;
        let pretend = Pretend::start(port, habits)?;
        println!("{}", pretend.endpoint());
        loop {
            thread::park();
        }
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}\n\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn read(mut arguments: impl Iterator<Item = String>) -> Result<(u16, Habits), Box<dyn Error>> {
    let (mut port, mut habits) = (0, Habits::default());
    while let Some(name) = arguments.next() {
        let value = arguments.next().ok_or_else(|| format!("there is nothing behind {name}"))?;
        match name.as_str() {
            "--port" => port = value.parse()?,
            "--words" => habits.words = serde_json::from_str(&fs::read_to_string(&value)?)?,
            "--busy" => habits.busy = value.parse()?,
            "--refuse" => habits.refuses.push(value),
            "--slow" => habits.pause = Duration::from_millis(value.parse()?),
            _ => return Err(format!("nobody knows {name}").into()),
        }
    }
    Ok((port, habits))
}
