//! Starting at sign-in, through a launch agent of the current user.

use std::path::PathBuf;
use std::{fs, io};

use crate::PlatformError;

const LABEL: &str = "io.github.mohamedbnradwan.linkrouter";

fn agent_file() -> Option<PathBuf> {
    dirs::home_dir().map(|home| {
        home.join("Library/LaunchAgents")
            .join(format!("{LABEL}.plist"))
    })
}

pub fn autostart_enabled() -> bool {
    agent_file().is_some_and(|path| path.is_file())
}

pub fn set_autostart(exe_path: &str, enabled: bool) -> Result<(), PlatformError> {
    let path = agent_file()
        .ok_or_else(|| PlatformError::Other("could not find your home folder".into()))?;
    if !enabled {
        return match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        };
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let exe = exe_path
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let agent = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
    <string>--background</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#
    );
    Ok(fs::write(path, agent)?)
}
