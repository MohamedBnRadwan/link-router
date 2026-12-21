use linkrouter_core::{BrowserTarget, SourceApp};

use crate::{PlatformError, RegistrationStatus};

pub fn discover_browsers() -> Vec<BrowserTarget> {
    Vec::new()
}

pub fn detect_source_app() -> Option<SourceApp> {
    None
}

pub fn package_family_name() -> Option<&'static str> {
    None
}

pub fn launch(exe: &str, args: &[String]) -> std::io::Result<()> {
    std::process::Command::new(exe).args(args).spawn().map(drop)
}

pub fn register(_exe_path: &str) -> Result<(), PlatformError> {
    Err(PlatformError::Unsupported)
}

pub fn unregister() -> Result<(), PlatformError> {
    Err(PlatformError::Unsupported)
}

pub fn registration_status() -> RegistrationStatus {
    RegistrationStatus::default()
}

pub fn open_default_apps_settings() -> Result<(), PlatformError> {
    Err(PlatformError::Unsupported)
}

pub fn open_startup_settings() -> Result<(), PlatformError> {
    Err(PlatformError::Unsupported)
}

pub fn open_web_page(_url: &str) -> Result<(), PlatformError> {
    Err(PlatformError::Unsupported)
}

pub fn https_get(_host: &str, _path: &str) -> Result<String, PlatformError> {
    Err(PlatformError::Unsupported)
}

pub fn autostart_enabled() -> bool {
    false
}

pub fn set_autostart(_exe_path: &str, _enabled: bool) -> Result<(), PlatformError> {
    Err(PlatformError::Unsupported)
}

pub fn app_icon_data_url(_exe_path: &str) -> Option<String> {
    None
}

pub fn set_window_icon(_window: isize) {}
