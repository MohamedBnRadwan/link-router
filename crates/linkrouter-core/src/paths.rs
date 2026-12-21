//! Where LinkRouter keeps its files. Everything stays on this computer.

use std::path::PathBuf;

/// Folder for LinkRouter's local data, such as
/// `%LOCALAPPDATA%\LinkRouter` on Windows.
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("LinkRouter"))
}

/// The local link history file.
pub fn history_file() -> Option<PathBuf> {
    data_dir().map(|d| d.join("history.jsonl"))
}
