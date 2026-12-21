//! The local link history.
//!
//! Every link LinkRouter handles is appended as one JSON line to a file on
//! this computer. Nothing is ever sent anywhere. Later steps build the
//! insights screen on top of this file.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::link::Link;
use crate::source::SourceApp;

/// Why a link was not opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CancelReason {
    /// "Cancel", Esc or the window's close button.
    DontOpen,
    /// "Changed my mind", a button in versions before 0.4.
    ChangedMind,
    /// "I didn't click this": an app opened the link on its own.
    DidNotClick,
    /// Esc or the window's close button in versions before 0.4.
    Dismissed,
}

impl CancelReason {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "dont_open" => Some(Self::DontOpen),
            "did_not_click" => Some(Self::DidNotClick),
            _ => None,
        }
    }
}

/// Which kind of rule kept a link from opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockedBy {
    Site,
    App,
}

/// What happened to a link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Decision {
    Opened {
        browser_id: String,
        browser_name: String,
        /// Opened by a remembered choice, without showing the picker.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        by_rule: bool,
    },
    Cancelled {
        reason: CancelReason,
    },
    /// Not opened because its site or app is blocked. The picker didn't show.
    Blocked {
        by: BlockedBy,
    },
}

/// One line of the history file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Seconds since the Unix epoch.
    pub timestamp: u64,
    pub url: String,
    pub domain: String,
    /// The app that opened the link, when it could be found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceApp>,
    pub decision: Decision,
}

impl HistoryEntry {
    pub fn now(link: &Link, source: Option<SourceApp>, decision: Decision) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        Self {
            timestamp,
            url: link.as_str().to_string(),
            domain: link.domain().to_string(),
            source,
            decision,
        }
    }
}

/// Append-only JSON Lines file holding the history.
#[derive(Debug, Clone)]
pub struct HistoryStore {
    path: PathBuf,
}

impl HistoryStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Adds one entry, creating the file and its folder if needed.
    pub fn append(&self, entry: &HistoryEntry) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut line = serde_json::to_string(entry).map_err(io::Error::other)?;
        line.push('\n');
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        // One write call per line keeps concurrent LinkRouter processes from
        // interleaving partial lines.
        file.write_all(line.as_bytes())
    }

    /// Reads every entry, oldest first. Lines that cannot be read (for
    /// example from a newer version) are skipped.
    pub fn read_all(&self) -> io::Result<Vec<HistoryEntry>> {
        let file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut entries = Vec::new();
        for line in BufReader::new(file).lines() {
            let line = line?;
            if let Ok(entry) = serde_json::from_str(&line) {
                entries.push(entry);
            }
        }
        Ok(entries)
    }

    /// The latest blocked links, newest first.
    pub fn blocked(&self, limit: usize) -> io::Result<Vec<HistoryEntry>> {
        let mut entries = self.read_all()?;
        entries.retain(|entry| matches!(entry.decision, Decision::Blocked { .. }));
        entries.reverse();
        entries.truncate(limit);
        Ok(entries)
    }

    /// Deletes the whole history.
    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_file(&self.path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(decision: Decision) -> HistoryEntry {
        let link = Link::parse("https://www.example.com/page").unwrap();
        let source = SourceApp::from_path(r"C:\Apps\slack.exe", Some("Slack".into()));
        HistoryEntry::now(&link, Some(source), decision)
    }

    #[test]
    fn round_trips_entries() {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::new(dir.path().join("nested").join("history.jsonl"));
        assert!(store.read_all().unwrap().is_empty());

        let opened = entry(Decision::Opened {
            browser_id: "firefox".into(),
            browser_name: "Firefox".into(),
            by_rule: false,
        });
        let cancelled = entry(Decision::Cancelled {
            reason: CancelReason::DidNotClick,
        });
        store.append(&opened).unwrap();
        store.append(&cancelled).unwrap();

        let all = store.read_all().unwrap();
        assert_eq!(all, vec![opened, cancelled]);
        assert_eq!(all[0].domain, "example.com");
    }

    #[test]
    fn file_format_is_readable_json_lines() {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::new(dir.path().join("h.jsonl"));
        store
            .append(&entry(Decision::Cancelled {
                reason: CancelReason::ChangedMind,
            }))
            .unwrap();
        let text = fs::read_to_string(store.path()).unwrap();
        assert!(text.ends_with('\n'));
        assert!(text.contains(r#""decision":{"action":"cancelled","reason":"changed_mind"}"#));
    }

    #[test]
    fn skips_bad_lines_and_clears() {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::new(dir.path().join("h.jsonl"));
        fs::write(store.path(), "garbage\n").unwrap();
        store
            .append(&entry(Decision::Cancelled {
                reason: CancelReason::Dismissed,
            }))
            .unwrap();
        assert_eq!(store.read_all().unwrap().len(), 1);
        store.clear().unwrap();
        store.clear().unwrap();
        assert!(store.read_all().unwrap().is_empty());
    }

    #[test]
    fn lists_the_latest_blocked_links_first() {
        let dir = tempfile::tempdir().unwrap();
        let store = HistoryStore::new(dir.path().join("h.jsonl"));
        let by_site = entry(Decision::Blocked {
            by: BlockedBy::Site,
        });
        let by_app = entry(Decision::Blocked { by: BlockedBy::App });
        let cancelled = entry(Decision::Cancelled {
            reason: CancelReason::DontOpen,
        });
        for entry in [&by_site, &by_app, &cancelled] {
            store.append(entry).unwrap();
        }
        assert_eq!(store.blocked(1).unwrap(), vec![by_app.clone()]);
        assert_eq!(store.blocked(9).unwrap(), vec![by_app, by_site]);
    }

    #[test]
    fn cancel_reason_keys() {
        assert_eq!(
            CancelReason::from_key("did_not_click"),
            Some(CancelReason::DidNotClick)
        );
        assert_eq!(CancelReason::from_key("nope"), None);
    }
}
