//! Registers LinkRouter as a browser for the current user, with a `.desktop`
//! file in their own data folder. No admin rights are needed.
//!
//! A package such as the `.deb` puts that file in a system folder instead, so
//! there is nothing left to register.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use linkrouter_core::desktop_entry::{default_app, quote_exec};

use super::apps::{data_dirs, read_entry, resolve_program};
use crate::{PlatformError, RegistrationStatus};

/// Name of LinkRouter's `.desktop` file. Tauri gives it the same name in the
/// packages it builds.
pub const DESKTOP_FILE: &str = "LinkRouter.desktop";
const SCHEMES: [&str; 2] = ["x-scheme-handler/http", "x-scheme-handler/https"];

const ICON: &[u8] = include_bytes!("../../../../src-tauri/icons/128x128.png");
const ICON_FILE: &str = "icons/hicolor/128x128/apps/linkrouter.png";

fn own_data_dir() -> Result<PathBuf, PlatformError> {
    dirs::data_dir().ok_or_else(|| PlatformError::Other("could not find your data folder".into()))
}

/// Whether a package registered this copy of LinkRouter for everyone.
fn registered_by_package() -> bool {
    let own_exe = std::env::current_exe().ok();
    data_dirs()
        .iter()
        // The first one is the person's own folder.
        .skip(1)
        .filter_map(|dir| read_entry(&dir.join("applications").join(DESKTOP_FILE)))
        .any(|entry| own_exe.is_some() && resolve_program(entry.program()) == own_exe)
}

pub fn register(exe_path: &str) -> Result<(), PlatformError> {
    if registered_by_package() {
        return Ok(());
    }
    let data = own_data_dir()?;
    write(&data.join(ICON_FILE), ICON)?;
    let entry = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=LinkRouter\n\
         GenericName=Web Browser\n\
         Comment=Sends each link to the right browser, or asks you which one to use.\n\
         Exec={} %u\n\
         Icon=linkrouter\n\
         Terminal=false\n\
         Categories=Network;WebBrowser;\n\
         MimeType={};\n\
         StartupWMClass=linkrouter\n",
        quote_exec(exe_path),
        SCHEMES.join(";")
    );
    let apps = data.join("applications");
    write(&apps.join(DESKTOP_FILE), entry.as_bytes())?;
    update_app_list(&apps);
    Ok(())
}

pub fn unregister() -> Result<(), PlatformError> {
    if registered_by_package() {
        return Err(PlatformError::Other(
            "uninstall the LinkRouter package to remove it from the browser list".into(),
        ));
    }
    let data = own_data_dir()?;
    let apps = data.join("applications");
    remove(&apps.join(DESKTOP_FILE))?;
    remove(&data.join(ICON_FILE))?;
    update_app_list(&apps);
    Ok(())
}

pub fn registration_status() -> RegistrationStatus {
    let by_system = registered_by_package();
    let registered = by_system
        || dirs::data_dir()
            .is_some_and(|dir| dir.join("applications").join(DESKTOP_FILE).is_file());
    // Like on Windows, both kinds of links have to come to LinkRouter.
    let lists: Vec<String> = mimeapps_lists()
        .iter()
        .filter_map(|path| fs::read_to_string(path).ok())
        .collect();
    let is_default = registered
        && SCHEMES.iter().all(|scheme| {
            let default = lists.iter().find_map(|list| default_app(list, scheme));
            default == Some(DESKTOP_FILE)
        });
    RegistrationStatus {
        registered,
        is_default,
        by_system,
    }
}

/// The files that hold default apps, the one that wins first.
fn mimeapps_lists() -> Vec<PathBuf> {
    let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let names: Vec<String> = desktops
        .split(':')
        .filter(|desktop| !desktop.is_empty())
        .map(|desktop| format!("{}-mimeapps.list", desktop.to_ascii_lowercase()))
        .chain(["mimeapps.list".to_string()])
        .collect();
    let shared = std::env::var_os("XDG_CONFIG_DIRS")
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    dirs::config_dir()
        .into_iter()
        .chain(std::env::split_paths(&shared))
        .chain(data_dirs().iter().map(|dir| dir.join("applications")))
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .collect()
}

/// Makes LinkRouter the default browser. Linux desktops let an app do this
/// itself, and the person asked for it by pressing the button.
pub fn open_default_apps_settings() -> Result<(), PlatformError> {
    let set = |program: &str, args: &[&str]| {
        Command::new(program)
            .args(args)
            // xdg-settings refuses to change anything when this is set.
            .env_remove("BROWSER")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
    };
    let [http, https] = SCHEMES;
    let _ = set("xdg-mime", &["default", DESKTOP_FILE, http, https]);
    // KDE also has a setting of its own. Elsewhere this adds nothing, and can
    // take more than ten seconds.
    let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if desktops.split(':').any(|desktop| desktop == "KDE") {
        let args = ["set", "default-web-browser", DESKTOP_FILE];
        let _ = set("xdg-settings", &args);
    }
    if registration_status().is_default {
        return Ok(());
    }
    Err(PlatformError::Other(
        "could not change the default browser. Choose LinkRouter in your system's settings, \
         under Default Applications"
            .into(),
    ))
}

pub fn open_web_page(url: &str) -> Result<(), PlatformError> {
    Command::new("xdg-open").arg(url).spawn()?;
    Ok(())
}

fn autostart_file() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("autostart").join(DESKTOP_FILE))
}

pub fn autostart_enabled() -> bool {
    // Desktops turn an entry off by hiding it or with a key of their own.
    autostart_file()
        .and_then(|path| fs::read_to_string(path).ok())
        .is_some_and(|text| {
            !text.lines().any(|line| {
                matches!(
                    line.trim(),
                    "Hidden=true" | "X-GNOME-Autostart-enabled=false"
                )
            })
        })
}

pub fn set_autostart(exe_path: &str, enabled: bool) -> Result<(), PlatformError> {
    let path = autostart_file()
        .ok_or_else(|| PlatformError::Other("could not find your settings folder".into()))?;
    if !enabled {
        return Ok(remove(&path)?);
    }
    let entry = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=LinkRouter\n\
         Exec={} --background\n\
         Icon=linkrouter\n\
         Terminal=false\n",
        quote_exec(exe_path)
    );
    Ok(write(&path, entry.as_bytes())?)
}

/// Refreshes the desktop's list of which app opens what, where it keeps one.
fn update_app_list(apps: &Path) {
    let _ = Command::new("update-desktop-database")
        .arg("-q")
        .arg(apps)
        .stderr(Stdio::null())
        .status();
}

fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
