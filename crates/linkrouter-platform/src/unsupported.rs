use linkrouter_core::{BrowserTarget, SourceApp};

use crate::{PlatformError, RegistrationStatus};

pub fn discover_browsers() -> Vec<BrowserTarget> {
    Vec::new()
}

pub fn detect_source_app() -> Option<SourceApp> {
    None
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

pub fn app_icon_data_url(_exe_path: &str) -> Option<String> {
    None
}
