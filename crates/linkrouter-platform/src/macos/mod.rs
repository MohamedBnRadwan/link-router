//! macOS implementation.
//!
//! On macOS a browser is an app bundle, such as `/Applications/Safari.app`, so
//! that is what a [`linkrouter_core::BrowserTarget`] and a
//! [`linkrouter_core::SourceApp`] name here instead of an executable.

mod autostart;
mod browsers;
mod icon;
mod register;
mod source;

use std::io;
use std::process::Command;

use objc2_foundation::NSURL;

pub use crate::curl::https_get;
pub use autostart::{autostart_enabled, set_autostart};
pub use browsers::discover_browsers;
pub use icon::app_icon_data_url;
pub use register::{
    open_default_apps_settings, open_web_page, own_bundle, register, registration_status,
    unregister,
};
pub use source::detect_source_app;

use crate::PlatformError;

pub fn package_family_name() -> Option<&'static str> {
    None
}

/// Opens a link, the last argument, in a browser through macOS. If LinkRouter
/// started the browser itself, macOS would treat the browser as a part of
/// LinkRouter, for example when it asks to use the camera.
pub fn launch(app: &str, args: &[String]) -> io::Result<()> {
    let mut open = Command::new("/usr/bin/open");
    match args {
        // Safari and others only take links from macOS, not as an argument.
        [link] => open.args(["-a", app, link]),
        [new_tab, link] if new_tab == "-new-tab" => open.args(["-a", app, link]),
        // A running browser ignores arguments, unless a second copy of it hands
        // them over.
        _ => open.args(["-n", "-a", app, "--args"]).args(args),
    };
    run(&mut open)
}

/// Starts another copy of LinkRouter.
pub fn start_another(args: &[String]) -> io::Result<()> {
    match own_bundle() {
        Some(bundle) => run(Command::new("/usr/bin/open")
            .args(["-n", "-a", &bundle, "--args"])
            .args(args)),
        None => Command::new(std::env::current_exe()?)
            .args(args)
            .spawn()
            .map(drop),
    }
}

fn run(command: &mut Command) -> io::Result<()> {
    let output = command.output()?;
    if output.status.success() {
        return Ok(());
    }
    let error = String::from_utf8_lossy(&output.stderr);
    Err(io::Error::other(error.trim().to_string()))
}

pub fn open_startup_settings() -> Result<(), PlatformError> {
    // The setup screen has a switch.
    Err(PlatformError::Unsupported)
}

/// macOS shows the icon of the app bundle.
pub fn set_window_icon(_window: isize) {}

fn path_of(url: &NSURL) -> Option<String> {
    url.path().map(|path| path.to_string())
}
