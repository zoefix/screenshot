//! The way of Windows to the network. It knows the proxy that is set there, and checks who a service is.
//!
//! WinHTTP works in the background and calls when something has happened (`talk`). That goes to the thread that has
//! sent the request, and only this one tells WinHTTP what to do next. So nobody ever closes what somebody else still
//! uses, and whoever does not wait any longer does not have to wait for the network either.

mod talk;

use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use screenshot_translator::{Arrival, Destination, Head, Web, WebProblem, WebRequest};
use windows::Win32::Networking::WinHttp::{
    ERROR_WINHTTP_CONNECTION_ERROR, ERROR_WINHTTP_INVALID_SERVER_RESPONSE, ERROR_WINHTTP_RESEND_REQUEST,
    ERROR_WINHTTP_TIMEOUT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
    WINHTTP_ADDREQ_FLAG_REPLACE, WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH, WINHTTP_DISABLE_AUTHENTICATION,
    WINHTTP_DISABLE_COOKIES, WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_ASYNC, WINHTTP_FLAG_ESCAPE_DISABLE,
    WINHTTP_FLAG_ESCAPE_DISABLE_QUERY, WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2,
    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3, WINHTTP_OPTION_AUTOLOGON_POLICY, WINHTTP_OPTION_CLIENT_CERT_CONTEXT,
    WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_IPV6_FAST_FALLBACK, WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_OPTION_SECURE_PROTOCOLS,
    WINHTTP_QUERY_RETRY_AFTER, WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
};
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

use self::talk::{News, ROOM, Talk};

type Outcome<T> = std::result::Result<T, WebProblem>;

/// How long it may take to reach somebody, and to send them a picture, in milliseconds. How long they may think about
/// it is up to whoever asks.
const CONNECTING: i32 = 15_000;
const SENDING: i32 = 120_000;

/// Keeps connections for the next request.
#[derive(Default)]
pub struct WinHttp {
    /// To this computer, without any proxy.
    near: OnceLock<Handle>,
    far: OnceLock<Handle>,
}

/// Closed when nobody needs it any more.
struct Handle(*mut c_void);

// SAFETY: What a handle stands for belongs to no thread, and several may use a session at the same time.
unsafe impl Send for Handle {}
// SAFETY: As above.
unsafe impl Sync for Handle {}

impl Handle {
    /// For what a function has just returned.
    fn new(handle: *mut c_void) -> Result<Self> {
        if handle.is_null() { Err(Error::from_thread()) } else { Ok(Self(handle)) }
    }

    fn set(&self, option: u32, value: u32) -> Result<()> {
        // SAFETY: Every option that is set here is a number of this size.
        unsafe { WinHttpSetOption(Some(self.0.cast_const()), option, Some(&value.to_ne_bytes())) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: It is open, and nobody uses it any more.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

impl WinHttp {
    fn session(&self, is_local: bool) -> Result<&Handle> {
        let place = if is_local { &self.near } else { &self.far };
        if let Some(session) = place.get() {
            return Ok(session);
        }
        let session = open(is_local)?;
        // Somebody else may have been faster, and then this one goes again.
        Ok(place.get_or_init(|| session))
    }
}

/// A session says nothing about this program. What a service gets to know about it is in the headers.
fn open(is_local: bool) -> Result<Handle> {
    let access = if is_local { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY };
    let nothing = PCWSTR::null();
    // SAFETY: There is no text that would have to live.
    let session = Handle::new(unsafe { WinHttpOpen(nothing, access, nothing, nothing, WINHTTP_FLAG_ASYNC) })?;
    // SAFETY: The session is open. Nothing stands for no limit.
    unsafe { WinHttpSetTimeouts(session.0, 0, CONNECTING, SENDING, 0)? };
    // What is sent is meant for this place and for no other.
    session.set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER)?;
    // Windows 10 refuses what it does not know.
    let (good, better) = (WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3);
    session
        .set(WINHTTP_OPTION_SECURE_PROTOCOLS, good | better)
        .or_else(|_| session.set(WINHTTP_OPTION_SECURE_PROTOCOLS, good))?;
    // Where one of two ways leads nowhere, the other one is tried at once. Not every Windows can do that.
    let _ = session.set(WINHTTP_OPTION_IPV6_FAST_FALLBACK, 1);
    Ok(session)
}

impl Web for WinHttp {
    fn send(&self, request: &WebRequest<'_>, hear: &mut dyn FnMut(Arrival<'_>) -> bool) -> Outcome<()> {
        let to = Destination::of(request.url).ok_or(WebProblem::Unreachable)?;
        if request.stop.is_over() {
            return Err(WebProblem::Stopped);
        }
        let (sender, news) = mpsc::channel();
        let bell = sender.clone();
        let _reminder = request.stop.at_the_end(move || {
            let _ = bell.send(News::Stopped);
        });
        let session = self.session(to.is_local).map_err(understand)?;
        let exchange = Exchange::open(session, &to, request, (sender, news)).map_err(understand)?;
        if !hear(Arrival::Head(exchange.head(request)?)) {
            return Ok(());
        }
        while let Some(piece) = exchange.piece()? {
            if !hear(Arrival::Piece(&piece)) {
                break;
            }
        }
        Ok(())
    }
}

/// A request and its answer. The request is closed before its connection.
struct Exchange {
    request: Handle,
    _connection: Handle,
    talk: Talk,
    news: Receiver<News>,
    patience: Duration,
    end: Instant,
}

impl Exchange {
    fn open(
        session: &Handle,
        to: &Destination<'_>,
        request: &WebRequest<'_>,
        (sender, news): (Sender<News>, Receiver<News>),
    ) -> Result<Self> {
        let (host, path) = (HSTRING::from(to.host.as_str()), HSTRING::from(to.path));
        let method = if request.body.is_empty() { w!("GET") } else { w!("POST") };
        // The address goes out as it is.
        let mut flags = WINHTTP_FLAG_ESCAPE_DISABLE | WINHTTP_FLAG_ESCAPE_DISABLE_QUERY;
        if to.is_encrypted {
            flags |= WINHTTP_FLAG_SECURE;
        }
        // SAFETY: The texts live until the functions have read them, and the session longer than both handles.
        let (connection, handle) = unsafe {
            let connection = Handle::new(WinHttpConnect(session.0, &host, to.port, 0))?;
            let nothing = PCWSTR::null();
            let handle = WinHttpOpenRequest(connection.0, method, &path, nothing, nothing, null(), flags);
            (connection, Handle::new(handle)?)
        };
        let unwanted = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION;
        handle.set(WINHTTP_OPTION_DISABLE_FEATURE, unwanted)?;
        // Nobody gets to know who is signed in to this computer, neither by a name nor by a certificate.
        handle.set(WINHTTP_OPTION_AUTOLOGON_POLICY, WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH)?;
        // SAFETY: Nothing at all stands for no certificate. Without encryption there is none anyway.
        let _ = unsafe { WinHttpSetOption(Some(handle.0.cast_const()), WINHTTP_OPTION_CLIENT_CERT_CONTEXT, None) };
        // Otherwise nobody could think for longer than 90 seconds.
        let longest = u32::try_from(request.longest.as_millis()).unwrap_or(u32::MAX);
        let _ = handle.set(WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, longest);

        let talk = Talk::begin(&handle, sender, request.body.to_vec())?;
        let (patience, end) = (request.patience, Instant::now() + request.longest);
        Ok(Self { request: handle, _connection: connection, talk, news, patience, end })
    }

    /// Sends the request, and waits for what the answer begins with.
    fn head(&self, request: &WebRequest<'_>) -> Outcome<Head> {
        let lines: Vec<u16> = request.lines().ok_or(WebProblem::Unreachable)?.encode_utf16().collect();
        let body = self.talk.body();
        let length = u32::try_from(body.len()).map_err(|_| WebProblem::Unreachable)?;
        let content = (length > 0).then(|| body.as_ptr().cast());
        // SAFETY: The headers live until the function has read them, and what is sent as long as the request.
        let sent = unsafe {
            let how = WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE;
            let named = if lines.is_empty() { Ok(()) } else { WinHttpAddRequestHeaders(self.request.0, &lines, how) };
            let context = self.talk.context();
            named.and_then(|()| WinHttpSendRequest(self.request.0, None, content, length, length, context))
        };
        self.news(sent)?;
        // SAFETY: The request was sent.
        self.news(unsafe { WinHttpReceiveResponse(self.request.0, null_mut()) })?;
        let status = self.header(WINHTTP_QUERY_STATUS_CODE).and_then(|status| status.parse().ok());
        let status = status.ok_or(WebProblem::Broken)?;
        Ok(Head { status, retry_after: self.header(WINHTTP_QUERY_RETRY_AFTER) })
    }

    /// None if the answer has no such header, or one that is longer than anything that makes sense.
    fn header(&self, which: u32) -> Option<String> {
        let mut text = [0_u16; 128];
        let mut size = size_of_val(&text) as u32;
        let place = Some(text.as_mut_ptr().cast());
        // SAFETY: The size is that of the place, and counts bytes.
        unsafe { WinHttpQueryHeaders(self.request.0, which, PCWSTR::null(), place, &mut size, null_mut()) }.ok()?;
        String::from_utf16(text.get(..size as usize / 2)?).ok()
    }

    /// What comes next of the answer, as soon as it is there. None at the end.
    fn piece(&self) -> Outcome<Option<Vec<u8>>> {
        // SAFETY: The answer has begun. The number comes with the news.
        let there = self.news(unsafe { WinHttpQueryDataAvailable(self.request.0, null_mut()) })?;
        let News::There(count) = there else { return Err(WebProblem::Broken) };
        if count == 0 {
            return Ok(None);
        }
        let (room, count) = (self.talk.room(), count.min(ROOM as u32));
        // SAFETY: There is room for so much, and nobody looks at it before the news says so.
        let read = self.news(unsafe { WinHttpReadData(self.request.0, room, count, null_mut()) })?;
        let News::Read(piece) = read else { return Err(WebProblem::Broken) };
        Ok(Some(piece).filter(|piece| !piece.is_empty()))
    }

    /// Waits for what becomes of the last step. That is said exactly once for each of them.
    fn news(&self, step: Result<()>) -> Outcome<News> {
        step.map_err(understand)?;
        let time = self.patience.min(self.end.saturating_duration_since(Instant::now()));
        match self.news.recv_timeout(time) {
            Ok(News::Failed(code)) => Err(meaning(code)),
            Ok(News::Stopped) | Err(RecvTimeoutError::Disconnected) => Err(WebProblem::Stopped),
            Ok(news) => Ok(news),
            Err(RecvTimeoutError::Timeout) => Err(WebProblem::Late),
        }
    }
}

fn understand(error: Error) -> WebProblem {
    meaning(io::Error::from(error).raw_os_error().map_or(0, |code| code as u32))
}

fn meaning(code: u32) -> WebProblem {
    match code {
        // One that was kept open for the next request may be gone by now.
        ERROR_WINHTTP_CONNECTION_ERROR | ERROR_WINHTTP_INVALID_SERVER_RESPONSE | ERROR_WINHTTP_RESEND_REQUEST => {
            WebProblem::Broken
        }
        ERROR_WINHTTP_TIMEOUT => WebProblem::Late,
        _ => WebProblem::Unreachable,
    }
}

#[cfg(test)]
mod tests;
