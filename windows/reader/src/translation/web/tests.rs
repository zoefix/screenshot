//! Windows talks to a program on this computer here, and nothing leaves that.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread::{self, JoinHandle};

use screenshot_translator::Stop;

use super::*;

/// Longer than any of this takes.
const LONG: Duration = Duration::from_secs(60);

/// Somebody who listens to one request and then does something. Returns the address, and in the end what was asked for.
fn host(work: impl FnOnce(&mut TcpStream) + Send + 'static) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let url = format!("http://{}/v1/models?limit=9", listener.local_addr().unwrap());
    let asked = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(LONG)).unwrap();
        let mut input = BufReader::new(stream.try_clone().unwrap());
        let (mut text, mut length) = (String::new(), 0);
        while !text.ends_with("\r\n\r\n") {
            let start = text.len();
            assert!(input.read_line(&mut text).unwrap() > 0, "the request ends too early");
            if let Some(("content-length", value)) = text[start..].to_ascii_lowercase().split_once(": ") {
                length = value.trim().parse().unwrap();
            }
        }
        input.take(length).read_to_string(&mut text).unwrap();
        work(&mut stream);
        text
    });
    (url, asked)
}

fn request<'a>(url: &'a str, stop: &'a Stop) -> WebRequest<'a> {
    WebRequest { url, headers: &[], body: &[], patience: LONG, longest: LONG, stop }
}

/// The beginning of the answer, all of its text, and how it ended.
fn heard(web: &WinHttp, request: &WebRequest<'_>) -> (Head, String, Outcome<()>) {
    let (mut head, mut body) = (Head::default(), Vec::new());
    let outcome = web.send(request, &mut |arrival| {
        match arrival {
            Arrival::Head(new) => head = new,
            Arrival::Piece(piece) => body.extend_from_slice(piece),
        }
        true
    });
    (head, String::from_utf8(body).unwrap(), outcome)
}

/// What becomes of an answer.
fn answered(answer: &'static str) -> (Head, String, Outcome<()>) {
    let (url, asked) = host(move |stream| stream.write_all(answer.as_bytes()).unwrap());
    let result = heard(&WinHttp::default(), &request(&url, &Stop::default()));
    asked.join().unwrap();
    result
}

#[test]
fn a_request_goes_out_as_it_is() {
    let (url, asked) = host(|stream| stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").unwrap());
    let headers = [("User-Agent", "Screenshot"), ("Authorization", "Bearer sk-1")];
    let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned()));
    let stop = Stop::default();
    let request = WebRequest { headers: &headers, body: "文字".as_bytes(), ..request(&url, &stop) };
    let (head, body, outcome) = heard(&WinHttp::default(), &request);
    assert_eq!((head, body.as_str(), outcome), (Head { status: 200, retry_after: None }, "ok", Ok(())));
    let asked = asked.join().unwrap();
    assert!(asked.starts_with("POST /v1/models?limit=9 HTTP/1.1\r\n") && asked.ends_with("\r\n\r\n文字"), "{asked}");
    assert!(asked.contains("User-Agent: Screenshot\r\n") && asked.contains("Authorization: Bearer sk-1\r\n"));
    assert!(!asked.contains("Cookie") && !asked.contains("Windows"));
}

/// The second part only comes when somebody has heard the first one.
#[test]
fn an_answer_comes_piece_by_piece() {
    let (go_on, wait) = mpsc::channel();
    let (url, asked) = host(move |stream| {
        stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\none\r\n").unwrap();
        wait.recv().unwrap();
        stream.write_all(b"3\r\ntwo\r\n0\r\n\r\n").unwrap();
    });
    let (mut pieces, stop) = (Vec::new(), Stop::default());
    let outcome = WinHttp::default().send(&request(&url, &stop), &mut |arrival| {
        if let Arrival::Piece(piece) = arrival {
            pieces.push(piece.to_vec());
            let _ = go_on.send(());
        }
        true
    });
    assert_eq!((pieces, outcome), (vec![b"one".to_vec(), b"two".to_vec()], Ok(())));
    assert!(asked.join().unwrap().starts_with("GET "));
}

#[test]
fn says_what_a_service_does_not_want() {
    let (head, body, outcome) =
        answered("HTTP/1.1 429 No\r\nRetry-After: 7\r\nSet-Cookie: a=b\r\nContent-Length: 4\r\n\r\nlate");
    assert_eq!((head.status, head.retry_after.as_deref(), body.as_str()), (429, Some("7"), "late"));
    assert_eq!(outcome, Ok(()));
    let long = "HTTP/1.1 302 Elsewhere\r\nLocation: http://127.0.0.1:9/\r\nContent-Length: 0\r\n\r\n";
    assert_eq!(answered(long), (Head { status: 302, retry_after: None }, String::new(), Ok(())));
}

#[test]
fn notices_that_something_is_wrong() {
    // Somebody hangs up without a word.
    assert_eq!(answered("").2, Err(WebProblem::Broken));
    let (web, stop) = (WinHttp::default(), Stop::default());
    let gone = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap();
    for url in [format!("http://{gone}/"), "http://example.com/".into(), "nonsense".into()] {
        assert_eq!(heard(&web, &request(&url, &stop)).2, Err(WebProblem::Unreachable), "{url}");
    }
    let (url, asked) = host(|stream| drop(stream.read(&mut [0])));
    let short = WebRequest { patience: Duration::from_millis(300), ..request(&url, &stop) };
    assert_eq!(heard(&web, &short).2, Err(WebProblem::Late));
    asked.join().unwrap();
}

#[test]
fn ends_as_soon_as_nobody_waits() {
    // This one never answers, and notices when the connection ends.
    let (url, asked) = host(|stream| drop(stream.read(&mut [0])));
    let (web, stop, start) = (WinHttp::default(), Stop::default(), Instant::now());
    thread::scope(|scope| {
        let asking = scope.spawn(|| heard(&web, &request(&url, &stop)).2);
        thread::sleep(Duration::from_millis(200));
        stop.end();
        assert_eq!(asking.join().unwrap(), Err(WebProblem::Stopped));
    });
    asked.join().unwrap();
    assert!(start.elapsed() < LONG / 2);
    assert_eq!(heard(&web, &request(&url, &stop)).2, Err(WebProblem::Stopped));
}

#[test]
fn whoever_has_heard_enough_goes() {
    let (url, asked) = host(|stream| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9000000\r\n\r\nall");
        let _ = stream.read(&mut [0]);
    });
    let (mut count, stop) = (0, Stop::default());
    let outcome = WinHttp::default().send(&request(&url, &stop), &mut |_| {
        count += 1;
        count < 2
    });
    assert_eq!((count, outcome), (2, Ok(())));
    asked.join().unwrap();
}

#[test]
fn several_may_ask_at_the_same_time() {
    let web = WinHttp::default();
    thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                let (url, asked) = host(|stream| stream.write_all(b"HTTP/1.1 200 OK\r\n\r\nall").unwrap());
                let (head, body, outcome) = heard(&web, &request(&url, &Stop::default()));
                assert_eq!((head.status, body.as_str(), outcome), (200, "all", Ok(())));
                asked.join().unwrap();
            });
        }
    });
}
