//! As much of HTTP as a service needs for a few tests.

use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

/// Of a request, in bytes.
const LONGEST: u64 = 32 << 20;

/// What somebody wants.
pub struct Order {
    pub method: String,
    pub path: String,
    pub body: String,
}

pub struct Answer<'a> {
    pub stream: &'a TcpStream,
    /// Before each piece.
    pub pause: Duration,
}

pub fn read(stream: &TcpStream) -> io::Result<Order> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut input = BufReader::new(stream).take(LONGEST);
    let mut line = String::new();
    input.read_line(&mut line)?;
    let mut words = line.split(' ').map(str::to_owned);
    let (method, path) = words.next().zip(words.next()).ok_or(ErrorKind::InvalidData)?;
    let mut length = 0;
    loop {
        line.clear();
        input.read_line(&mut line)?;
        let Some((name, value)) = line.split_once(':') else { break };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().map_err(|_| ErrorKind::InvalidData)?;
        }
    }
    let mut body = String::new();
    input.take(length).read_to_string(&mut body)?;
    Ok(Order { method, path, body })
}

impl Answer<'_> {
    pub fn whole(&self, status: u16, retry_after: Option<u32>, body: &str) -> io::Result<()> {
        let retry_after = retry_after.map_or(String::new(), |seconds| format!("Retry-After: {seconds}\r\n"));
        let (mut output, length) = (self.stream, body.len());
        let answer = format!(
            "HTTP/1.1 {status} Pretended\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\
             {retry_after}Connection: close\r\n\r\n{body}"
        );
        output.write_all(answer.as_bytes())
    }

    /// Each event as soon as it is there.
    pub fn stream(&self, events: &[String]) -> io::Result<()> {
        let mut output = self.stream;
        output.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\
              Connection: close\r\n\r\n",
        )?;
        for event in events {
            thread::sleep(self.pause);
            output.write_all(format!("{:x}\r\n{event}\r\n", event.len()).as_bytes())?;
        }
        output.write_all(b"0\r\n\r\n")
    }
}
