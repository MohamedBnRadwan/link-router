//! The program that asked the OS to open a link.

use serde::{Deserialize, Serialize};

/// Parts of the system that open links for many apps. Blocking one of them would
/// block links from all those apps.
const SHARED: &[&str] = &[
    "applicationframehost.exe",
    "explorer.exe",
    "runtimebroker.exe",
    "sihost.exe",
    "svchost.exe",
    // Linux desktops.
    "cinnamon",
    "gnome-shell",
    "plasmashell",
    // macOS.
    "Dock.app",
    "Finder.app",
];

/// The app that opened a link, such as Teams, Slack or Outlook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceApp {
    /// Executable file name, such as `ms-teams.exe`, or the name of the app
    /// bundle on macOS, such as `Slack.app`. Used for matching.
    pub exe_name: String,
    /// Friendly name from the executable's version info when available,
    /// otherwise the file name without its extension.
    pub display_name: String,
    /// Full path of the executable, when the OS lets us read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe_path: Option<String>,
    /// True when the app is a guess: the system did not say which app opened
    /// the link, so this is, for example, the app that was in front.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guessed: bool,
}

impl SourceApp {
    /// Builds a source app from an executable path, using the file stem as
    /// the display name when no better name is known.
    pub fn from_path(path: &str, description: Option<String>) -> Self {
        let exe_name = path.rsplit(['\\', '/']).next().unwrap_or(path).to_string();
        let stem = exe_name
            .rsplit_once('.')
            .map(|(s, _)| s.to_string())
            .unwrap_or_else(|| exe_name.clone());
        let display_name = description
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty())
            .unwrap_or(stem);
        Self {
            exe_name,
            display_name,
            exe_path: Some(path.to_string()),
            guessed: false,
        }
    }

    /// Whether blocking this app would block only this app.
    pub fn can_be_blocked(&self) -> bool {
        !SHARED
            .iter()
            .any(|exe| self.exe_name.eq_ignore_ascii_case(exe))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_description_when_present() {
        let app = SourceApp::from_path(
            r"C:\Program Files\Teams\ms-teams.exe",
            Some("Microsoft Teams".into()),
        );
        assert_eq!(app.exe_name, "ms-teams.exe");
        assert_eq!(app.display_name, "Microsoft Teams");
    }

    #[test]
    fn parts_of_windows_cannot_be_blocked() {
        let slack = SourceApp::from_path(r"C:\Tools\slack.exe", None);
        let explorer = SourceApp::from_path(r"C:\Windows\Explorer.EXE", None);
        assert!(slack.can_be_blocked());
        assert!(!explorer.can_be_blocked());
    }

    #[test]
    fn falls_back_to_file_stem() {
        let app = SourceApp::from_path(r"C:\Tools\slack.exe", Some("  ".into()));
        assert_eq!(app.display_name, "slack");
        let app = SourceApp::from_path("/usr/bin/thunderbird", None);
        assert_eq!(app.exe_name, "thunderbird");
        assert_eq!(app.display_name, "thunderbird");
    }
}
