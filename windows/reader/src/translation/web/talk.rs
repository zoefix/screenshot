//! What WinHTTP says about a request, and the memory that both sides use until it is closed.

use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::slice;
use std::sync::mpsc::Sender;

use windows::Win32::Networking::WinHttp::{
    WINHTTP_ASYNC_RESULT, WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE, WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING,
    WINHTTP_CALLBACK_STATUS_HANDLE_CREATED, WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE,
    WINHTTP_CALLBACK_STATUS_READ_COMPLETE, WINHTTP_CALLBACK_STATUS_REQUEST_ERROR,
    WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE, WINHTTP_OPTION_CONTEXT_VALUE, WinHttpSetOption,
    WinHttpSetStatusCallback,
};
use windows::core::{Error, Result};

use super::Handle;

/// In bytes. WinHTTP never has more than that at once.
pub const ROOM: usize = 8_192;

/// The end of a step, which is always exactly one of these, and the last word about a request, which only comes together
/// with the first one.
const WANTED: u32 = WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
    | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_READ_COMPLETE
    | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR
    | WINHTTP_CALLBACK_STATUS_HANDLE_CREATED
    | WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING;

/// What has happened.
pub enum News {
    /// The request was sent, or the answer has begun.
    Done,
    /// So many bytes are there.
    There(u32),
    Read(Vec<u8>),
    /// The number says why.
    Failed(u32),
    /// Nobody waits any more.
    Stopped,
}

/// Leads to what a request and WinHTTP have in common. Good for as long as the request is open.
pub struct Talk(*const Shared);

/// Goes when WinHTTP has said the last word about the request, which may be later than somebody closes that.
struct Shared {
    news: Sender<News>,
    /// What is sent. WinHTTP reads it until the answer begins.
    body: Vec<u8>,
    /// Where WinHTTP writes what it has read.
    room: UnsafeCell<[u8; ROOM]>,
}

impl Talk {
    /// Has everything told to `news` that happens to a request. Comes before the first step.
    pub fn begin(request: &Handle, news: Sender<News>, body: Vec<u8>) -> Result<Self> {
        // SAFETY: The function takes what WinHTTP gives to one. Without the context below it does nothing.
        let former = unsafe { WinHttpSetStatusCallback(request.0, Some(hear), WANTED, 0) };
        // All bits stand for an error.
        if former.is_some_and(|former| former as usize == usize::MAX) {
            return Err(Error::from_thread());
        }
        let shared = Box::into_raw(Box::new(Shared { news, body, room: UnsafeCell::new([0; ROOM]) }));
        let context = (shared as usize).to_ne_bytes();
        // SAFETY: The option is a number of this size.
        let result =
            unsafe { WinHttpSetOption(Some(request.0.cast_const()), WINHTTP_OPTION_CONTEXT_VALUE, Some(&context)) };
        if let Err(error) = result {
            // SAFETY: It was made above, and WinHTTP has not heard of it.
            drop(unsafe { Box::from_raw(shared) });
            return Err(error);
        }
        Ok(Self(shared))
    }

    fn shared(&self) -> &Shared {
        // SAFETY: It is there until the request is closed, and nobody uses this any longer than that.
        unsafe { &*self.0 }
    }

    /// What WinHTTP calls this.
    pub fn context(&self) -> usize {
        self.0 as usize
    }

    pub fn body(&self) -> &[u8] {
        &self.shared().body
    }

    /// For as many bytes as `ROOM` says.
    pub fn room(&self) -> *mut c_void {
        self.shared().room.get().cast()
    }
}

/// WinHTTP calls this from any thread, and waits until it returns.
unsafe extern "system" fn hear(_: *mut c_void, context: usize, what: u32, about: *mut c_void, length: u32) {
    let shared = context as *mut Shared;
    if shared.is_null() {
        return;
    }
    if what == WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING {
        // SAFETY: This is the last time that anybody hears of it, and nothing else is being said about it.
        drop(unsafe { Box::from_raw(shared) });
        return;
    }
    let news = match what {
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE => News::Done,
        // SAFETY: With this comes a number.
        WINHTTP_CALLBACK_STATUS_DATA_AVAILABLE => News::There(unsafe { about.cast::<u32>().read() }),
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE if length == 0 => News::Read(Vec::new()),
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE => {
            // SAFETY: With this comes the room, which has so many new bytes in it. They stay until the next step.
            News::Read(unsafe { slice::from_raw_parts(about.cast::<u8>(), length as usize) }.to_vec())
        }
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
            // SAFETY: With this comes such a structure.
            News::Failed(unsafe { about.cast::<WINHTTP_ASYNC_RESULT>().read() }.dwError)
        }
        _ => return,
    };
    // SAFETY: The last word has not been said yet. Nobody minds if nobody listens any more.
    let _ = unsafe { &*shared }.news.send(news);
}
