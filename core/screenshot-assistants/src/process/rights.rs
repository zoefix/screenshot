//! What the user has allowed the app, such as recording the screen, macOS allows everybody that the app starts as well,
//! and whomever they start in turn. None of that is meant for an assistant.

use crate::Trouble;

/// Gives up whatever the app may do. For that the program begins anew in its own place, with the same input and output,
/// and gets here a second time. So this has to come before anything else. After a trouble nobody may be started.
#[cfg(target_os = "macos")]
pub fn give_up() -> Result<(), Trouble> {
    anew::give_up().map_err(|_| Trouble::new(crate::Kind::Rights, "rights"))
}

/// Windows has nothing like that. But whoever this process starts must not stay when it is gone.
#[cfg(windows)]
pub fn give_up() -> Result<(), Trouble> {
    super::keeper::together().map_err(|_| Trouble::new(crate::Kind::Rights, "rights"))
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn give_up() -> Result<(), Trouble> {
    Ok(())
}

#[cfg(target_os = "macos")]
mod anew {
    use std::convert::Infallible;
    use std::ffi::{CStr, CString, OsString, c_char, c_int, c_short, c_void};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::{env, io, mem, process, ptr};

    /// Tells the second time from the first. No assistant gets to see it.
    const MARK: &str = "SCREENSHOT_ASSISTANTS_ANEW";

    // Browsers and debuggers need these two as well, but they are in no header and may be gone one day.
    type Disclaim = unsafe extern "C" fn(*mut libc::posix_spawnattr_t, c_int) -> c_int;
    type Responsible = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;

    pub fn give_up() -> io::Result<()> {
        if env::var_os(MARK).is_none() {
            let Err(error) = begin(disclaim());
            return Err(error);
        }
        // SAFETY: There is no other thread yet that could look at the surroundings meanwhile.
        unsafe { env::remove_var(MARK) };
        if is_own() { Ok(()) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }

    /// Comes back only if it did not work.
    fn begin(disclaim: Option<Disclaim>) -> io::Result<Infallible> {
        let disclaim = disclaim.ok_or(io::ErrorKind::Unsupported)?;
        let program = CString::new(env::current_exe()?.into_os_string().into_vec())?;
        let args = env::args_os().map(|arg| CString::new(arg.into_vec())).collect::<Result<Vec<_>, _>>()?;
        let mark = (OsString::from(MARK), OsString::from("1"));
        let line =
            |(name, value): (OsString, OsString)| CString::new([name.as_bytes(), b"=", value.as_bytes()].concat());
        let surroundings = env::vars_os().chain([mark]).map(line).collect::<Result<Vec<_>, _>>()?;
        let (arg_list, line_list) = (list(&args), list(&surroundings));
        let mut wish: libc::posix_spawnattr_t = ptr::null_mut();
        // SAFETY: `wish` is made before anything is added to it, both lists end with a null, and all texts live longer.
        unsafe {
            check(libc::posix_spawnattr_init(&raw mut wish))?;
            // Takes the place of this process. The input and the output are the same for both.
            check(libc::posix_spawnattr_setflags(&raw mut wish, libc::POSIX_SPAWN_SETEXEC as c_short))?;
            check(disclaim(&raw mut wish, 1))?;
            let (place, actions) = (ptr::null_mut(), ptr::null());
            let (args, lines) = (arg_list.as_ptr(), line_list.as_ptr());
            check(libc::posix_spawn(place, program.as_ptr(), actions, &raw const wish, args, lines))?;
        }
        Err(io::ErrorKind::Other.into())
    }

    fn list(texts: &[CString]) -> Vec<*mut c_char> {
        texts.iter().map(|text| text.as_ptr().cast_mut()).chain([ptr::null_mut()]).collect()
    }

    /// All of them return what went wrong instead of leaving it in `errno`.
    fn check(error: c_int) -> io::Result<()> {
        if error == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(error)) }
    }

    fn disclaim() -> Option<Disclaim> {
        let found = find(c"responsibility_spawnattrs_setdisclaim");
        // SAFETY: Null becomes `None`. Anything else is the function of that name, and this is how it is called.
        unsafe { mem::transmute::<*mut c_void, Option<Disclaim>>(found) }
    }

    /// Whether nobody else answers for this process any more. Where that cannot be asked, no error has to be enough.
    fn is_own() -> bool {
        let found = find(c"responsibility_get_pid_responsible_for_pid");
        // SAFETY: As with the other one.
        let responsible = unsafe { mem::transmute::<*mut c_void, Option<Responsible>>(found) };
        let own = process::id().cast_signed();
        // SAFETY: Takes a number and returns one.
        responsible.is_none_or(|responsible| unsafe { responsible(own) } == own)
    }

    fn find(name: &CStr) -> *mut c_void {
        // SAFETY: The name ends with a zero. Nothing is loaded for it: it is only looked up in what is there.
        unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        unsafe extern "C" fn refuses(_: *mut libc::posix_spawnattr_t, _: c_int) -> c_int {
            libc::EPERM
        }

        #[test]
        fn it_does_not_begin_anew_with_the_rights_of_the_app() {
            let error = |disclaim: Option<Disclaim>| {
                let Err(error) = begin(disclaim);
                error
            };
            assert_eq!(error(None).kind(), io::ErrorKind::Unsupported);
            assert_eq!(error(Some(refuses)).raw_os_error(), Some(libc::EPERM));
        }
    }
}
