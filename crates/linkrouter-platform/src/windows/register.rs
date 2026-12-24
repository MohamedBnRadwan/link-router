//! Registers LinkRouter as a browser for the current user.
//!
//! Windows 10 and 11 do not let an app make itself the default browser. An
//! app can only register itself so it shows up in Settings > Default apps,
//! where the person picks it. Everything here is written under
//! `HKEY_CURRENT_USER`, so no admin rights are needed.
//!
//! The packaged (MSIX) version is different: Windows registers it from the
//! `http`, `https`, `.htm` and `.html` entries in `msix/AppxManifest.xml` when
//! it is installed, and any registry keys it wrote would be private to it.

use std::io;

use windows_sys::Win32::UI::Shell::{
    SHChangeNotify, ShellExecuteW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
use winreg::RegKey;

use super::package::{app_user_model_id, package_family_name};
use super::wide::to_wide;
use crate::{PlatformError, RegistrationStatus};

/// Name of our key under `StartMenuInternet` and in `RegisteredApplications`.
pub const APP_KEY: &str = "LinkRouter";
const APP_NAME: &str = "LinkRouter";
const APP_DESCRIPTION: &str = "Sends each link to the right browser, or asks you which one to use.";
const PROG_ID: &str = "LinkRouterURL";
const CLIENT_PATH: &str = r"Software\Clients\StartMenuInternet\LinkRouter";
const CAPABILITIES_PATH: &str = r"Software\Clients\StartMenuInternet\LinkRouter\Capabilities";
const PROG_ID_PATH: &str = r"Software\Classes\LinkRouterURL";
const REGISTERED_APPS: &str = r"Software\RegisteredApplications";

pub fn register(exe_path: &str) -> Result<(), PlatformError> {
    if package_family_name().is_some() {
        return Ok(());
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    // Without quotes, like other browsers write it.
    let icon = format!("{exe_path},0");
    let open_url = format!("\"{exe_path}\" \"%1\"");

    // The URL handler that Windows calls with the link.
    let (prog, _) = hkcu.create_subkey(PROG_ID_PATH)?;
    prog.set_value("", &"LinkRouter URL")?;
    prog.set_value("URL Protocol", &"")?;
    prog.create_subkey("DefaultIcon")?.0.set_value("", &icon)?;
    prog.create_subkey(r"shell\open\command")?
        .0
        .set_value("", &open_url)?;
    let (app, _) = prog.create_subkey("Application")?;
    app.set_value("ApplicationName", &APP_NAME)?;
    app.set_value("ApplicationDescription", &APP_DESCRIPTION)?;
    app.set_value("ApplicationIcon", &icon)?;

    // The browser entry that Settings > Default apps lists.
    let (client, _) = hkcu.create_subkey(CLIENT_PATH)?;
    client.set_value("", &APP_NAME)?;
    client
        .create_subkey("DefaultIcon")?
        .0
        .set_value("", &icon)?;
    client
        .create_subkey(r"shell\open\command")?
        .0
        .set_value("", &format!("\"{exe_path}\""))?;

    let (caps, _) = hkcu.create_subkey(CAPABILITIES_PATH)?;
    caps.set_value("ApplicationName", &APP_NAME)?;
    caps.set_value("ApplicationDescription", &APP_DESCRIPTION)?;
    caps.set_value("ApplicationIcon", &icon)?;
    caps.create_subkey("StartMenu")?
        .0
        .set_value("StartMenuInternet", &APP_KEY)?;
    let (urls, _) = caps.create_subkey("URLAssociations")?;
    urls.set_value("http", &PROG_ID)?;
    urls.set_value("https", &PROG_ID)?;

    let (registered, _) = hkcu.create_subkey(REGISTERED_APPS)?;
    registered.set_value(APP_KEY, &CAPABILITIES_PATH)?;

    notify_association_change();
    Ok(())
}

pub fn unregister() -> Result<(), PlatformError> {
    if package_family_name().is_some() {
        return Err(PlatformError::Other(
            "Windows removes this version from the browser list when you uninstall it".into(),
        ));
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    ignore_missing(hkcu.delete_subkey_all(CLIENT_PATH))?;
    ignore_missing(hkcu.delete_subkey_all(PROG_ID_PATH))?;
    if let Ok(registered) =
        hkcu.open_subkey_with_flags(REGISTERED_APPS, winreg::enums::KEY_SET_VALUE)
    {
        ignore_missing(registered.delete_value(APP_KEY))?;
    }
    notify_association_change();
    Ok(())
}

pub fn registration_status() -> RegistrationStatus {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let aumid = app_user_model_id();
    let registered = package_family_name().is_some()
        || (hkcu
            .open_subkey(REGISTERED_APPS)
            .and_then(|k| k.get_value::<String, _>(APP_KEY))
            .is_ok()
            && hkcu.open_subkey(PROG_ID_PATH).is_ok());
    let is_ours = |prog_id: &str| match &aumid {
        Some(aumid) => prog_id_belongs_to(prog_id, aumid),
        None => prog_id.eq_ignore_ascii_case(PROG_ID),
    };
    // Only report LinkRouter as the default when it handles both http and
    // https links; otherwise some links would still bypass it.
    let is_default = ["http", "https"].iter().all(|scheme| {
        ["UserChoiceLatest", "UserChoice"].iter().any(|choice| {
            hkcu.open_subkey(format!(
                r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\{choice}"
            ))
            .and_then(|k| k.get_value::<String, _>("ProgId"))
            .is_ok_and(|id| is_ours(&id))
        })
    });
    RegistrationStatus {
        registered,
        is_default,
        by_system: package_family_name().is_some(),
    }
}

/// Windows gives a packaged app generated ProgIDs, such as `AppX07yd...`, that
/// name the app they belong to.
fn prog_id_belongs_to(prog_id: &str, aumid: &str) -> bool {
    RegKey::predef(HKEY_CLASSES_ROOT)
        .open_subkey(format!(r"{prog_id}\Application"))
        .and_then(|k| k.get_value::<String, _>("AppUserModelID"))
        .is_ok_and(|id| id.eq_ignore_ascii_case(aumid))
}

pub fn open_default_apps_settings() -> Result<(), PlatformError> {
    // Windows 11 opens LinkRouter's own page directly with this link;
    // Windows 10 ignores the parameter and shows the general page.
    let app = match app_user_model_id() {
        // `!` is the only character in the ID that needs escaping.
        Some(aumid) => format!("registeredAUMID={}", aumid.replace('!', "%21")),
        None => format!("registeredAppUser={APP_KEY}"),
    };
    open_uri(&format!("ms-settings:defaultapps?{app}"))
}

pub fn open_startup_settings() -> Result<(), PlatformError> {
    open_uri("ms-settings:startupapps")
}

pub fn open_web_page(url: &str) -> Result<(), PlatformError> {
    open_uri(url)
}

fn open_uri(uri: &str) -> Result<(), PlatformError> {
    let uri = to_wide(uri);
    let verb = to_wide("open");
    // SAFETY: all strings are null-terminated and live across the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            uri.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW returns a value greater than 32 on success.
    if result as isize > 32 {
        Ok(())
    } else {
        Err(PlatformError::Other(format!(
            "Windows could not open the page (error {})",
            result as isize
        )))
    }
}

fn notify_association_change() {
    // SAFETY: documented usage; no pointers are passed.
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
}

pub fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
