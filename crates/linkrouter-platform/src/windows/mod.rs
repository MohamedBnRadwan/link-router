//! Windows implementation.

mod browsers;
mod icon;
mod register;
mod source;
mod wide;

pub use browsers::discover_browsers;
pub use icon::app_icon_data_url;
pub use register::{open_default_apps_settings, register, registration_status, unregister};
pub use source::detect_source_app;
