//! Stands in for GitHub in the tests of the setup. It has no part in any release.
//!
//! - `serve <folder>` offers the files of a folder to this computer alone. It says at which address, and then what
//!   everybody asks for. What is in `<name>.redirect` is where `<name>` can be found instead.
//! - `sign <SHA256SUMS.txt> [number]` signs with a key that is made of nothing but this number. The apps of the tests
//!   know the one of 7.

use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use ed25519_compact::KeyPair;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match run(&arguments.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[&str]) -> Result<()> {
    match arguments {
        ["serve", folder] => serve(Path::new(folder)),
        ["sign", file] => sign(file, 7),
        ["sign", file, number] => sign(file, number.parse()?),
        _ => Err("usage: release-fixture serve <folder> | sign <file> [number]".into()),
    }
}

fn sign(file: &str, number: u8) -> Result<()> {
    let signature = KeyPair::from_seed([number; 32].into()).sk.sign(fs::read(file)?, None);
    let digits: String = signature.iter().map(|byte| format!("{byte:02x}")).collect();
    fs::write(format!("{file}.sig"), format!("{digits}\n"))?;
    Ok(())
}

fn serve(folder: &Path) -> Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    say(&format!("http://{}", listener.local_addr()?))?;
    for stream in listener.incoming() {
        // Whoever hangs up in the middle does not stop it.
        if let Err(error) = stream.and_then(|stream| answer(&stream, folder)) {
            say(&error.to_string())?;
        }
    }
    Ok(())
}

fn answer(mut stream: &TcpStream, folder: &Path) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut lines = BufReader::new(stream).lines();
    let order = lines.next().transpose()?.unwrap_or_default();
    // The headers do not matter, but they have to be read before the connection can be closed.
    while lines.next().transpose()?.is_some_and(|line| !line.is_empty()) {}
    say(&order)?;

    let name = order.split(' ').nth(1).unwrap_or_default().trim_start_matches('/');
    let is_name =
        !name.starts_with('.') && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"-._".contains(&letter));
    if !order.starts_with("GET /") || !is_name {
        return write!(stream, "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    if let Ok(place) = fs::read_to_string(folder.join(format!("{name}.redirect"))) {
        let place = place.trim();
        return write!(
            stream,
            "HTTP/1.1 302 Found\r\nLocation: {place}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
    }
    let Ok(content) = fs::read(folder.join(name)) else {
        return write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", content.len())?;
    stream.write_all(&content)
}

/// Whoever listens gets every line at once.
fn say(line: &str) -> io::Result<()> {
    let mut out = io::stdout();
    writeln!(out, "{line}")?;
    out.flush()
}
