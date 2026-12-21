//! OS integration for LinkRouter.
//!
//! Windows is the first supported platform. On other systems these
//! functions return empty results or [`PlatformError::Unsupported`] so the
//! rest of the app still builds; macOS and Linux support comes later.

use linkrouter_core::{BrowserTarget, SourceApp};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as imp;

#[cfg(not(windows))]
mod unsupported;
#[cfg(not(windows))]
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
}

/// Lists installed browsers, with one entry per profile for browsers that
/// have more than one profile. LinkRouter itself is never included.
pub fn discover_browsers() -> Vec<BrowserTarget> {
    imp::discover_browsers()
}

/// Finds the app that asked the OS to open the current link.
///
/// Call this as early as possible after start-up: the app that opened the
/// link may exit soon after.
pub fn detect_source_app() -> Option<SourceApp> {
    imp::detect_source_app()
}

/// The icon of an app, as a PNG `data:` URL the picker can show.
pub fn app_icon_data_url(exe_path: &str) -> Option<String> {
    imp::app_icon_data_url(exe_path)
}

/// Registers LinkRouter as a browser for the current user. No admin rights
/// are needed. The person still has to choose it as the default browser in
/// the OS settings.
pub fn register(exe_path: &str) -> Result<(), PlatformError> {
    imp::register(exe_path)
}

/// Removes everything [`register`] added.
pub fn unregister() -> Result<(), PlatformError> {
    imp::unregister()
}

pub fn registration_status() -> RegistrationStatus {
    imp::registration_status()
}

/// Opens the OS page where the person picks their default browser.
pub fn open_default_apps_settings() -> Result<(), PlatformError> {
    imp::open_default_apps_settings()
}
