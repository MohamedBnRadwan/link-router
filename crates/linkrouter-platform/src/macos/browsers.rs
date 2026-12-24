//! Finds installed browsers: the apps that macOS says can open a web link.
//! Then reads their profiles.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use linkrouter_core::browser::{family_from_name, slug};
use linkrouter_core::profiles::{
    macos_chromium_support_subdir, macos_firefox_profiles_ini, parse_chromium_local_state,
    parse_firefox_profiles_ini, Profile,
};
use linkrouter_core::{BrowserFamily, BrowserTarget};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSBundle, NSString, NSURL};

use super::path_of;

pub fn discover_browsers() -> Vec<BrowserTarget> {
    let own_id = NSBundle::mainBundle().bundleIdentifier();
    let Some(link) = NSURL::URLWithString(&NSString::from_str("https://example.com/")) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for app in NSWorkspace::sharedWorkspace().URLsForApplicationsToOpenURL(&link) {
        let (Some(path), Some(bundle)) = (path_of(&app), NSBundle::bundleWithURL(&app)) else {
            continue;
        };
        let Some(id) = bundle.bundleIdentifier() else {
            continue;
        };
        // macOS lists every copy of an app, the one it would use first.
        if Some(&id) == own_id.as_ref() || !seen.insert(id.to_string()) {
            continue;
        }
        let id = id.to_string();
        let name = app_name(&path);
        let family = match family_from_name(&id) {
            BrowserFamily::Other => family_from_name(&name),
            family => family,
        };
        found.push((id, BrowserTarget::new(slug(&name), name, family, path)));
    }
    found.sort_by_key(|(_, browser)| browser.name.to_lowercase());
    found
        .into_iter()
        .flat_map(|(id, browser)| expand_profiles(&id, browser))
        .collect()
}

/// `Google Chrome` for `/Applications/Google Chrome.app`.
fn app_name(path: &str) -> String {
    let file = path.trim_end_matches('/').rsplit('/').next();
    let file = file.unwrap_or(path);
    file.strip_suffix(".app").unwrap_or(file).to_string()
}

/// Turns a browser into one entry per profile when it has two or more.
fn expand_profiles(bundle_id: &str, browser: BrowserTarget) -> Vec<BrowserTarget> {
    let (profiles, pictures) = match browser.family {
        BrowserFamily::Chromium => chromium_profiles(bundle_id).unwrap_or_default(),
        BrowserFamily::Firefox => (
            firefox_profiles(bundle_id).unwrap_or_default(),
            PathBuf::new(),
        ),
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

/// The profiles, and the folder that holds them.
fn chromium_profiles(bundle_id: &str) -> Option<(Vec<Profile>, PathBuf)> {
    let folder = dirs::data_dir()?.join(macos_chromium_support_subdir(bundle_id)?);
    let state = fs::read_to_string(folder.join("Local State")).ok()?;
    Some((parse_chromium_local_state(&state), folder))
}

fn firefox_profiles(bundle_id: &str) -> Option<Vec<Profile>> {
    let ini = dirs::data_dir()?.join(macos_firefox_profiles_ini(bundle_id)?);
    fs::read_to_string(ini)
        .ok()
        .map(|text| parse_firefox_profiles_ini(&text))
}
