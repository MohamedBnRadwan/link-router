//! Finds installed browsers: the apps that say they open web links. Then
//! reads their profiles.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use linkrouter_core::browser::{family_from_name, slug};
use linkrouter_core::desktop_entry::file_name;
use linkrouter_core::profiles::{
    linux_chromium_config_subdir, linux_firefox_profiles_inis, parse_chromium_local_state,
    parse_firefox_profiles_ini, Profile,
};
use linkrouter_core::{BrowserFamily, BrowserTarget};

use super::apps::{installed_apps, resolve_program, App};
use super::register::DESKTOP_FILE;

pub fn discover_browsers() -> Vec<BrowserTarget> {
    let own_exe = std::env::current_exe().ok();
    let mut ids = HashSet::new();
    let mut found = Vec::new();
    for app in installed_apps() {
        let entry = &app.entry;
        if entry.hidden
            || app.id == DESKTOP_FILE
            || !entry.handles("x-scheme-handler/http")
            || !entry.handles("x-scheme-handler/https")
        {
            continue;
        }
        // Skips apps that are gone, and copies of LinkRouter.
        let program = resolve_program(entry.program());
        if program.is_none() || program == own_exe {
            continue;
        }
        // The same browser can be installed in more than one way. Rules use the
        // id, so it must not depend on what else is installed.
        let id = match packaging(&app) {
            Some(kind) => slug(&format!("{} {kind}", entry.name)),
            None => slug(&entry.name),
        };
        if !ids.insert(id.clone()) {
            continue;
        }
        let family = match family_from_name(&app.id) {
            BrowserFamily::Other => family_from_name(file_name(entry.program())),
            family => family,
        };
        let (exe, args) = entry.command.split_first().expect("a parsed command");
        let mut browser = BrowserTarget::new(id, &entry.name, family, exe);
        browser.args = args.to_vec();
        browser.icon_source = app.path.to_string_lossy().into_owned();
        found.push((app, browser));
    }
    let names: Vec<String> = found.iter().map(|(_, b)| b.name.clone()).collect();
    for (app, browser) in &mut found {
        let shared = names.iter().filter(|name| **name == browser.name).count() > 1;
        if let Some(kind) = packaging(app).filter(|_| shared) {
            browser.name = format!("{} ({kind})", browser.name);
            browser.browser_name = browser.name.clone();
        }
    }
    found.sort_by_key(|(_, browser)| browser.name.to_lowercase());
    found
        .into_iter()
        .flat_map(|(app, browser)| expand_profiles(&app, browser))
        .collect()
}

fn packaging(app: &App) -> Option<&'static str> {
    if app.entry.flatpak_id().is_some() {
        Some("Flatpak")
    } else if app.entry.is_snap() {
        Some("Snap")
    } else {
        None
    }
}

/// Turns a browser into one entry per profile when it has two or more.
fn expand_profiles(app: &App, browser: BrowserTarget) -> Vec<BrowserTarget> {
    let (profiles, pictures) = match browser.family {
        BrowserFamily::Chromium => chromium_profiles(app).unwrap_or_default(),
        BrowserFamily::Firefox => (firefox_profiles(app).unwrap_or_default(), PathBuf::new()),
        BrowserFamily::Other => Default::default(),
    };
    if profiles.len() < 2 {
        return vec![browser];
    }
    profiles
        .iter()
        .map(|profile| {
            let mut target = browser.with_profile(&profile.key, &profile.name);
            target.picture = profile
                .picture
                .as_ref()
                .map(|file| pictures.join(&profile.key).join(file));
            target
        })
        .collect()
}

/// The name to look a browser's folders up by.
fn lookup_name(app: &App) -> &str {
    app.entry
        .flatpak_id()
        .unwrap_or_else(|| file_name(app.entry.program()))
}

/// The profiles, and the folder that holds them.
fn chromium_profiles(app: &App) -> Option<(Vec<Profile>, PathBuf)> {
    let name = lookup_name(app);
    let subdir = linux_chromium_config_subdir(name)?;
    let folders = if app.entry.flatpak_id().is_some() {
        vec![dirs::home_dir()?.join(".var/app").join(name).join("config")]
    } else if app.entry.is_snap() {
        let snap = dirs::home_dir()?.join("snap").join(name);
        vec![snap.join("common"), snap.join("current/.config")]
    } else {
        vec![dirs::config_dir()?]
    };
    folders
        .into_iter()
        .map(|folder| folder.join(subdir))
        .find_map(|folder| {
            let state = fs::read_to_string(folder.join("Local State")).ok()?;
            Some((parse_chromium_local_state(&state), folder))
        })
}

fn firefox_profiles(app: &App) -> Option<Vec<Profile>> {
    let name = lookup_name(app);
    let home = if app.entry.flatpak_id().is_some() {
        dirs::home_dir()?.join(".var/app").join(name)
    } else if app.entry.is_snap() {
        dirs::home_dir()?.join("snap").join(name).join("common")
    } else {
        dirs::home_dir()?
    };
    linux_firefox_profiles_inis(name)
        .iter()
        .find_map(|ini| fs::read_to_string(home.join(ini)).ok())
        .map(|text| parse_firefox_profiles_ini(&text))
}
