use std::path::Path;

use tauri_build::{Attributes, WindowsAttributes};

fn main() {
    // Tauri stores the icon as resource 32512. Windows uses that number for its
    // own generic app icon, so store it as resource 1 too, like other apps do.
    // Windows takes the lowest number as the icon of the file.
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/icon.ico");
    let icon = icon.display().to_string().replace('\\', "/");
    let windows = WindowsAttributes::new().append_rc_content(format!("1 ICON \"{icon}\""));
    tauri_build::try_build(Attributes::new().windows_attributes(windows))
        .expect("could not run Tauri's build step");
}
