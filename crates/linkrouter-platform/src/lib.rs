//! OS integration for LinkRouter.
//!
//! Windows, Linux and macOS each have their own implementation. On other
//! systems these functions return empty results or
//! [`PlatformError::Unsupported`] so the rest of the app still builds.

use linkrouter_core::{BrowserTarget, SourceApp};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as imp;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as imp;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod curl;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod unsupported;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
use unsupported as imp;

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("this is not supported on this operating system yet")]
    Unsupported,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

/// Whether LinkRouter is registered as a browser, and whether it is the
/// default for web links.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RegistrationStatus {
    pub registered: bool,
    pub is_default: bool,
    /// The system registers and removes LinkRouter together with its package
    /// or app, so there is nothing for the person to do.
    pub by_system: bool,
}

/// Lists installed browsers, with one entry per profile for browsers that
/// have more than one profile. LinkRouter itself is never included.
pub fn discover_browsers() -> Vec<BrowserTarget> {
    imp::discover_browsers()
}

/// Finds the app that asked the OS to open the current link.
///
/// Call this as early as possible after start-up: the app that opened the
/// link may exit soon after. On macOS, call it while handling the event that
/// brought the link.
pub fn detect_source_app() -> Option<SourceApp> {
    imp::detect_source_app()
}

/// The icon of an app, as an image `data:` URL the picker can show. Takes a
/// [`BrowserTarget::icon_source`] or a [`SourceApp::exe_path`].
pub fn app_icon_data_url(path: &str) -> Option<String> {
    imp::app_icon_data_url(path)
}

/// Gives a window, by its OS handle, LinkRouter's large icon.
pub fn set_window_icon(window: isize) {
    imp::set_window_icon(window);
}

/// The package family name when LinkRouter runs from an MSIX package (the
/// Microsoft Store version), otherwise `None`.
pub fn package_family_name() -> Option<&'static str> {
    imp::package_family_name()
}

/// Starts a browser. LinkRouter does not wait for it.
pub fn launch(exe: &str, args: &[String]) -> std::io::Result<()> {
    imp::launch(exe, args)
}

/// Registers LinkRouter as a browser for the current user. No admin rights
/// are needed. Does nothing when the system registers it, see
/// [`RegistrationStatus::by_system`]. The person still has to choose it as the default browser in
/// the OS settings.
pub fn register(exe_path: &str) -> Result<(), PlatformError> {
    imp::register(exe_path)
}

/// Removes everything [`register`] added. Fails when the system registered
/// it, which then removes it when it is uninstalled.
pub fn unregister() -> Result<(), PlatformError> {
    imp::unregister()
}

pub fn registration_status() -> RegistrationStatus {
    imp::registration_status()
}

/// Opens the OS page where the person picks their default browser. On Linux
/// and macOS an app may ask to be the default, so this does that instead.
pub fn open_default_apps_settings() -> Result<(), PlatformError> {
    imp::open_default_apps_settings()
}

/// Opens the OS page that lists the apps that start with Windows. Only for
/// Windows.
pub fn open_startup_settings() -> Result<(), PlatformError> {
    imp::open_startup_settings()
}

/// Whether LinkRouter starts when the person signs in. Only for the unpackaged version.
pub fn autostart_enabled() -> bool {
    imp::autostart_enabled()
}

/// Turns starting at sign-in on or off. Only for the unpackaged version.
pub fn set_autostart(exe_path: &str, enabled: bool) -> Result<(), PlatformError> {
    imp::set_autostart(exe_path, enabled)
}

/// Opens a web page in the default browser.
pub fn open_web_page(url: &str) -> Result<(), PlatformError> {
    imp::open_web_page(url)
}

/// Downloads `https://<host><path>` as text. This is LinkRouter's only network
/// access, and only for the update check that the person starts.
pub fn https_get(host: &str, path: &str) -> Result<String, PlatformError> {
    imp::https_get(host, path)
}

/// Starts another copy of LinkRouter through macOS. Unlike a new process, it
/// can take the keyboard focus.
#[cfg(target_os = "macos")]
pub fn start_another(args: &[String]) -> std::io::Result<()> {
    imp::start_another(args)
}
