//! Choices that skip the picker: sites that always open in the same browser,
//! and sites and apps whose links never open.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::history::BlockedBy;
use crate::link::Link;
use crate::safety;
use crate::source::SourceApp;

/// Everything in the rules file. A site is a name such as `github.com`, which
/// covers its subdomains. It is in `sites` or in `blocked_sites`, never both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// Site to browser id.
    pub sites: BTreeMap<String, String>,
    pub blocked_sites: BTreeSet<String>,
    /// Executable name in lowercase to the name shown for the app.
    pub blocked_apps: BTreeMap<String, String>,
}

impl Rules {
    /// Why a link to this site, opened by this app, must not open.
    pub fn blocks(&self, site: &str, source: Option<&SourceApp>) -> Option<BlockedBy> {
        if self.blocked_sites.contains(site) {
            return Some(BlockedBy::Site);
        }
        source
            .is_some_and(|app| self.blocked_apps.contains_key(&app.exe_name.to_lowercase()))
            .then_some(BlockedBy::App)
    }
}

/// The site of an address a person typed, with or without `https://`.
pub fn site_of(address: &str) -> Option<String> {
    let address = address.trim();
    let link = Link::parse(address)
        .or_else(|_| Link::parse(&format!("https://{address}")))
        .ok()?;
    Some(safety::check(&link).site).filter(|site| !site.is_empty())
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

    /// Every rule. A missing or damaged file counts as no rules, so the picker
    /// shows.
    pub fn load(&self) -> Rules {
        self.read().unwrap_or_default()
    }

    /// Always opens a site in this browser. Unblocks the site.
    pub fn remember(&self, site: &str, browser_id: &str) -> io::Result<()> {
        self.update(|rules| {
            rules.blocked_sites.remove(site);
            rules.sites.insert(site.to_string(), browser_id.to_string());
        })
    }

    /// Never opens a site. Forgets the browser chosen for it.
    pub fn block_site(&self, site: &str) -> io::Result<()> {
        self.update(|rules| {
            rules.sites.remove(site);
            rules.blocked_sites.insert(site.to_string());
        })
    }

    /// Goes back to asking about a site.
    pub fn forget_site(&self, site: &str) -> io::Result<()> {
        self.update(|rules| {
            rules.sites.remove(site);
            rules.blocked_sites.remove(site);
        })
    }

    pub fn block_app(&self, app: &SourceApp) -> io::Result<()> {
        self.update(|rules| {
            let exe_name = app.exe_name.to_lowercase();
            rules
                .blocked_apps
                .insert(exe_name, app.display_name.clone());
        })
    }

    pub fn unblock_app(&self, exe_name: &str) -> io::Result<()> {
        self.update(|rules| {
            rules.blocked_apps.remove(exe_name);
        })
    }

    fn update(&self, change: impl FnOnce(&mut Rules)) -> io::Result<()> {
        let mut rules = self.read()?;
        change(&mut rules);
        self.write(&rules)
    }

    fn read(&self) -> io::Result<Rules> {
        match fs::read_to_string(&self.path) {
            Ok(text) => serde_json::from_str(&text).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Rules::default()),
            Err(e) => Err(e),
        }
    }

    fn write(&self, rules: &Rules) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Write a new file and swap it in, so a crash can't leave half a file.
        let text = serde_json::to_string_pretty(rules).map_err(io::Error::other)?;
        let temp = self.path.with_extension("json.tmp");
        fs::write(&temp, text)?;
        fs::rename(&temp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_changes_and_forgets_sites() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(&dir.path().join("LinkRouter"));
        assert_eq!(store.load(), Rules::default());

        store.remember("a.com", "firefox").unwrap();
        store.remember("a.com", "chrome:Profile 1").unwrap();
        store.remember("b.com", "firefox").unwrap();
        let rules = store.load();
        assert_eq!(rules.sites.len(), 2);
        assert_eq!(rules.sites["a.com"], "chrome:Profile 1");

        store.forget_site("a.com").unwrap();
        assert!(!store.load().sites.contains_key("a.com"));
    }

    #[test]
    fn a_site_is_remembered_or_blocked_but_not_both() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(dir.path());
        store.remember("a.com", "firefox").unwrap();
        store.block_site("a.com").unwrap();
        let rules = store.load();
        assert!(rules.sites.is_empty());
        assert_eq!(rules.blocks("a.com", None), Some(BlockedBy::Site));
        assert_eq!(rules.blocks("b.com", None), None);

        store.remember("a.com", "firefox").unwrap();
        assert_eq!(store.load().blocks("a.com", None), None);
        store.block_site("a.com").unwrap();
        store.forget_site("a.com").unwrap();
        assert_eq!(store.load(), Rules::default());
    }

    #[test]
    fn blocks_an_app_whatever_the_case_of_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(dir.path());
        let teams = SourceApp::from_path(r"C:\Teams\MS-Teams.exe", Some("Teams".into()));
        let slack = SourceApp::from_path(r"C:\Slack\slack.exe", None);
        store.block_app(&teams).unwrap();

        let rules = store.load();
        assert_eq!(rules.blocked_apps["ms-teams.exe"], "Teams");
        assert_eq!(rules.blocks("a.com", Some(&teams)), Some(BlockedBy::App));
        assert_eq!(rules.blocks("a.com", Some(&slack)), None);

        store.unblock_app("ms-teams.exe").unwrap();
        assert_eq!(store.load().blocks("a.com", Some(&teams)), None);
    }

    #[test]
    fn reads_files_from_before_blocking() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(dir.path());
        let old = r#"{ "sites": { "a.com": "firefox" } }"#;
        fs::write(dir.path().join("rules.json"), old).unwrap();
        assert_eq!(store.load().sites["a.com"], "firefox");
        store.block_site("b.com").unwrap();
        assert_eq!(store.load().sites["a.com"], "firefox");
    }

    #[test]
    fn a_damaged_file_is_kept_and_means_no_rules() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(dir.path());
        fs::write(dir.path().join("rules.json"), "garbage").unwrap();
        assert_eq!(store.load(), Rules::default());
        assert!(store.remember("a.com", "firefox").is_err());
    }

    #[test]
    fn finds_the_site_of_a_typed_address() {
        for (address, site) in [
            (" www.Example.com ", Some("example.com")),
            ("https://news.example.co.uk/a?b=c", Some("example.co.uk")),
            ("", None),
            ("not a site", None),
        ] {
            assert_eq!(site_of(address).as_deref(), site, "{address}");
        }
    }
}
