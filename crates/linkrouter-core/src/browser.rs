//! Browsers and browser profiles that a link can be sent to.

use std::path::PathBuf;

use serde::Serialize;

use crate::link::Link;

/// The engine family of a browser, which decides how profiles are chosen on
/// the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserFamily {
    /// Chrome, Edge, Brave, Vivaldi and other Chromium-based browsers.
    Chromium,
    /// Firefox and Firefox-based browsers.
    Firefox,
    /// Anything else. Opened with the link as its only argument.
    Other,
}

/// One entry in the picker: a browser, optionally with a specific profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BrowserTarget {
    /// Stable id, such as `chrome` or `chrome:Profile 1`.
    pub id: String,
    /// Text shown in the picker, such as `Google Chrome (Work)`.
    pub name: String,
    /// Name of the browser without the profile, such as `Google Chrome`.
    pub browser_name: String,
    /// Profile name, if this entry opens a specific profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_name: Option<String>,
    pub family: BrowserFamily,
    /// What starts the browser: its executable, or the app bundle on macOS.
    pub exe: String,
    /// Arguments placed before the link, such as `--profile-directory=Default`.
    pub args: Vec<String>,
    /// Where the browser's icon comes from: the executable, or the `.desktop`
    /// file on Linux, where many browsers can share one executable.
    #[serde(skip)]
    pub icon_source: String,
    /// The profile's account picture, a PNG file, if the browser saved one.
    #[serde(skip)]
    pub picture: Option<PathBuf>,
}

impl BrowserTarget {
    /// A browser entry without a specific profile.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        family: BrowserFamily,
        exe: impl Into<String>,
    ) -> Self {
        let name = name.into();
        let exe = exe.into();
        Self {
            id: id.into(),
            browser_name: name.clone(),
            name,
            profile_name: None,
            family,
            icon_source: exe.clone(),
            exe,
            args: Vec::new(),
            picture: None,
        }
    }

    /// Returns a copy of this browser that opens the given profile.
    ///
    /// `profile_key` is the value the browser needs on its command line: the
    /// profile folder name for Chromium (`Profile 1`), or the profile name
    /// for Firefox. `profile_name` is what the person sees.
    pub fn with_profile(&self, profile_key: &str, profile_name: &str) -> Self {
        let mut args = self.args.clone();
        match self.family {
            BrowserFamily::Chromium => args.push(format!("--profile-directory={profile_key}")),
            BrowserFamily::Firefox => args.extend(["-P".to_string(), profile_key.to_string()]),
            BrowserFamily::Other => {}
        }
        Self {
            id: format!("{}:{}", self.id, profile_key),
            name: format!("{} ({})", self.browser_name, profile_name),
            browser_name: self.browser_name.clone(),
            profile_name: Some(profile_name.to_string()),
            family: self.family,
            exe: self.exe.clone(),
            args,
            icon_source: self.icon_source.clone(),
            picture: None,
        }
    }

    /// The full argument list for opening `link`.
    ///
    /// The link always comes last and is a validated http(s) URL, so it can
    /// never be read as a browser option.
    pub fn launch_args(&self, link: &Link) -> Vec<String> {
        let mut args = self.args.clone();
        if self.family == BrowserFamily::Firefox {
            args.push("-new-tab".to_string());
        }
        args.push(link.as_str().to_string());
        args
    }
}

/// Guesses the browser family from a registry key, app id or executable name.
pub fn family_from_name(name: &str) -> BrowserFamily {
    let n = name.to_ascii_lowercase();
    const CHROMIUM: &[&str] = &[
        "chrome", "msedge", "edge", "brave", "vivaldi", "chromium", "opera", "thorium", "arc",
    ];
    const FIREFOX: &[&str] = &[
        "firefox",
        "librewolf",
        "waterfox",
        "floorp",
        "zen",
        "mullvad",
    ];
    if FIREFOX.iter().any(|k| n.contains(k)) {
        BrowserFamily::Firefox
    } else if CHROMIUM.iter().any(|k| n.contains(k)) {
        BrowserFamily::Chromium
    } else {
        BrowserFamily::Other
    }
}

/// Makes a short, stable id from a browser name, such as `google-chrome`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link() -> Link {
        Link::parse("https://example.com/").unwrap()
    }

    #[test]
    fn chromium_profile_args() {
        let chrome = BrowserTarget::new(
            "google-chrome",
            "Google Chrome",
            BrowserFamily::Chromium,
            r"C:\chrome.exe",
        );
        let work = chrome.with_profile("Profile 1", "Work");
        assert_eq!(work.id, "google-chrome:Profile 1");
        assert_eq!(work.name, "Google Chrome (Work)");
        assert_eq!(
            work.launch_args(&link()),
            vec!["--profile-directory=Profile 1", "https://example.com/"]
        );
    }

    #[test]
    fn firefox_profile_args() {
        let ff = BrowserTarget::new(
            "firefox",
            "Firefox",
            BrowserFamily::Firefox,
            r"C:\firefox.exe",
        );
        assert_eq!(
            ff.launch_args(&link()),
            vec!["-new-tab", "https://example.com/"]
        );
        let p = ff.with_profile("personal", "personal");
        assert_eq!(
            p.launch_args(&link()),
            vec!["-P", "personal", "-new-tab", "https://example.com/"]
        );
    }

    #[test]
    fn profile_keeps_the_arguments_of_the_browser() {
        let mut flatpak = BrowserTarget::new(
            "brave",
            "Brave",
            BrowserFamily::Chromium,
            "/usr/bin/flatpak",
        );
        flatpak.args = vec!["run".into(), "com.brave.Browser".into()];
        assert_eq!(
            flatpak.with_profile("Default", "Me").launch_args(&link()),
            vec![
                "run",
                "com.brave.Browser",
                "--profile-directory=Default",
                "https://example.com/"
            ]
        );
    }

    #[test]
    fn detects_family() {
        assert_eq!(family_from_name("Microsoft Edge"), BrowserFamily::Chromium);
        assert_eq!(family_from_name("BRAVE.EXE"), BrowserFamily::Chromium);
        assert_eq!(
            family_from_name("Firefox-308046B0AF4A39CB"),
            BrowserFamily::Firefox
        );
        assert_eq!(family_from_name("Pale Moon"), BrowserFamily::Other);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Google Chrome"), "google-chrome");
        assert_eq!(slug("Firefox-308046B0AF4A39CB"), "firefox-308046b0af4a39cb");
        assert_eq!(slug("  Brave (Beta) "), "brave-beta");
    }
}

/// Extracts the executable path from a Windows `shell\open\command` value,
/// such as `"C:\Program Files\Mozilla Firefox\firefox.exe" -osint -url "%1"`.
pub fn exe_from_command(command: &str) -> Option<String> {
    let command = command.trim();
    let exe = if let Some(rest) = command.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        let lower = command.to_ascii_lowercase();
        match lower.find(".exe") {
            Some(end) => &command[..end + 4],
            None => command.split_whitespace().next()?,
        }
    };
    let exe = exe.trim();
    (!exe.is_empty()).then(|| exe.to_string())
}

#[cfg(test)]
mod command_tests {
    use super::exe_from_command;

    #[test]
    fn parses_quoted_and_unquoted_commands() {
        assert_eq!(
            exe_from_command(r#""C:\Program Files\Mozilla Firefox\firefox.exe" -osint -url "%1""#)
                .as_deref(),
            Some(r"C:\Program Files\Mozilla Firefox\firefox.exe")
        );
        assert_eq!(
            exe_from_command(
                r"C:\Program Files\Google\Chrome\Application\chrome.exe --single-argument %1"
            )
            .as_deref(),
            Some(r"C:\Program Files\Google\Chrome\Application\chrome.exe")
        );
        assert_eq!(exe_from_command("  ").as_deref(), None);
    }
}
