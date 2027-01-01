use std::ffi::c_void;
use std::io::{self, ErrorKind, Read};
use std::ptr;

use windows::Win32::Networking::WinHttp::{
    ERROR_WINHTTP_NAME_NOT_RESOLVED, ERROR_WINHTTP_TIMEOUT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_DISABLE_COOKIES, WINHTTP_FLAG_ESCAPE_DISABLE, WINHTTP_FLAG_ESCAPE_DISABLE_QUERY, WINHTTP_FLAG_SECURE,
    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_OPTION_SECURE_PROTOCOLS,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
    WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::VERSION;
use crate::update::{Address, Answer, FetchError, Network};

/// How long the server may say nothing, in milliseconds.
const PATIENCE: i32 = 15_000;

/// The way of Windows to the network, with the proxy that is set there. Windows also checks who the server is.
#[derive(Debug)]
pub struct WinHttp {
    session: Handle,
}

/// Closed when nobody needs it any more.
#[derive(Debug)]
struct Handle(*mut c_void);

impl Handle {
    /// For what a function has just returned.
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() { Err(io::Error::last_os_error()) } else { Ok(Self(handle)) }
    }

    fn set(&self, option: u32, value: u32) -> windows::core::Result<()> {
        // SAFETY: Every option that is set here is a number of this size.
        unsafe { WinHttpSetOption(Some(self.0.cast_const()), option, Some(&value.to_ne_bytes())) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Nobody else has this handle.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

impl WinHttp {
    pub fn new() -> io::Result<Self> {
        let agent = HSTRING::from(format!("Screenshot/{VERSION} (Windows)"));
        // SAFETY: The text lives until the function has read it.
        let session = unsafe {
            let (access, nothing) = (WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null());
            Handle::new(WinHttpOpen(&agent, access, nothing, nothing, 0))?
        };
        // SAFETY: The session is open.
        unsafe { WinHttpSetTimeouts(session.0, PATIENCE, PATIENCE, PATIENCE, PATIENCE)? };
        // Every step of the way has to be checked before it is taken.
        session.set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER)?;
        // Windows 10 refuses what it does not know.
        let (good, better) = (WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3);
        session
            .set(WINHTTP_OPTION_SECURE_PROTOCOLS, good | better)
            .or_else(|_| session.set(WINHTTP_OPTION_SECURE_PROTOCOLS, good))?;
        Ok(Self { session })
    }

    fn send(&self, address: &Address<'_>, headers: &str) -> io::Result<Exchange> {
        let (host, path) = (HSTRING::from(address.host), HSTRING::from(address.path));
        let headers: Vec<u16> = headers.encode_utf16().collect();
        // The address goes out as it came. It has a signature of its own, which every changed letter would break.
        let mut flags = WINHTTP_FLAG_ESCAPE_DISABLE | WINHTTP_FLAG_ESCAPE_DISABLE_QUERY;
        if address.is_secure {
            flags |= WINHTTP_FLAG_SECURE;
        }
        // SAFETY: The texts live until the functions have read them, and the session longer than both handles.
        unsafe {
            let connection = Handle::new(WinHttpConnect(self.session.0, &host, address.port, 0))?;
            let nothing = PCWSTR::null();
            let request = WinHttpOpenRequest(connection.0, w!("GET"), &path, nothing, nothing, ptr::null(), flags);
            let request = Handle::new(request)?;
            request.set(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES)?;
            WinHttpSendRequest(request.0, Some(&headers), None, 0, 0, 0)?;
            WinHttpReceiveResponse(request.0, ptr::null_mut())?;
            Ok(Exchange { request, _connection: connection })
        }
    }
}

impl Network for WinHttp {
    fn ask(&self, address: &Address<'_>, headers: &str) -> Result<Answer<'_>, FetchError> {
        let exchange = self.send(address, headers).map_err(understand)?;
        Ok(Answer {
            status: exchange.header(WINHTTP_QUERY_STATUS_CODE).and_then(|status| status.parse().ok()).unwrap_or(0),
            location: exchange.header(WINHTTP_QUERY_LOCATION),
            length: exchange.header(WINHTTP_QUERY_CONTENT_LENGTH).and_then(|length| length.parse().ok()),
            body: Box::new(exchange),
        })
    }
}

/// A request and its answer. The request is closed before its connection.
#[derive(Debug)]
struct Exchange {
    request: Handle,
    _connection: Handle,
}

impl Exchange {
    /// None if the answer has no such header, or one that is longer than any address of GitHub.
    fn header(&self, which: u32) -> Option<String> {
        let mut text = [0_u16; 8192];
        let mut size = size_of_val(&text) as u32;
        let place = Some(text.as_mut_ptr().cast());
        // SAFETY: The size is that of the place, and counts bytes.
        unsafe {
            WinHttpQueryHeaders(self.request.0, which, PCWSTR::null(), place, &mut size, ptr::null_mut()).ok()?;
        }
        String::from_utf16(text.get(..size as usize / 2)?).ok()
    }
}

impl Read for Exchange {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut count = 0;
        // SAFETY: The size is that of the buffer.
        let result =
            unsafe { WinHttpReadData(self.request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut count) };
        result.map_err(|error| understand(error.into()))?;
        Ok(count as usize)
    }
}

/// Gives the two errors a name that this program has to tell from the others.
fn understand(error: io::Error) -> io::Error {
    match error.raw_os_error().map(|code| code as u32) {
        Some(ERROR_WINHTTP_NAME_NOT_RESOLVED) => ErrorKind::NetworkUnreachable.into(),
        Some(ERROR_WINHTTP_TIMEOUT) => ErrorKind::TimedOut.into(),
        _ => error,
    }
}
