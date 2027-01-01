//! The way to a program on this computer, without any library of the system. Windows has a better one for everything.
//! This one is for tests, and for trying the program out on other systems.

use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use crate::stop::Stop;
use crate::web::{Arrival, Destination, Head, Web, WebProblem, WebRequest};

/// Of a line in front of an answer, in bytes.
const LONGEST_LINE: u64 = 1 << 16;
const MOST_LINES: usize = 200;
/// How often somebody who waits for an answer looks whether it is still wanted.
const MOMENT: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct Nearby;

/// How an answer ends.
enum Length {
    /// With the connection.
    Open,
    Known(u64),
    /// Every piece says how long it is.
    Chunked,
}

type Hear<'a> = &'a mut dyn FnMut(Arrival<'_>) -> bool;

/// A connection that can be given up while nothing comes. On Windows nobody can wake up a thread that reads from one.
struct Incoming<'a> {
    stream: &'a TcpStream,
    patience: Duration,
    stop: &'a Stop,
}

impl Read for Incoming<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let end = Instant::now() + self.patience;
        loop {
            match self.stream.read(buffer) {
                Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    if self.stop.is_over() || Instant::now() >= end {
                        return Err(ErrorKind::TimedOut.into());
                    }
                }
                result => return result,
            }
        }
    }
}

impl Web for Nearby {
    fn send(&self, request: &WebRequest<'_>, hear: &mut dyn FnMut(Arrival<'_>) -> bool) -> Result<(), WebProblem> {
        let to = Destination::of(request.url).filter(|to| to.is_local && !to.is_encrypted);
        let to = to.ok_or(WebProblem::Unreachable)?;
        let host = to.host.trim_matches(['[', ']']);
        let stream = TcpStream::connect((host, to.port)).map_err(|_| WebProblem::Unreachable)?;
        let result = ask(&stream, &to, request).and_then(|()| answer(&stream, request, hear));
        if request.stop.is_over() {
            return Err(WebProblem::Stopped);
        }
        result.map_err(|error| match error.kind() {
            ErrorKind::TimedOut => WebProblem::Late,
            _ => WebProblem::Broken,
        })
    }
}

fn ask(mut stream: &TcpStream, to: &Destination<'_>, request: &WebRequest<'_>) -> io::Result<()> {
    stream.set_read_timeout(Some(MOMENT))?;
    stream.set_write_timeout(Some(request.patience))?;
    let (method, length) = (if request.body.is_empty() { "GET" } else { "POST" }, request.body.len());
    let (headers, Destination { host, port, path, .. }) = (request.lines().ok_or(ErrorKind::InvalidInput)?, to);
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Length: {length}\r\n{headers}\
         Connection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(request.body)
}

fn answer(stream: &TcpStream, request: &WebRequest<'_>, hear: Hear<'_>) -> io::Result<()> {
    let incoming = Incoming { stream, patience: request.patience, stop: request.stop };
    let (mut input, end) = (BufReader::new(incoming), Instant::now() + request.longest);
    let (mut head, mut length);
    loop {
        let first = line(&mut input)?;
        let status = first.split(' ').nth(1).and_then(|status| status.parse().ok()).ok_or(ErrorKind::InvalidData)?;
        (head, length) = (Head { status, retry_after: None }, Length::Open);
        for _ in 0..MOST_LINES {
            let header = line(&mut input)?;
            let Some((name, value)) = header.split_once(':') else { break };
            match (name.to_ascii_lowercase().as_str(), value.trim()) {
                ("retry-after", value) => head.retry_after = Some(value.to_owned()),
                ("content-length", value) => {
                    length = Length::Known(value.parse().map_err(|_| ErrorKind::InvalidData)?);
                }
                ("transfer-encoding", value) if value.eq_ignore_ascii_case("chunked") => length = Length::Chunked,
                _ => {}
            }
        }
        // Some say first that they are going to answer.
        if head.status >= 200 {
            break;
        }
    }
    if !hear(Arrival::Head(head)) {
        return Ok(());
    }
    match length {
        Length::Open => pass_on(&mut input, None, end, hear).map(|_| ()),
        Length::Known(length) => pass_on(&mut input, Some(length), end, hear).map(|_| ()),
        Length::Chunked => loop {
            let size = line(&mut input)?;
            let size = size.split(';').next().unwrap_or_default().trim();
            let size = u64::from_str_radix(size, 16).map_err(|_| ErrorKind::InvalidData)?;
            if size == 0 || !pass_on(&mut input, Some(size), end, hear)? {
                return Ok(());
            }
            line(&mut input)?;
        },
    }
}

/// Hands on so many bytes as they come, or all that there are. Returns whether somebody wants more.
fn pass_on(input: &mut impl Read, length: Option<u64>, end: Instant, hear: Hear<'_>) -> io::Result<bool> {
    let mut left = length.unwrap_or(u64::MAX);
    let mut buffer = [0; 8_192];
    while left > 0 {
        let count = input.by_ref().take(left).read(&mut buffer)?;
        if count == 0 {
            return if length.is_none() { Ok(false) } else { Err(ErrorKind::UnexpectedEof.into()) };
        }
        if Instant::now() > end {
            return Err(ErrorKind::TimedOut.into());
        }
        if !hear(Arrival::Piece(&buffer[..count])) {
            return Ok(false);
        }
        left -= count as u64;
    }
    Ok(true)
}

/// Without its end. An end of the connection is none of a line.
fn line(input: &mut impl BufRead) -> io::Result<String> {
    let mut line = Vec::new();
    input.by_ref().take(LONGEST_LINE).read_until(b'\n', &mut line)?;
    let line = line.strip_suffix(b"\n").ok_or(ErrorKind::UnexpectedEof)?;
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    String::from_utf8(line.to_vec()).map_err(|_| ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, TcpListener};
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::stop::Stop;

    /// What becomes of an answer: the status, the body, and how it ended.
    fn heard(answer: &'static [u8]) -> (u16, Vec<u8>, Result<(), WebProblem>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let url = format!("http://{}/v1/models", listener.local_addr().unwrap());
        let host = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut input = BufReader::new(stream.try_clone().unwrap());
            while !line(&mut input).unwrap().is_empty() {}
            stream.write_all(answer).unwrap();
        });
        let (stop, patience) = (Stop::default(), Duration::from_secs(10));
        let request = WebRequest { url: &url, headers: &[], body: &[], patience, longest: patience, stop: &stop };
        let (mut status, mut body) = (0, Vec::new());
        let result = Nearby.send(&request, &mut |arrival| {
            match arrival {
                Arrival::Head(head) => status = head.status,
                Arrival::Piece(piece) => body.extend_from_slice(piece),
            }
            true
        });
        host.join().unwrap();
        (status, body, result)
    }

    #[test]
    fn an_answer_may_end_in_three_ways() {
        assert_eq!(heard(b"HTTP/1.1 200 OK\r\n\r\nall of it"), (200, b"all of it".to_vec(), Ok(())));
        assert_eq!(heard(b"HTTP/1.1 404 No\r\nContent-Length: 3\r\n\r\nallx"), (404, b"all".to_vec(), Ok(())));
        let chunked = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
            3\r\nall\r\n6;x=y\r\n of it\r\n0\r\n\r\n";
        assert_eq!(heard(chunked), (200, b"all of it".to_vec(), Ok(())));
    }

    #[test]
    fn notices_when_something_is_missing() {
        let broken = Err(WebProblem::Broken);
        assert_eq!(heard(b"HTTP/1.1 200 OK\r\nContent-Length: 30\r\n\r\nall"), (200, b"all".to_vec(), broken));
        assert_eq!(heard(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n").2, broken);
        assert_eq!(heard(b"nonsense\r\n\r\n"), (0, Vec::new(), broken));
        assert_eq!(heard(b""), (0, Vec::new(), broken));
    }

    #[test]
    fn goes_nowhere_else() {
        let (stop, patience) = (Stop::default(), Duration::from_secs(10));
        for url in ["https://localhost/", "https://example.com/", "http://example.com/", ""] {
            let request = WebRequest { url, headers: &[], body: &[], patience, longest: patience, stop: &stop };
            assert_eq!(Nearby.send(&request, &mut |_| true), Err(WebProblem::Unreachable), "{url}");
        }
    }
}
