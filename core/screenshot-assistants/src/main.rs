//! Asks the assistants on this computer for translations. The app starts one of these for every translation, and for
//! its settings. See `speech` for what the two say to each other.

use std::env;
use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use screenshot_assistants::{
    Assistant, Effort, Pick, Setup, Stop, Trouble, Work, answer, answer_trouble, give_up, tell, tell_trouble,
};

const USAGE: &str = "\
Usage: screenshot-assistants look [<assistant>...]
       screenshot-assistants translate <assistant> [<model> [<effort>]]

Assistants: codex, agy, dsh, qwen";

fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(code) = screenshot_assistants::keep() {
        std::process::exit(code);
    }
    let rights = give_up();
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let Some(order) = Order::read(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(64);
    };
    if let Err(trouble) = rights {
        order.refuse(&trouble, &mut io::stdout());
        return ExitCode::FAILURE;
    }
    let Ok(work) = Work::new() else { return ExitCode::FAILURE };
    match order {
        Order::Look(assistants) => {
            // Whoever has asked is gone when the input ends.
            let is_over = Arc::new(AtomicBool::new(false));
            let stop = Stop::when({
                let is_over = is_over.clone();
                move || is_over.load(Ordering::Relaxed)
            });
            thread::spawn(move || {
                let _ = io::copy(&mut io::stdin(), &mut io::sink());
                is_over.store(true, Ordering::Relaxed);
            });
            let setup = |assistant: Assistant| Setup {
                assistant,
                pick: None,
                work: work.path().join(assistant.command()),
                program: None,
            };
            tell(&assistants, setup, &mut io::stdout(), &stop);
        }
        Order::Translate(assistant, pick) => {
            let setup = Setup { assistant, pick, work: work.path().join(assistant.command()), program: None };
            answer(&setup, io::stdin(), &mut io::stdout());
        }
    }
    ExitCode::SUCCESS
}

#[derive(Debug, PartialEq, Eq)]
enum Order {
    Look(Vec<Assistant>),
    Translate(Assistant, Option<Pick>),
}

impl Order {
    fn read(args: &[&str]) -> Option<Self> {
        match args {
            ["look"] => Some(Self::Look(Assistant::ALL.into())),
            ["look", names @ ..] => {
                names.iter().map(|name| Assistant::named(name)).collect::<Option<_>>().map(Self::Look)
            }
            ["translate", name] => Some(Self::Translate(Assistant::named(name)?, None)),
            ["translate", name, model] => Some(Self::Translate(Assistant::named(name)?, Some(Pick::new(model, None)?))),
            ["translate", name, model, effort] => {
                let pick = Pick::new(model, Some(Effort::named(effort)?))?;
                Some(Self::Translate(Assistant::named(name)?, Some(pick)))
            }
            _ => None,
        }
    }

    /// Nobody is asked, for this reason.
    fn refuse(&self, trouble: &Trouble, output: &mut dyn Write) {
        match self {
            Self::Look(assistants) => tell_trouble(assistants, trouble, output),
            Self::Translate(..) => answer_trouble(trouble, output),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders() {
        let pick = |effort| Pick::new("gpt-6-luna", effort);
        for (args, wanted) in [
            (&["look"][..], Some(Order::Look(Assistant::ALL.into()))),
            (&["look", "agy", "qwen"], Some(Order::Look(vec![Assistant::Agy, Assistant::Qwen]))),
            (&["translate", "dsh"], Some(Order::Translate(Assistant::Dsh, None))),
            (&["translate", "codex", "gpt-6-luna"], Some(Order::Translate(Assistant::Codex, pick(None)))),
            (
                &["translate", "codex", "gpt-6-luna", "low"],
                Some(Order::Translate(Assistant::Codex, pick(Some(Effort::Low)))),
            ),
            (&[], None),
            (&["look", "claude"], None),
            (&["translate"], None),
            (&["translate", "claude"], None),
            (&["translate", "codex", "--help"], None),
            (&["translate", "codex", "gpt-6-luna", "a lot"], None),
            (&["translate", "codex", "gpt-6-luna", "low", "x"], None),
        ] {
            assert_eq!(Order::read(args), wanted, "{args:?}");
        }
    }
}
