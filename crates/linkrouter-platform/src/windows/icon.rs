//! Reads an app's icon from its executable, for the app that opened a link and
//! for each browser.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};

use linkrouter_core::icon::{bgra_to_rgba, rgba_to_png_data_url};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SendMessageW, ICON_BIG, SM_CXICON, WM_SETICON,
};

use super::wide::to_wide;

/// In pixels. Twice the size it is shown at, so it stays sharp when Windows
/// scales the screen.
const ICON_SIZE: u32 = 64;

/// The executable's main icon as a PNG `data:` URL, or `None` if it has no
/// icon we can read (for example some Store apps).
pub fn app_icon_data_url(exe_path: &str) -> Option<String> {
    let icon = extract_icon(exe_path, ICON_SIZE)?;
    let result = icon_to_data_url(icon);
    // SAFETY: `icon` came from `extract_icon` and is destroyed once.
    unsafe { DestroyIcon(icon) };
    result
}

/// Gives a window LinkRouter's icon in the large size, for the taskbar and
/// Alt+Tab. Tauri sets only the small one.
pub fn set_window_icon(window: isize) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    // SAFETY: only reads a system setting.
    let size = unsafe { GetSystemMetrics(SM_CXICON) };
    if let Some(icon) = extract_icon(&exe.to_string_lossy(), size as u32) {
        // SAFETY: Windows ignores the message if the window is gone. The icon
        // stays loaded for as long as the window may use it.
        unsafe { SendMessageW(window as _, WM_SETICON, ICON_BIG as usize, icon as isize) };
    }
}

/// Loads the main icon of an executable. The caller destroys it.
fn extract_icon(exe_path: &str, size: u32) -> Option<HICON> {
    let wide = to_wide(exe_path);
    let mut large: HICON = std::ptr::null_mut();
    // SAFETY: `wide` is null-terminated and we ask for one icon.
    let result = unsafe {
        SHDefExtractIconW(
            wide.as_ptr(),
            0,
            0,
            &mut large,
            std::ptr::null_mut(),
            size,
        )
    };
    // Zero is S_OK; S_FALSE means there is no icon.
    (result == 0 && !large.is_null()).then_some(large)
}

fn icon_to_data_url(icon: HICON) -> Option<String> {
    // SAFETY: ICONINFO is a plain struct filled by GetIconInfo; the bitmaps
    // it returns are owned by us and deleted below.
    let info = unsafe {
        let mut info: ICONINFO = zeroed();
        if GetIconInfo(icon, &mut info) == 0 {
            return None;
        }
        info
    };
    let result = if info.hbmColor.is_null() {
        None
    } else {
        bitmap_to_data_url(info.hbmColor)
    };
    // SAFETY: both handles came from GetIconInfo; deleting null is a no-op.
    unsafe {
        DeleteObject(info.hbmColor as HGDIOBJ);
        DeleteObject(info.hbmMask as HGDIOBJ);
    }
    result
}

fn bitmap_to_data_url(bitmap: HBITMAP) -> Option<String> {
    // SAFETY: the BITMAP and BITMAPINFO structs are sized as the API needs,
    // and the pixel buffer holds width * height 32-bit pixels.
    unsafe {
        let mut bmp: BITMAP = zeroed();
        if GetObjectW(
            bitmap as HGDIOBJ,
            size_of::<BITMAP>() as i32,
            &mut bmp as *mut BITMAP as *mut c_void,
        ) == 0
        {
            return None;
        }
        let (width, height) = (bmp.bmWidth, bmp.bmHeight);
        if width <= 0 || height <= 0 || width > 512 || height > 512 {
            return None;
        }

        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = width;
        bi.bmiHeader.biHeight = height; // positive: bottom-up rows
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;

        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let lines = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            pixels.as_mut_ptr().cast(),
            &mut bi,
            DIB_RGB_COLORS,
        );
        DeleteDC(dc);
        if lines == 0 {
            return None;
        }
        let rgba = bgra_to_rgba(&pixels, width as u32, height as u32, true);
        rgba_to_png_data_url(&rgba, width as u32, height as u32)
    }
}
