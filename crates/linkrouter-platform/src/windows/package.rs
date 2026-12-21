//! Support for running from an MSIX package (the Microsoft Store version).
//!
//! A packaged app has an identity, is registered as a browser by its
//! `AppxManifest.xml` instead of the registry, and starts other programs
//! inside its own package unless told not to.

use std::mem::{size_of, size_of_val, zeroed};
use std::sync::OnceLock;
use std::{io, ptr};

use linkrouter_core::cmdline::build_command_line;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Storage::Packaging::Appx::{
    GetCurrentApplicationUserModelId, GetCurrentPackageFamilyName,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, InitializeProcThreadAttributeList,
    UpdateProcThreadAttribute, EXTENDED_STARTUPINFO_PRESENT, PROCESS_INFORMATION, STARTUPINFOEXW,
};

use super::wide::{from_wide, to_wide};

/// `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` from `WinBase.h`.
const ATTRIBUTE_DESKTOP_APP_POLICY: usize = 0x0002_0012;
/// `PROCESS_CREATION_DESKTOP_APP_BREAKAWAY_ENABLE_PROCESS_TREE`. Despite what
/// its name suggests, this is the value that starts the new process outside
/// our package; `..._OVERRIDE` (4) leaves it inside. Checked on Windows 11
/// with `GetPackageFamilyName` on the child process.
const BREAKAWAY: u32 = 0x01;

/// Longest value either identity function returns, with room to spare.
const MAX_ID_LEN: usize = 512;

/// The package family name, or `None` when LinkRouter is not packaged.
pub fn package_family_name() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| {
        let mut buf = [0u16; MAX_ID_LEN];
        let mut len = buf.len() as u32;
        // SAFETY: buf has room for `len` u16s.
        let result = unsafe { GetCurrentPackageFamilyName(&mut len, buf.as_mut_ptr()) };
        (result == 0).then(|| from_wide(&buf))
    })
    .as_deref()
}

/// The Application User Model ID, such as `Me.LinkRouter_abc!LinkRouter`, or
/// `None` when LinkRouter is not packaged.
pub fn app_user_model_id() -> Option<String> {
    package_family_name()?;
    let mut buf = [0u16; MAX_ID_LEN];
    let mut len = buf.len() as u32;
    // SAFETY: buf has room for `len` u16s.
    let result = unsafe { GetCurrentApplicationUserModelId(&mut len, buf.as_mut_ptr()) };
    (result == 0).then(|| from_wide(&buf))
}

/// Starts a program outside our package.
///
/// By default a packaged app's child processes join its package. A browser
/// started that way would have its own files under AppData redirected into
/// LinkRouter's folder, so it must be started outside.
pub fn spawn_outside_package(exe: &str, args: &[String]) -> io::Result<()> {
    let app = to_wide(exe);
    let mut command_line = to_wide(build_command_line(exe, args));
    let policy: u32 = BREAKAWAY;

    // SAFETY: every pointer refers to a local that outlives the calls that
    // use it. The attribute list is sized by the first call, which is
    // expected to fail, and its u64 storage is suitably aligned.
    unsafe {
        let mut size = 0usize;
        InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut size);
        let mut storage = vec![0u64; size.div_ceil(size_of::<u64>())];
        let list = storage.as_mut_ptr().cast();
        if InitializeProcThreadAttributeList(list, 1, 0, &mut size) == 0 {
            return Err(io::Error::last_os_error());
        }

        let mut startup: STARTUPINFOEXW = zeroed();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = list;
        let mut process: PROCESS_INFORMATION = zeroed();

        let created = UpdateProcThreadAttribute(
            list,
            0,
            ATTRIBUTE_DESKTOP_APP_POLICY,
            ptr::from_ref(&policy).cast(),
            size_of_val(&policy),
            ptr::null_mut(),
            ptr::null_mut(),
        ) != 0
            && CreateProcessW(
                app.as_ptr(),
                command_line.as_mut_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
                0,
                EXTENDED_STARTUPINFO_PRESENT,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::from_ref(&startup).cast(),
                &mut process,
            ) != 0;
        let result = if created {
            CloseHandle(process.hThread);
            CloseHandle(process.hProcess);
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        };
        DeleteProcThreadAttributeList(list);
        result
    }
}
