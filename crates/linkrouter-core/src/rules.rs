//! Sites that always open in the same browser, without the picker.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
struct RulesFile {
    /// Site (such as `github.com`, which covers its subdomains) to browser id.
    #[serde(default)]
    sites: BTreeMap<String, String>,
}

/// The rules file in the data folder.
#[derive(Debug, Clone)]
pub struct RuleStore {
    path: PathBuf,
}

impl RuleStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("rules.json"),
        }
    }

    /// Every remembered site with its browser id. A missing or damaged file
    /// counts as no rules, so the picker shows.
    pub fn all(&self) -> BTreeMap<String, String> {
        self.read().map(|file| file.sites).unwrap_or_default()
    }

    /// The browser id remembered for a site.
    pub fn browser_for(&self, site: &str) -> Option<String> {
        self.all().remove(site)
    }

    pub fn remember(&self, site: &str, browser_id: &str) -> io::Result<()> {
        let mut file = self.read()?;
        file.sites.insert(site.to_string(), browser_id.to_string());
        self.write(&file)
    }

    pub fn forget(&self, site: &str) -> io::Result<()> {
        let mut file = self.read()?;
        file.sites.remove(site);
        self.write(&file)
    }

    fn read(&self) -> io::Result<RulesFile> {
        match fs::read_to_string(&self.path) {
            Ok(text) => serde_json::from_str(&text).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(RulesFile::default()),
            Err(e) => Err(e),
        }
    }

    fn write(&self, file: &RulesFile) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Write a new file and swap it in, so a crash can't leave half a file.
        let text = serde_json::to_string_pretty(file).map_err(io::Error::other)?;
        let temp = self.path.with_extension("json.tmp");
        fs::write(&temp, text)?;
        fs::rename(&temp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_forgets_sites() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(&dir.path().join("LinkRouter"));
        assert_eq!(store.browser_for("a.com"), None);

        store.remember("a.com", "firefox").unwrap();
        store.remember("a.com", "chrome:Profile 1").unwrap();
        store.remember("b.com", "firefox").unwrap();
        assert_eq!(store.all().len(), 2);
        let saved = store.browser_for("a.com");
        assert_eq!(saved.as_deref(), Some("chrome:Profile 1"));

        store.forget("a.com").unwrap();
        assert_eq!(store.browser_for("a.com"), None);
        assert_eq!(store.all().len(), 1);
    }

    #[test]
    fn a_damaged_file_is_kept_and_means_no_rules() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(dir.path());
        fs::write(dir.path().join("rules.json"), "garbage").unwrap();
        assert!(store.all().is_empty());
        assert!(store.remember("a.com", "firefox").is_err());
    }
}
