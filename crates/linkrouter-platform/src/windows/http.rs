//! A single HTTPS download, using the HTTP client built into Windows, so it
//! follows the PC's proxy and certificate settings.

use std::ffi::c_void;
use std::{io, ptr};

use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};

use super::wide::to_wide;
use crate::PlatformError;

// From `winhttp.h`.
const ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
const FLAG_SECURE: u32 = 0x0080_0000;
const QUERY_STATUS_CODE_AS_NUMBER: u32 = 19 | 0x2000_0000;
const HTTPS_PORT: u16 = 443;

const TIMEOUT_MS: i32 = 10_000;
/// Far more than the answers we ask for.
const MAX_BYTES: usize = 1024 * 1024;

struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from WinHTTP and is closed once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Downloads `https://<host><path>` as text. Sends nothing but the request and
/// the app's name.
pub fn https_get(host: &str, path: &str) -> Result<String, PlatformError> {
    let agent = to_wide("LinkRouter");
    let host = to_wide(host);
    let verb = to_wide("GET");
    let path = to_wide(path);

    // SAFETY: all strings are null-terminated and outlive the calls, every
    // buffer is passed with its real size, and the handles are closed in
    // reverse order when this function returns.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            agent.as_ptr(),
            ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        ))?;
        // Finding the server, connecting, sending and receiving.
        let t = TIMEOUT_MS;
        check(WinHttpSetTimeouts(session.0, t, t, t, t))?;
        let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), HTTPS_PORT, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            verb.as_ptr(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null_mut(),
            FLAG_SECURE,
        ))?;
        let sent = WinHttpSendRequest(request.0, ptr::null(), 0, ptr::null_mut(), 0, 0, 0);
        check(sent)?;
        check(WinHttpReceiveResponse(request.0, ptr::null_mut()))?;

        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        check(WinHttpQueryHeaders(
            request.0,
            QUERY_STATUS_CODE_AS_NUMBER,
            ptr::null(),
            ptr::from_mut(&mut status).cast(),
            &mut size,
            ptr::null_mut(),
        ))?;
        if status != 200 {
            return Err(PlatformError::Other(format!(
                "the server answered with error {status}"
            )));
        }

        let mut body = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let mut read = 0u32;
            check(WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > MAX_BYTES {
                return Err(PlatformError::Other("the answer was too long".into()));
            }
        }
        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}
