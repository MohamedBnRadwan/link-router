//! Where LinkRouter keeps its files. Everything stays on this computer.

use std::path::{Path, PathBuf};

/// Folder for LinkRouter's local data.
///
/// `package_family` is the package family name when LinkRouter runs from an
/// MSIX package (the Microsoft Store version). Windows gives each package its
/// own data folder and deletes it on uninstall:
/// `%LOCALAPPDATA%\Packages\<family name>\LocalState`. Otherwise the folder is
/// `%LOCALAPPDATA%\LinkRouter`, which is `~/.local/share/LinkRouter` on Linux
/// and `~/Library/Application Support/LinkRouter` on macOS.
pub fn data_dir(package_family: Option<&str>) -> Option<PathBuf> {
    dirs::data_local_dir().map(|local| data_dir_in(&local, package_family))
}

/// The local link history file.
pub fn history_file(package_family: Option<&str>) -> Option<PathBuf> {
    data_dir(package_family).map(|d| d.join("history.jsonl"))
}

fn data_dir_in(local: &Path, package_family: Option<&str>) -> PathBuf {
    match package_family {
        Some(family) => local.join("Packages").join(family).join("LocalState"),
        None => local.join("LinkRouter"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_and_unpackaged_folders() {
        let local = Path::new("local");
        assert_eq!(data_dir_in(local, None), local.join("LinkRouter"));
        assert_eq!(
            data_dir_in(local, Some("Me.LinkRouter_abc")),
            local
                .join("Packages")
                .join("Me.LinkRouter_abc")
                .join("LocalState")
        );
    }
}
