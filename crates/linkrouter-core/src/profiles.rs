//! Reading browser profile lists from the browsers' own files.
//!
//! These parsers take file contents rather than paths so they can be tested
//! without real browsers installed.

use serde_json::Value;

/// A browser profile: the key the browser needs on its command line, and the
/// name the person gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub key: String,
    pub name: String,
    /// File name of the account picture inside the profile folder.
    pub picture: Option<String>,
}

/// Reads profiles from a Chromium `Local State` file.
///
/// The key is the profile folder (`Default`, `Profile 1`, ...) and the name
/// is the one shown in the browser's profile menu. When two profiles have the
/// same name, their account email is added to tell them apart. Profiles are sorted by
/// folder so the order is stable.
pub fn parse_chromium_local_state(json: &str) -> Vec<Profile> {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(cache) = root
        .pointer("/profile/info_cache")
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let mut profiles: Vec<Profile> = cache
        .iter()
        .filter(|(key, _)| !key.starts_with("System") && !key.starts_with("Guest"))
        .map(|(key, info)| {
            let name = info
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.trim().is_empty())
                .unwrap_or(key)
                .to_string();
            let picture = info
                .get("gaia_picture_file_name")
                .and_then(Value::as_str)
                .filter(|file| !file.is_empty() && !file.contains(['/', '\\', ':']))
                .map(str::to_string);
            Profile {
                key: key.clone(),
                name,
                picture,
            }
        })
        .collect();
    profiles.sort_by_key(|p| profile_sort_key(&p.key));
    add_detail_to_shared_names(&mut profiles, |key| {
        cache
            .get(key)?
            .get("user_name")?
            .as_str()
            .map(str::to_string)
    });
    // Still the same, such as two profiles without an account.
    add_detail_to_shared_names(&mut profiles, |key| Some(key.to_string()));
    profiles
}

/// Turns `Name` into `Name, <detail>` for every name used more than once.
fn add_detail_to_shared_names(profiles: &mut [Profile], detail: impl Fn(&str) -> Option<String>) {
    let names: Vec<String> = profiles.iter().map(|p| p.name.clone()).collect();
    for profile in profiles {
        if names.iter().filter(|n| **n == profile.name).count() < 2 {
            continue;
        }
        if let Some(detail) = detail(&profile.key).filter(|d| !d.is_empty()) {
            profile.name = format!("{}, {detail}", profile.name);
        }
    }
}

fn profile_sort_key(key: &str) -> (u8, u32, String) {
    if key == "Default" {
        return (0, 0, String::new());
    }
    match key.strip_prefix("Profile ").and_then(|n| n.parse().ok()) {
        Some(n) => (1, n, String::new()),
        None => (2, 0, key.to_string()),
    }
}

/// Reads profile names from a Firefox `profiles.ini` file.
///
/// Firefox selects a profile by name with `-P <name>`, so the key and the
/// name are the same.
pub fn parse_firefox_profiles_ini(ini: &str) -> Vec<Profile> {
    let mut profiles = Vec::new();
    let mut in_profile = false;
    for line in ini.lines().map(str::trim) {
        if line.starts_with('[') {
            in_profile = line.starts_with("[Profile");
            continue;
        }
        if !in_profile {
            continue;
        }
        if let Some(name) = line.strip_prefix("Name=") {
            let name = name.trim();
            if !name.is_empty() {
                profiles.push(Profile {
                    key: name.to_string(),
                    name: name.to_string(),
                    picture: None,
                });
            }
        }
    }
    profiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chromium_local_state() {
        let json = r#"{
            "profile": { "info_cache": {
                "Profile 10": { "name": "Side" },
                "Profile 2": { "name": "Work" },
                "Default": { "name": "Person 1" },
                "Guest Profile": { "name": "Guest" },
                "Profile 3": { "name": "" }
            }}
        }"#;
        let profiles = parse_chromium_local_state(json);
        let keys: Vec<_> = profiles
            .iter()
            .map(|p| (p.key.as_str(), p.name.as_str()))
            .collect();
        assert_eq!(
            keys,
            vec![
                ("Default", "Person 1"),
                ("Profile 2", "Work"),
                ("Profile 3", "Profile 3"),
                ("Profile 10", "Side"),
            ]
        );
    }

    #[test]
    fn chromium_profiles_with_the_same_name() {
        let json = r#"{
            "profile": { "info_cache": {
                "Default": { "name": "Sam", "user_name": "sam@work.example" },
                "Profile 1": { "name": "Sam", "user_name": "sam@home.example" },
                "Profile 2": { "name": "Guest", "user_name": "" },
                "Profile 3": { "name": "Guest" },
                "Profile 4": { "name": "Side", "user_name": "side@home.example" }
            }}
        }"#;
        let names: Vec<_> = parse_chromium_local_state(json)
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(
            names,
            vec![
                "Sam, sam@work.example",
                "Sam, sam@home.example",
                "Guest, Profile 2",
                "Guest, Profile 3",
                "Side",
            ]
        );
    }

    #[test]
    fn chromium_profile_pictures() {
        let json = r#"{
            "profile": { "info_cache": {
                "Default": { "gaia_picture_file_name": "Google Profile Picture.png" },
                "Profile 1": { "gaia_picture_file_name": "" },
                "Profile 2": { "gaia_picture_file_name": "../../secret.png" },
                "Profile 3": {}
            }}
        }"#;
        let pictures: Vec<_> = parse_chromium_local_state(json)
            .into_iter()
            .map(|p| p.picture)
            .collect();
        let first = Some("Google Profile Picture.png".to_string());
        assert_eq!(pictures, vec![first, None, None, None]);
    }

    #[test]
    fn chromium_bad_input() {
        assert!(parse_chromium_local_state("not json").is_empty());
        assert!(parse_chromium_local_state("{}").is_empty());
    }

    #[test]
    fn firefox_profiles_ini() {
        let ini = "[Install308046B0AF4A39CB]\nDefault=Profiles/abc.default-release\n\n\
                   [Profile1]\nName=default\nIsRelative=1\nPath=Profiles/x.default\n\n\
                   [Profile0]\nName=default-release\nIsRelative=1\nPath=Profiles/abc.default-release\nDefault=1\n\n\
                   [General]\nStartWithLastProfile=1\nVersion=2\n";
        let names: Vec<_> = parse_firefox_profiles_ini(ini)
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, vec!["default", "default-release"]);
    }
}

/// Where a Chromium browser keeps its profiles, relative to the local app
/// data folder (`%LOCALAPPDATA%` on Windows), based on its executable path.
pub fn chromium_user_data_subdir(exe_path: &str) -> Option<&'static str> {
    let p = exe_path.to_ascii_lowercase().replace('/', "\\");
    let file = p.rsplit('\\').next().unwrap_or(&p);
    let dir = match file {
        "chrome.exe" if p.contains("chrome sxs") => r"Google\Chrome SxS\User Data",
        "chrome.exe" if p.contains("chrome beta") => r"Google\Chrome Beta\User Data",
        "chrome.exe" if p.contains("chrome dev") => r"Google\Chrome Dev\User Data",
        "chrome.exe" if p.contains("chromium") => r"Chromium\User Data",
        "chrome.exe" => r"Google\Chrome\User Data",
        "msedge.exe" if p.contains("edge sxs") => r"Microsoft\Edge SxS\User Data",
        "msedge.exe" if p.contains("edge beta") => r"Microsoft\Edge Beta\User Data",
        "msedge.exe" if p.contains("edge dev") => r"Microsoft\Edge Dev\User Data",
        "msedge.exe" => r"Microsoft\Edge\User Data",
        "brave.exe" if p.contains("brave-browser-beta") => {
            r"BraveSoftware\Brave-Browser-Beta\User Data"
        }
        "brave.exe" if p.contains("brave-browser-nightly") => {
            r"BraveSoftware\Brave-Browser-Nightly\User Data"
        }
        "brave.exe" => r"BraveSoftware\Brave-Browser\User Data",
        "vivaldi.exe" => r"Vivaldi\User Data",
        _ => return None,
    };
    Some(dir)
}

/// Where a Firefox-based browser keeps `profiles.ini`, relative to the
/// roaming app data folder (`%APPDATA%` on Windows).
pub fn firefox_profiles_ini_subpath(exe_path: &str) -> Option<&'static str> {
    let p = exe_path.to_ascii_lowercase().replace('/', "\\");
    let file = p.rsplit('\\').next().unwrap_or(&p);
    match file {
        "firefox.exe" => Some(r"Mozilla\Firefox\profiles.ini"),
        "librewolf.exe" => Some(r"librewolf\profiles.ini"),
        "waterfox.exe" => Some(r"Waterfox\profiles.ini"),
        "floorp.exe" => Some(r"Floorp\profiles.ini"),
        _ => None,
    }
}

#[cfg(test)]
mod location_tests {
    use super::*;

    #[test]
    fn chromium_locations() {
        assert_eq!(
            chromium_user_data_subdir(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
            Some(r"Google\Chrome\User Data")
        );
        assert_eq!(
            chromium_user_data_subdir(
                r"C:\Program Files (x86)\Microsoft\Edge Beta\Application\msedge.exe"
            ),
            Some(r"Microsoft\Edge Beta\User Data")
        );
        assert_eq!(chromium_user_data_subdir(r"C:\x\opera.exe"), None);
    }

    #[test]
    fn firefox_locations() {
        assert_eq!(
            firefox_profiles_ini_subpath(r"C:\Program Files\Mozilla Firefox\firefox.exe"),
            Some(r"Mozilla\Firefox\profiles.ini")
        );
        assert_eq!(firefox_profiles_ini_subpath(r"C:\x\chrome.exe"), None);
    }
}
