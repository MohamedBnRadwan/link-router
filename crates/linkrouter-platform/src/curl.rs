//! A single HTTPS download through the system's `curl`, so it follows the
//! system's proxy and certificate settings.

use std::io::ErrorKind;
use std::process::{Command, Stdio};

use crate::PlatformError;

/// Far more than the answers we ask for.
const MAX_BYTES: &str = "1048576";

/// Downloads `https://<host><path>` as text. Sends nothing but the request and
/// the app's name.
pub fn https_get(host: &str, path: &str) -> Result<String, PlatformError> {
    let output = Command::new("curl")
        // Ignore the person's own curl settings.
        .arg("--disable")
        .args(["--silent", "--show-error", "--fail"])
        .args(["--proto", "=https"])
        .args(["--connect-timeout", "10", "--max-time", "20"])
        .args(["--max-filesize", MAX_BYTES])
        .args(["--user-agent", "LinkRouter"])
        .args(["--url", &format!("https://{host}{path}")])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => {
                PlatformError::Other("this needs curl, please install it".into())
            }
            _ => e.into(),
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    // Such as "curl: (6) Could not resolve host: example.com".
    let error = String::from_utf8_lossy(&output.stderr);
    let error = error.trim().trim_start_matches("curl: ");
    Err(PlatformError::Other(error.to_string()))
}
