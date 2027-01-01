//! One window of the editor, behind a pointer. What the window asks for and what it gets to know is JSON, as in `lib.rs`:
//! `{"edit":{"call":"press",…}}` leads to `{"answer":…}`, with everything that there is to show.
//!
//! An editor belongs to one thread, which is the first one that asks something of it. Somebody else may have opened it,
//! because that takes a moment, and any thread may wait until everything is written.

use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::slice;
use std::sync::OnceLock;
use std::thread::{self, ThreadId};

use screenshot_editor::{Editing, Request, Saver};
use serde::Deserialize;
use windows::Win32::Foundation::E_POINTER;
use windows::core::{Error, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, Result};

use crate::LONGEST;
use crate::reply::{Problem, answer, refusal};

const DONE: u32 = 0;
/// A pointer, a number or a question makes no sense, or the editor belongs to another thread.
const REFUSED: u32 = 1;
/// There is no such capture, the graphics card is gone, or the disk is full.
const FAILED: u32 = 2;

/// Of a panel, in pixels. No graphics card takes more.
const LARGEST: u32 = 16_384;

/// The inside of a `SwapChainPanel` of WinUI 3. That of UWP has the same name, but it is another one.
const PANEL: GUID = GUID::from_u128(0x63aad0b8_7c24_40ff_85a8_640d944cc325);

#[repr(C)]
struct PanelTable {
    _base: IUnknown_Vtbl,
    set_swap_chain: unsafe extern "system" fn(this: *mut c_void, chain: *mut c_void) -> HRESULT,
}

/// The panel in which everything shows. It is empty again when this goes.
struct Panel(IUnknown);

impl Panel {
    /// # Safety
    ///
    /// `object` is null or a COM object that lives during the call.
    unsafe fn of(object: *mut c_void) -> Result<Self> {
        // SAFETY: The caller promises it. The answer is an object of its own, which this one takes care of.
        unsafe {
            let object = IUnknown::from_raw_borrowed(&object).ok_or_else(|| Error::from(E_POINTER))?;
            let mut inside = null_mut();
            object.query(&PANEL, &mut inside).ok()?;
            Ok(Self(IUnknown::from_raw(inside)))
        }
    }

    fn show(&self, chain: *mut c_void) -> Result<()> {
        // SAFETY: The object has said that it has this interface, and the table of that begins like this one.
        unsafe {
            let table = *self.0.as_raw().cast::<*const PanelTable>();
            ((*table).set_swap_chain)(self.0.as_raw(), chain).ok()
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        // It may be gone together with its window.
        let _ = self.show(null_mut());
    }
}

pub struct Editor {
    /// Goes before everything else, because it must not show what is not there any more.
    panel: RefCell<Option<Panel>>,
    editing: RefCell<Editing>,
    /// Anybody may wait for it, and meanwhile the owner goes on.
    saver: Saver,
    owner: OnceLock<ThreadId>,
}

impl Editor {
    fn is_mine(&self) -> bool {
        let this = thread::current().id();
        *self.owner.get_or_init(|| this) == this
    }

    fn attach(&self, editing: &mut Editing, panel: Panel, size: (u32, u32), scale: f32) -> Result<()> {
        let chain = editing.canvas.attach(size, scale)?;
        // It may be the same one as before, which gets empty when that goes.
        drop(self.panel.take());
        panel.show(chain.as_raw())?;
        *self.panel.borrow_mut() = Some(panel);
        Ok(())
    }
}

/// What to open: a capture, and how the tools were used last.
#[derive(Debug, Deserialize)]
struct Place {
    /// The folder of the history.
    root: PathBuf,
    id: String,
    styles: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Question {
    /// Something that somebody does in the window. Everything that there is to show is the answer.
    Edit(Request),
    /// How the tools were used last, for the settings.
    Styles,
}

fn guarded(work: impl FnOnce() -> u32) -> u32 {
    // A panic must not reach C#, which knows nothing about it.
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(FAILED)
}

fn is_size(width: u32, height: u32, scale: f32) -> bool {
    (1..=LARGEST).contains(&width) && (1..=LARGEST).contains(&height) && (0.25..=16.0).contains(&scale)
}

/// Nothing for what cannot be a question.
///
/// # Safety
///
/// `start` is null or valid for `length` bytes, and nobody changes them meanwhile.
unsafe fn bytes<'a>(start: *const u8, length: usize) -> Option<&'a [u8]> {
    if start.is_null() || length == 0 || length > LONGEST {
        return None;
    }
    // SAFETY: The caller promises it, and what can be checked was checked above.
    Some(unsafe { slice::from_raw_parts(start, length) })
}

/// Does something with an editor, if there is one and it belongs to this thread.
///
/// # Safety
///
/// `editor` is null or comes from `screenshot_editor_open`, and nobody has closed it.
unsafe fn with(editor: *const Editor, work: impl FnOnce(&Editor, &mut Editing) -> u32) -> u32 {
    guarded(|| {
        // SAFETY: The caller promises it.
        let Some(editor) = (unsafe { editor.as_ref() }).filter(|editor| editor.is_mine()) else { return REFUSED };
        match editor.editing.try_borrow_mut() {
            Ok(mut editing) => work(editor, &mut editing),
            Err(_) => REFUSED,
        }
    })
}

/// Opens a capture: `{"root":"C:\\…","id":"…","styles":"…"}`. Takes a moment, so any thread may do it. Returns 0 and the
/// editor, which has to be closed some time, or 2 when there is no such capture or nobody can read it.
///
/// # Safety
///
/// `question` has to be valid for `length` bytes, and `editor` for one pointer that is written to it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_editor_open(question: *const u8, length: usize, editor: *mut *mut Editor) -> u32 {
    if editor.is_null() || !editor.is_aligned() {
        return REFUSED;
    }
    guarded(|| {
        // SAFETY: The caller promises it.
        let place = unsafe { bytes(question, length) }.and_then(|bytes| serde_json::from_slice::<Place>(bytes).ok());
        // Any other folder would depend on how the program was started.
        let Some(place) = place.filter(|place| place.root.is_absolute()) else { return REFUSED };
        let Some(editing) = Editing::open(&place.root, &place.id, &place.styles) else { return FAILED };
        let opened = Editor {
            panel: RefCell::default(),
            saver: editing.saver(),
            editing: RefCell::new(editing),
            owner: OnceLock::new(),
        };
        // SAFETY: It was checked above, and the caller promises the rest.
        unsafe { editor.write(Box::into_raw(Box::new(opened))) };
        DONE
    })
}

/// Shows everything in a `SwapChainPanel` of WinUI 3 from now on. Its size is in pixels, of which `scale` make one of its own
/// lengths.
///
/// # Safety
///
/// `editor` comes from `screenshot_editor_open`, and `panel` is a COM object that lives during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_editor_attach(
    editor: *const Editor,
    panel: *mut c_void,
    width: u32,
    height: u32,
    scale: f32,
) -> u32 {
    if !is_size(width, height, scale) {
        return REFUSED;
    }
    let work = |editor: &Editor, editing: &mut Editing| {
        // SAFETY: The caller promises it.
        let panel = unsafe { Panel::of(panel) };
        let result = panel.and_then(|panel| editor.attach(editing, panel, (width, height), scale));
        if result.is_ok() { DONE } else { FAILED }
    };
    // SAFETY: As above.
    unsafe { with(editor, work) }
}

/// The panel has another size, or its lengths take another number of pixels.
///
/// # Safety
///
/// `editor` comes from `screenshot_editor_open`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_editor_resize(editor: *const Editor, width: u32, height: u32, scale: f32) -> u32 {
    if !is_size(width, height, scale) {
        return REFUSED;
    }
    let work = |_: &Editor, editing: &mut Editing| {
        if editing.canvas.resize((width, height), scale).is_ok() { DONE } else { FAILED }
    };
    // SAFETY: The caller promises it.
    unsafe { with(editor, work) }
}

/// Answers a question about the capture that is open. Returns 0 when there is an answer, which `screenshot_bridge_free` has to
/// get afterwards. Otherwise nothing was written.
///
/// # Safety
///
/// `editor` comes from `screenshot_editor_open`. `question` has to be valid for `length` bytes, and the other two for one
/// value each that is written to them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_editor_ask(
    editor: *const Editor,
    question: *const u8,
    length: usize,
    reply: *mut *mut u8,
    reply_length: *mut usize,
) -> u32 {
    if reply.is_null() || !reply.is_aligned() || reply_length.is_null() || !reply_length.is_aligned() {
        return REFUSED;
    }
    // SAFETY: The caller promises it.
    let Some(question) = (unsafe { bytes(question, length) }) else { return REFUSED };
    let work = |_: &Editor, editing: &mut Editing| {
        let result = match serde_json::from_slice(question) {
            Ok(Question::Edit(request)) => answer(editing.answer(request)),
            Ok(Question::Styles) => answer(editing.styles()),
            Err(_) => Err(Problem::Nonsense),
        };
        let bytes = result.unwrap_or_else(refusal).into_boxed_slice();
        let count = bytes.len();
        // SAFETY: Both were checked above, and the caller promises the rest.
        unsafe {
            reply_length.write(count);
            reply.write(Box::into_raw(bytes).cast());
        }
        DONE
    };
    // SAFETY: The caller promises it.
    unsafe { with(editor, work) }
}

/// Shows everything as it is now. When it returns 2 the graphics card may be gone, and then only opening the capture again
/// helps.
///
/// # Safety
///
/// `editor` comes from `screenshot_editor_open`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_editor_draw(editor: *const Editor) -> u32 {
    // SAFETY: The caller promises it.
    unsafe { with(editor, |_, editing| if editing.draw().is_ok() { DONE } else { FAILED }) }
}

/// Lets go of the panel, for the thread that has shown something in it. Afterwards any thread may close the editor.
///
/// # Safety
///
/// `editor` comes from `screenshot_editor_open`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_editor_detach(editor: *const Editor) -> u32 {
    let work = |editor: &Editor, _: &mut Editing| {
        drop(editor.panel.take());
        DONE
    };
    // SAFETY: The caller promises it.
    unsafe { with(editor, work) }
}

/// Waits until everything that was done is written, on any thread. Returns 2 when it could not be written.
///
/// # Safety
///
/// `editor` comes from `screenshot_editor_open`, and nobody closes it meanwhile.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_editor_finish(editor: *const Editor) -> u32 {
    guarded(|| {
        // SAFETY: The caller promises it. Only the saver is used here, which any number of threads may ask.
        let Some(editor) = (unsafe { editor.as_ref() }) else { return REFUSED };
        if editor.saver.finish() { DONE } else { FAILED }
    })
}

/// Writes what was done last, and gives everything back. Nothing happens for a pointer that is null.
///
/// # Safety
///
/// `editor` comes from `screenshot_editor_open`, and nobody uses it any more.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_editor_close(editor: *mut Editor) {
    if editor.is_null() {
        return;
    }
    guarded(|| {
        // SAFETY: The caller promises that this is the only one left that knows the editor, which comes from a box.
        drop(unsafe { Box::from_raw(editor) });
        DONE
    });
}

#[cfg(test)]
mod tests {
    use std::ptr::null;
    use std::time::SystemTime;
    use std::{env, fs, process};

    use screenshot_store::{History, HistoryEntry};
    use serde_json::{Value, json};

    use super::*;

    const ID: &str = "0A1B2C3D-0000-4000-8000-000000000001";
    /// 16 by 8 pixels of a single blue.
    const PICTURE: &[u8] =
        b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x10\0\0\0\x08\x08\x02\0\0\0\x7f\x14\xe8\xc0\0\0\0\x13IDATx\xda\
        cP\x48X@\x12b\x18\xd5@\x0b\r\0\x07\xfa\x90\x01\xa17\xe6\x9f\0\0\0\0IEND\xaeB`\x82";

    fn open(question: &[u8]) -> (u32, *mut Editor) {
        let mut editor = null_mut();
        // SAFETY: Both are valid during the call.
        let status = unsafe { screenshot_editor_open(question.as_ptr(), question.len(), &mut editor) };
        (status, editor)
    }

    fn ask(editor: *const Editor, question: &Value) -> Option<Value> {
        let (question, mut reply, mut length) = (question.to_string(), null_mut(), 0);
        // SAFETY: Everything is valid during the calls, and the answer is given back once.
        unsafe {
            let status = screenshot_editor_ask(editor, question.as_ptr(), question.len(), &mut reply, &mut length);
            (status == DONE).then(|| {
                let value = serde_json::from_slice(slice::from_raw_parts(reply, length)).unwrap();
                crate::screenshot_bridge_free(reply, length);
                value
            })
        }
    }

    #[test]
    fn what_is_not_there_does_not_open() {
        let missing = json!({ "root": env::temp_dir(), "id": ID, "styles": "" }).to_string();
        assert_eq!(open(missing.as_bytes()), (FAILED, null_mut()));
        for nonsense in [&b"?"[..], b"{}", b"{\"root\":\"History\",\"id\":\"\",\"styles\":\"\"}"] {
            assert_eq!(open(nonsense), (REFUSED, null_mut()));
        }
    }

    #[test]
    fn nobody_is_no_editor() {
        // SAFETY: Nobody follows a pointer that is null.
        unsafe {
            assert_eq!(screenshot_editor_attach(null(), null_mut(), 100, 100, 1.0), REFUSED);
            assert_eq!(screenshot_editor_resize(null(), 100, 100, 1.0), REFUSED);
            assert_eq!(screenshot_editor_draw(null()), REFUSED);
            assert_eq!(screenshot_editor_detach(null()), REFUSED);
            assert_eq!(screenshot_editor_finish(null()), REFUSED);
            screenshot_editor_close(null_mut());
        }
        assert_eq!(ask(null(), &json!("styles")), None);
    }

    #[test]
    fn belongs_to_one_thread_and_any_may_wait() {
        let folder = env::temp_dir().join(format!("screenshot-bridge-editor-{}", process::id()));
        let entry = HistoryEntry {
            id: ID.into(),
            date: SystemTime::now(),
            kind: "selection".into(),
            app_name: None,
            apps: None,
            width: 16,
            height: 8,
            scale: 1.0,
            is_shaped: false,
            style: "plain".into(),
            has_marks: false,
            text: None,
            is_temporary: false,
        };
        let history = History::new(&folder);
        history.add(&entry, PICTURE, None, None).unwrap();
        let question = json!({ "root": folder, "id": ID, "styles": "" }).to_string();
        // A pointer does not go to another thread by itself.
        let opened = thread::spawn(move || {
            let (status, editor) = open(question.as_bytes());
            (status, editor.expose_provenance())
        });
        let (status, address) = opened.join().unwrap();
        assert_eq!(status, DONE);
        let editor: *mut Editor = std::ptr::with_exposed_provenance_mut(address);

        let look = json!({
            "edit": { "call": "look", "settings": {}, "style": "plain", "backdrops": folder, "wallpaper": null }
        });
        let state = &ask(editor, &look).unwrap()["answer"];
        assert_eq!((&state["width"], &state["height"], &state["canUndo"]), (&json!(16), &json!(8), &json!(false)));
        assert_eq!(ask(editor, &json!({ "edit": { "call": "burn" } })), Some(json!({ "problem": "nonsense" })));
        assert!(ask(editor, &json!("styles")).unwrap()["answer"].is_string());
        ask(editor, &json!({ "edit": { "call": "rotate" } })).unwrap();

        let elsewhere = thread::spawn(move || {
            let editor: *const Editor = std::ptr::with_exposed_provenance(address);
            // SAFETY: It is open until this thread has ended.
            unsafe { (screenshot_editor_draw(editor), screenshot_editor_finish(editor)) }
        });
        assert_eq!(elsewhere.join().unwrap(), (REFUSED, DONE));
        assert!(history.entry(ID).unwrap().has_marks);
        // SAFETY: Nobody uses it any more.
        unsafe { screenshot_editor_close(editor) };
        fs::remove_dir_all(&folder).unwrap();
    }
}
