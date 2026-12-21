//! "Start with Windows" for the unpackaged version, through the current
//! user's `Run` registry key. The packaged version declares a startup task in
//! `msix/AppxManifest.xml` instead, which the person turns on in Settings.

use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
use winreg::RegKey;

use super::register::{ignore_missing, APP_KEY};
use crate::PlatformError;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager and Settings record that a `Run` entry is turned off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

pub fn autostart_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let listed = hkcu
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>(APP_KEY))
        .is_ok();
    // The first byte is odd when the entry is turned off.
    let turned_off = hkcu
        .open_subkey(APPROVED)
        .and_then(|k| k.get_raw_value(APP_KEY))
        .is_ok_and(|v| v.bytes.first().is_some_and(|b| b & 1 == 1));
    listed && !turned_off
}

pub fn set_autostart(exe_path: &str, enabled: bool) -> Result<(), PlatformError> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    // Forget an earlier "off" from Task Manager, so this choice wins.
    if let Ok(approved) = hkcu.open_subkey_with_flags(APPROVED, KEY_SET_VALUE) {
        ignore_missing(approved.delete_value(APP_KEY))?;
    }
    let (run, _) = hkcu.create_subkey(RUN)?;
    if enabled {
        run.set_value(APP_KEY, &format!("\"{exe_path}\" --background"))?;
    } else {
        ignore_missing(run.delete_value(APP_KEY))?;
    }
    Ok(())
}
