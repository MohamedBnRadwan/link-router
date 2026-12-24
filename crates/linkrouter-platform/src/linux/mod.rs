//! Linux implementation, built on the files and tools that Linux desktops
//! share, such as `.desktop` files, `mimeapps.list` and `xdg-mime`.

mod apps;
mod browsers;
mod register;
mod source;

pub use crate::curl::https_get;
pub use apps::app_icon_data_url;
pub use browsers::discover_browsers;
pub use register::{
    autostart_enabled, open_default_apps_settings, open_web_page, register, registration_status,
    set_autostart, unregister,
};
pub use source::detect_source_app;

use crate::PlatformError;

pub fn package_family_name() -> Option<&'static str> {
    None
}

pub fn launch(exe: &str, args: &[String]) -> std::io::Result<()> {
    std::process::Command::new(exe).args(args).spawn().map(drop)
}

pub fn open_startup_settings() -> Result<(), PlatformError> {
    // Each desktop has its own page for this; the setup screen has a switch.
    Err(PlatformError::Unsupported)
}

/// The desktop shows the icon of the installed app.
pub fn set_window_icon(_window: isize) {}
