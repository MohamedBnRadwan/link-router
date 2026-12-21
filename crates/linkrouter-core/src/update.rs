//! Tells whether a newer LinkRouter has been released.
//!
//! This only compares versions. The request itself is made by
//! `linkrouter-platform`, and only when the person asks for it.

use serde::Deserialize;

/// Where GitHub describes the newest release.
pub const LATEST_RELEASE_HOST: &str = "api.github.com";
pub const LATEST_RELEASE_PATH: &str = "/repos/MohamedBnRadwan/link-router/releases/latest";

/// The page to download it from.
pub const DOWNLOAD_PAGE: &str = "https://github.com/MohamedBnRadwan/link-router/releases/latest";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

/// Reads the version, such as `0.3.0`, from GitHub's description of a release.
pub fn release_version(json: &str) -> Option<String> {
    let release: Release = serde_json::from_str(json).ok()?;
    let version = release.tag_name.trim_start_matches('v');
    parse(version).map(|_| version.to_string())
}

/// Whether `version` is newer than `current`.
pub fn is_newer(version: &str, current: &str) -> bool {
    match (parse(version), parse(current)) {
        (Some(version), Some(current)) => version > current,
        _ => false,
    }
}

/// Splits `1.2.3` into numbers.
fn parse(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|p| p.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_release_version() {
        let json = r#"{ "tag_name": "v0.3.0", "name": "LinkRouter v0.3.0" }"#;
        assert_eq!(release_version(json).as_deref(), Some("0.3.0"));
        assert_eq!(release_version(r#"{ "tag_name": "nightly" }"#), None);
        assert_eq!(release_version(r#"{ "message": "Not Found" }"#), None);
        assert_eq!(release_version("not json"), None);
    }

    #[test]
    fn compares_versions_as_numbers() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.3.0"));
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.0", "0.3.0"));
        assert!(!is_newer("0.4", "0.3.0"));
        assert!(!is_newer("0.4.0.1", "0.3.0"));
    }
}
