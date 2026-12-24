//! LinkRouter as a browser on macOS.
//!
//! `src-tauri/Info.plist` says that LinkRouter opens web links, and macOS reads
//! it when it first sees the app. Making it the default browser always shows a
//! question from macOS itself.

use std::ffi::c_void;
use std::process::Command;

use block2::{DynBlock, RcBlock};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSBundle, NSError, NSString, NSURL};

use super::path_of;
use crate::{PlatformError, RegistrationStatus};

const SCHEMES: [&str; 2] = ["http", "https"];

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    /// Takes a `CFURLRef`, which an `NSURL` can stand in for.
    fn LSRegisterURL(url: *const c_void, update: u8) -> i32;
}

/// Path of the app bundle LinkRouter runs from, such as
/// `/Applications/LinkRouter.app`. `None` when only the executable was started.
pub fn own_bundle() -> Option<String> {
    let path = NSBundle::mainBundle().bundlePath().to_string();
    path.ends_with(".app").then_some(path)
}

/// Only needed when macOS has not noticed the app yet.
pub fn register(_exe_path: &str) -> Result<(), PlatformError> {
    if own_bundle().is_none() {
        return Err(PlatformError::Other(
            "start LinkRouter from LinkRouter.app, in your Applications folder".into(),
        ));
    }
    let url = NSBundle::mainBundle().bundleURL();
    let url: *const NSURL = &*url;
    // SAFETY: NSURL and CFURL are interchangeable, and it lives across the call.
    let status = unsafe { LSRegisterURL(url.cast(), 1) };
    if status == 0 {
        Ok(())
    } else {
        Err(PlatformError::Other(format!(
            "macOS could not register the app (error {status})"
        )))
    }
}

pub fn unregister() -> Result<(), PlatformError> {
    Err(PlatformError::Other(
        "macOS removes LinkRouter from the browser list when you delete the app".into(),
    ))
}

pub fn registration_status() -> RegistrationStatus {
    let Some(own) = own_bundle() else {
        return RegistrationStatus::default();
    };
    let workspace = NSWorkspace::sharedWorkspace();
    let registered = example("https").is_some_and(|link| {
        workspace
            .URLsForApplicationsToOpenURL(&link)
            .iter()
            .any(|app| path_of(&app).as_ref() == Some(&own))
    });
    RegistrationStatus {
        registered,
        // Like on Windows, both kinds of links have to come to LinkRouter.
        is_default: SCHEMES.iter().all(|scheme| is_default_for(scheme)),
        by_system: registered,
    }
}

fn example(scheme: &str) -> Option<objc2::rc::Retained<NSURL>> {
    NSURL::URLWithString(&NSString::from_str(&format!("{scheme}://example.com/")))
}

fn is_default_for(scheme: &str) -> bool {
    // Compares ids, because macOS may prefer another copy of the app.
    let own_id = NSBundle::mainBundle().bundleIdentifier();
    let default_id = example(scheme)
        .and_then(|link| NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&link))
        .and_then(|app| NSBundle::bundleWithURL(&app))
        .and_then(|bundle| bundle.bundleIdentifier());
    own_id.is_some() && own_id == default_id
}

/// Asks macOS to make LinkRouter the default browser. macOS then asks the
/// person, and nothing changes until they agree.
pub fn open_default_apps_settings() -> Result<(), PlatformError> {
    if own_bundle().is_none() {
        return register("");
    }
    // One after the other, like Chrome does, so that saying no to the first
    // question doesn't bring up a second one.
    let then_https = RcBlock::new(|error: *mut NSError| {
        if error.is_null() {
            set_default_for("https", None);
        }
    });
    set_default_for("http", Some(&then_https));
    Ok(())
}

fn set_default_for(scheme: &str, done: Option<&DynBlock<dyn Fn(*mut NSError)>>) {
    NSWorkspace::sharedWorkspace()
        .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
            &NSBundle::mainBundle().bundleURL(),
            &NSString::from_str(scheme),
            done,
        );
}

pub fn open_web_page(url: &str) -> Result<(), PlatformError> {
    Command::new("/usr/bin/open").arg(url).spawn()?;
    Ok(())
}
