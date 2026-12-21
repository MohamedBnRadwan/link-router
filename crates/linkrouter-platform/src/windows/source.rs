//! Finds the app that opened a link.
//!
//! When an app opens a link, Windows starts the default browser (here,
//! LinkRouter) as a child of that app. So the source app is our parent
//! process. Some apps go through a helper such as `cmd.exe /c start`, so
//! helpers like that are skipped and their parent is used instead.

use std::collections::HashMap;
use std::mem::{size_of, zeroed};

use linkrouter_core::SourceApp;
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::wide::{from_wide, to_wide};

/// Launch helpers that stand between the real app and LinkRouter.
const HELPERS: &[&str] = &[
    "cmd.exe",
    "conhost.exe",
    "rundll32.exe",
    "powershell.exe",
    "pwsh.exe",
    "openwith.exe",
];

/// How far up the process tree to look past helpers.
const MAX_DEPTH: usize = 4;

pub fn detect_source_app() -> Option<SourceApp> {
    let parents = snapshot_parents()?;
    // SAFETY: no preconditions.
    let mut child = unsafe { GetCurrentProcessId() };
    let mut child_start = process_start_time(child);

    for _ in 0..MAX_DEPTH {
        let &(parent, _) = parents.get(&child)?;
        if parent == 0 {
            return None;
        }
        // A parent that started after its child is a different process that
        // reused the PID of the real (already exited) parent.
        let parent_start = process_start_time(parent);
        if let (Some(c), Some(p)) = (child_start, parent_start) {
            if p > c {
                return None;
            }
        }
        let parent_name = parents
            .get(&parent)
            .map(|(_, exe)| exe.clone())
            .unwrap_or_default();
        if HELPERS.iter().any(|h| parent_name.eq_ignore_ascii_case(h)) {
            child = parent;
            child_start = parent_start;
            continue;
        }
        return Some(describe(parent, &parent_name));
    }
    None
}

/// Maps each process id to (parent id, exe file name).
fn snapshot_parents() -> Option<HashMap<u32, (u32, String)>> {
    // SAFETY: plain Win32 calls; the handle is closed before returning and
    // the entry struct is initialised with its size as the API requires.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut map = HashMap::new();
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut entry);
        while ok != 0 {
            map.insert(
                entry.th32ProcessID,
                (entry.th32ParentProcessID, from_wide(&entry.szExeFile)),
            );
            ok = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
        Some(map)
    }
}

struct ProcessHandle(HANDLE);

impl ProcessHandle {
    fn open(pid: u32) -> Option<Self> {
        // SAFETY: OpenProcess has no preconditions; a null result is handled.
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!h.is_null()).then_some(Self(h))
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcess and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn process_start_time(pid: u32) -> Option<u64> {
    let h = ProcessHandle::open(pid)?;
    // SAFETY: all out-pointers point to valid FILETIME values.
    unsafe {
        let mut created: FILETIME = zeroed();
        let mut exited: FILETIME = zeroed();
        let mut kernel: FILETIME = zeroed();
        let mut user: FILETIME = zeroed();
        if GetProcessTimes(h.0, &mut created, &mut exited, &mut kernel, &mut user) == 0 {
            return None;
        }
        Some(((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64)
    }
}

fn process_image_path(pid: u32) -> Option<String> {
    let h = ProcessHandle::open(pid)?;
    let mut buf = vec![0u16; 32_768];
    let mut len = buf.len() as u32;
    // SAFETY: buf has `len` u16s of space; len is updated to the length used.
    let ok =
        unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) };
    (ok != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

fn describe(pid: u32, exe_name: &str) -> SourceApp {
    match process_image_path(pid) {
        Some(path) => {
            let description = file_description(&path);
            SourceApp::from_path(&path, description)
        }
        // Elevated or protected processes cannot be opened; the snapshot
        // still gives us the file name.
        None => SourceApp {
            exe_name: exe_name.to_string(),
            display_name: exe_name
                .rsplit_once('.')
                .map_or(exe_name, |(stem, _)| stem)
                .to_string(),
            exe_path: None,
        },
    }
}

/// Reads the "File description" from an executable's version info, such as
/// "Microsoft Teams" for `ms-teams.exe`.
fn file_description(path: &str) -> Option<String> {
    let wide_path = to_wide(path);
    // SAFETY: the version buffer is sized by GetFileVersionInfoSizeW, and
    // pointers returned by VerQueryValueW point inside that buffer, which
    // outlives every read below.
    unsafe {
        let size = GetFileVersionInfoSizeW(wide_path.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(wide_path.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }

        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len: u32 = 0;
        let translation = to_wide(r"\VarFileInfo\Translation");
        let mut langs: Vec<(u16, u16)> = Vec::new();
        if VerQueryValueW(
            data.as_ptr().cast(),
            translation.as_ptr(),
            &mut ptr,
            &mut len,
        ) != 0
            && len >= 4
        {
            let pairs = std::slice::from_raw_parts(ptr as *const u16, (len / 2) as usize);
            langs.extend(
                pairs
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&[lang, cp]| (lang, cp)),
            );
        }
        // Common fallbacks: US English with Unicode or Windows-1252.
        langs.extend([(0x0409, 0x04B0), (0x0409, 0x04E4)]);

        for (lang, codepage) in langs {
            let query = to_wide(format!(
                r"\StringFileInfo\{lang:04x}{codepage:04x}\FileDescription"
            ));
            if VerQueryValueW(data.as_ptr().cast(), query.as_ptr(), &mut ptr, &mut len) != 0
                && len > 0
            {
                let text = std::slice::from_raw_parts(ptr as *const u16, len as usize);
                let text = from_wide(text);
                if !text.trim().is_empty() {
                    return Some(text.trim().to_string());
                }
            }
        }
        None
    }
}
