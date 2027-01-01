//! What Windows has for that.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    CreateWellKnownSid, GetLengthSid, PSID, SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT,
    TOKEN_MANDATORY_LABEL, TokenIntegrityLevel, WinLowLabelSid,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOBOBJECT_BASIC_LIMIT_INFORMATION,
    JobObjectBasicLimitInformation, SetInformationJobObject,
};
use windows::Win32::System::SystemServices::SE_GROUP_INTEGRITY;
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcessToken, PROCESS_MITIGATION_POLICY, ProcessExtensionPointDisablePolicy,
    ProcessImageLoadPolicy, SetProcessMitigationPolicy,
};
use windows::core::{PCWSTR, Result};

/// No identifier is longer than 68 bytes.
const LONGEST: usize = 17;

/// Of the policy about libraries: none from another computer, none that somebody without rights has put there, and those of
/// the system before all others.
const LIBRARIES: u32 = 0b111;
/// Programs for accessibility and keyboards may have a library loaded into every process, but not into this one.
const EXTENSIONS: u32 = 0b1;

/// Puts this process into a job with room for a single one.
pub fn stay_alone() -> Result<()> {
    let limits = JOBOBJECT_BASIC_LIMIT_INFORMATION {
        LimitFlags: JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
        ActiveProcessLimit: 1,
        ..Default::default()
    };
    // SAFETY: The structure is the one for this class. The job lives for as long as there is a process in it.
    unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null())?;
        let size = size_of_val(&limits) as u32;
        let result = SetInformationJobObject(job, JobObjectBasicLimitInformation, (&raw const limits).cast(), size)
            .and_then(|()| AssignProcessToJobObject(job, GetCurrentProcess()));
        let _ = CloseHandle(job);
        result
    }
}

/// From now on Windows counts this process among those with few rights, which cannot write to anything of the others,
/// whatever the permissions say. There is no way back.
pub fn lower() -> Result<()> {
    let mut place = [0_u32; LONGEST];
    let mut length = size_of_val(&place) as u32;
    // SAFETY: There is enough room for the identifier, and it stays where it is until the end.
    unsafe {
        let low = PSID(place.as_mut_ptr().cast());
        CreateWellKnownSid(WinLowLabelSid, None, Some(low), &mut length)?;
        let label =
            TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: low, Attributes: SE_GROUP_INTEGRITY as u32 } };
        let size = size_of_val(&label) as u32 + GetLengthSid(low);
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_DEFAULT, &mut token)?;
        let result = SetTokenInformation(token, TokenIntegrityLevel, (&raw const label).cast(), size);
        let _ = CloseHandle(token);
        result
    }
}

/// It is fine if an older system does not know all of this.
pub fn refuse_libraries() {
    let set = |policy: PROCESS_MITIGATION_POLICY, flags: u32| {
        // SAFETY: All policies are as large as their flags.
        let _ = unsafe { SetProcessMitigationPolicy(policy, (&raw const flags).cast(), size_of::<u32>()) };
    };
    set(ProcessImageLoadPolicy, LIBRARIES);
    set(ProcessExtensionPointDisablePolicy, EXTENSIONS);
}
