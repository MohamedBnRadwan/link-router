//! Finds installed browsers through the `StartMenuInternet` registry keys
//! that every Windows browser writes, then reads their profiles.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use linkrouter_core::browser::{exe_from_command, family_from_name, slug};
use linkrouter_core::profiles::{
    chromium_user_data_subdir, firefox_profiles_ini_subpath, parse_chromium_local_state,
    parse_firefox_profiles_ini, Profile,
};
use linkrouter_core::{BrowserFamily, BrowserTarget};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

use super::register::APP_KEY;

const SOURCES: &[(winreg::HKEY, &str)] = &[
    (HKEY_CURRENT_USER, r"SOFTWARE\Clients\StartMenuInternet"),
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\Clients\StartMenuInternet"),
    (
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\WOW6432Node\Clients\StartMenuInternet",
    ),
];

/// Programs that register as browsers but can't usefully open a link.
const NOT_BROWSERS: &[&str] = &[
    // Windows now sends Internet Explorer to Edge.
    "iexplore.exe",
    // Another link picker, which would only ask again.
    "browser_picker.exe",
];

pub fn discover_browsers() -> Vec<BrowserTarget> {
    let own_exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_ascii_lowercase());
    let mut seen = HashSet::new();
    let mut found = Vec::new();

    for &(hive, path) in SOURCES {
        let Ok(clients) = RegKey::predef(hive).open_subkey(path) else {
            continue;
        };
        for key_name in clients.enum_keys().flatten() {
            if key_name.eq_ignore_ascii_case(APP_KEY) {
                continue;
            }
            let Ok(key) = clients.open_subkey(&key_name) else {
                continue;
            };
            let Some(exe) = key
                .open_subkey(r"shell\open\command")
                .and_then(|k| k.get_value::<String, _>(""))
                .ok()
                .and_then(|cmd| exe_from_command(&cmd))
            else {
                continue;
            };
            let exe_lower = exe.to_ascii_lowercase();
            if own_exe.as_deref() == Some(exe_lower.as_str()) || !Path::new(&exe).exists() {
                continue;
            }
            let file_name = exe_lower.rsplit('\\').next().unwrap_or(&exe_lower);
            if NOT_BROWSERS.contains(&file_name) {
                continue;
            }
            if !seen.insert(exe_lower) {
                continue;
            }
            let name = key
                .get_value::<String, _>("")
                .ok()
                .filter(|n| !n.trim().is_empty() && !n.starts_with('@'))
                .unwrap_or_else(|| key_name.clone());
            let family = match family_from_name(&key_name) {
                BrowserFamily::Other => family_from_name(&exe),
                f => f,
            };
            found.push(BrowserTarget::new(slug(&name), name, family, exe));
        }
    }

    found.sort_by_key(|b| b.name.to_lowercase());
    found.into_iter().flat_map(expand_profiles).collect()
}

/// Turns a browser into one entry per profile when it has two or more.
fn expand_profiles(browser: BrowserTarget) -> Vec<BrowserTarget> {
    let profiles = read_profiles(&browser);
    if profiles.len() < 2 {
        return vec![browser];
    }
    let user_data = chromium_user_data_subdir(&browser.exe)
        .and_then(|sub| Some(dirs::data_local_dir()?.join(sub)));
    profiles
        .iter()
        .map(|p| {
            let mut target = browser.with_profile(&p.key, &p.name);
            target.picture = user_data
                .as_ref()
                .zip(p.picture.as_ref())
                .map(|(dir, file)| dir.join(&p.key).join(file));
            target
        })
        .collect()
}

fn read_profiles(browser: &BrowserTarget) -> Vec<Profile> {
    match browser.family {
        BrowserFamily::Chromium => chromium_user_data_subdir(&browser.exe)
            .and_then(|sub| read_under(dirs::data_local_dir(), sub, "Local State"))
            .map(|text| parse_chromium_local_state(&text))
            .unwrap_or_default(),
        BrowserFamily::Firefox => firefox_profiles_ini_subpath(&browser.exe)
            .and_then(|sub| read_under(dirs::data_dir(), sub, ""))
            .map(|text| parse_firefox_profiles_ini(&text))
            .unwrap_or_default(),
        BrowserFamily::Other => Vec::new(),
    }
}

fn read_under(base: Option<PathBuf>, sub: &str, file: &str) -> Option<String> {
    let mut path = base?.join(sub);
    if !file.is_empty() {
        path.push(file);
    }
    std::fs::read_to_string(path).ok()
}
