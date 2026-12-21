//! Windows implementation.

mod autostart;
mod browsers;
mod http;
mod icon;
mod package;
mod register;
mod source;
mod wide;

pub use autostart::{autostart_enabled, set_autostart};
pub use browsers::discover_browsers;
pub use http::https_get;
pub use icon::{app_icon_data_url, set_window_icon};
pub use package::package_family_name;
pub use register::open_web_page;
pub use register::{
    open_default_apps_settings, open_startup_settings, register, registration_status, unregister,
};
pub use source::detect_source_app;

pub fn launch(exe: &str, args: &[String]) -> std::io::Result<()> {
    if package_family_name().is_some() {
        package::spawn_outside_package(exe, args)
    } else {
        std::process::Command::new(exe).args(args).spawn().map(drop)
    }
}
