//! Choices that skip the picker: sites, pages and links that always open in the
//! same browser, and sites and apps whose links never open.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::history::BlockedBy;
use crate::link::Link;
use crate::safety;
use crate::source::SourceApp;

/// How much an "always open" rule covers, from the most to the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleScope {
    /// Every link to a site and its subdomains.
    Site,
    /// One page, with any parameters.
    Page,
    /// Exactly one link.
    Link,
}

impl RuleScope {
    /// What a rule for this link is saved under. `None` for a local file, which
    /// has no site.
    pub fn key(self, link: &Link) -> Option<String> {
        let site = safety::check(link).site;
        if site.is_empty() {
            return None;
        }
        Some(match self {
            Self::Site => site,
            Self::Page => link.page(),
            Self::Link => link.as_str().to_string(),
        })
    }
}

/// Everything in the rules file. A site is a name such as `github.com`, which
/// covers its subdomains. It is in `sites` or in `blocked_sites`, never both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// Site to browser id.
    pub sites: BTreeMap<String, String>,
    /// Page, such as `github.com/login`, to browser id.
    pub pages: BTreeMap<String, String>,
    /// Full link to browser id.
    pub links: BTreeMap<String, String>,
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

    /// Ids of the browsers chosen for this link. The rule that covers the least
    /// comes first.
    pub fn browsers_for(&self, link: &Link, site: &str) -> impl Iterator<Item = &String> {
        let chosen = [
            self.links.get(link.as_str()),
            self.pages.get(&link.page()),
            self.sites.get(site),
        ];
        chosen.into_iter().flatten()
    }

    fn chosen_mut(&mut self, scope: RuleScope) -> &mut BTreeMap<String, String> {
        match scope {
            RuleScope::Site => &mut self.sites,
            RuleScope::Page => &mut self.pages,
            RuleScope::Link => &mut self.links,
        }
    }
}

/// The site of an address a person typed, with or without `https://`.
pub fn site_of(address: &str) -> Option<String> {
    RuleScope::Site.key(&typed_link(address)?)
}

fn typed_link(address: &str) -> Option<Link> {
    let address = address.trim();
    Link::parse(address)
        .or_else(|_| Link::parse(&format!("https://{address}")))
        .ok()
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

    /// Always opens a site, page or link in this browser. Unblocks the site.
    pub fn remember(&self, scope: RuleScope, key: &str, browser_id: &str) -> io::Result<()> {
        self.update(|rules| {
            if let Some(site) = site_of(key) {
                rules.blocked_sites.remove(&site);
            }
            let chosen = rules.chosen_mut(scope);
            chosen.insert(key.to_string(), browser_id.to_string());
        })
    }

    /// Makes a rule cover more: a link becomes its page or site, and a page
    /// becomes its site.
    pub fn widen(&self, from: RuleScope, key: &str, to: RuleScope) -> io::Result<()> {
        let wider = typed_link(key)
            .filter(|_| to < from)
            .and_then(|link| to.key(&link))
            .ok_or_else(|| io::Error::other("this rule can't cover more"))?;
        self.update(|rules| {
            if let Some(browser_id) = rules.chosen_mut(from).remove(key) {
                rules.chosen_mut(to).insert(wider, browser_id);
            }
        })
    }

    /// Never opens a site. Forgets the browsers chosen for it and its pages.
    pub fn block_site(&self, site: &str) -> io::Result<()> {
        self.update(|rules| {
            for scope in [RuleScope::Site, RuleScope::Page, RuleScope::Link] {
                let chosen = rules.chosen_mut(scope);
                chosen.retain(|key, _| site_of(key).as_deref() != Some(site));
            }
            rules.blocked_sites.insert(site.to_string());
        })
    }

    /// Goes back to asking about a site, page or link. Also unblocks a site.
    pub fn forget(&self, scope: RuleScope, key: &str) -> io::Result<()> {
        self.update(|rules| {
            rules.chosen_mut(scope).remove(key);
            if scope == RuleScope::Site {
                rules.blocked_sites.remove(key);
            }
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
    use super::RuleScope::{Page, Site};
    use super::*;

    #[test]
    fn remembers_changes_and_forgets_sites() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(&dir.path().join("LinkRouter"));
        assert_eq!(store.load(), Rules::default());

        store.remember(Site, "a.com", "firefox").unwrap();
        let work = "chrome:Profile 1";
        store.remember(Site, "a.com", work).unwrap();
        store.remember(Site, "b.com", "firefox").unwrap();
        let rules = store.load();
        assert_eq!(rules.sites.len(), 2);
        assert_eq!(rules.sites["a.com"], work);

        store.forget(Site, "a.com").unwrap();
        assert!(!store.load().sites.contains_key("a.com"));
    }

    #[test]
    fn a_site_is_remembered_or_blocked_but_not_both() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(dir.path());
        store.remember(Site, "a.com", "firefox").unwrap();
        store.block_site("a.com").unwrap();
        let rules = store.load();
        assert!(rules.sites.is_empty());
        assert_eq!(rules.blocks("a.com", None), Some(BlockedBy::Site));
        assert_eq!(rules.blocks("b.com", None), None);

        store.remember(Site, "a.com", "firefox").unwrap();
        assert_eq!(store.load().blocks("a.com", None), None);
        store.block_site("a.com").unwrap();
        store.forget(Site, "a.com").unwrap();
        assert_eq!(store.load(), Rules::default());
    }

    /// The browsers chosen for a link, separated by spaces.
    fn chosen(store: &RuleStore, url: &str) -> String {
        let link = Link::parse(url).unwrap();
        let site = safety::check(&link).site;
        let rules = store.load();
        let ids: Vec<_> = rules.browsers_for(&link, &site).cloned().collect();
        ids.join(" ")
    }

    #[test]
    fn the_rule_that_covers_the_least_comes_first() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(dir.path());
        let link = Link::parse("https://www.a.com/doc?id=1").unwrap();
        for (scope, key, browser_id) in [
            (Site, "a.com", "for-site"),
            (Page, "a.com/doc", "for-page"),
            (RuleScope::Link, link.as_str(), "for-link"),
        ] {
            assert_eq!(scope.key(&link).as_deref(), Some(key));
            store.remember(scope, key, browser_id).unwrap();
        }
        for (url, ids) in [
            ("https://www.a.com/doc?id=1", "for-link for-page for-site"),
            ("https://a.com/doc?id=2", "for-page for-site"),
            ("https://a.com/doc/more", "for-site"),
            ("https://b.com/doc", ""),
        ] {
            assert_eq!(chosen(&store, url), ids, "{url}");
        }

        store.forget(Page, "a.com/doc").unwrap();
        assert_eq!(chosen(&store, "https://a.com/doc"), "for-site");
        store.block_site("a.com").unwrap();
        assert_eq!(chosen(&store, link.as_str()), "");
    }

    #[test]
    fn a_rule_can_only_be_widened() {
        let dir = tempfile::tempdir().unwrap();
        let store = RuleStore::new(dir.path());
        let link = "https://docs.a.com/x?id=1";
        store.remember(RuleScope::Link, link, "firefox").unwrap();

        store.widen(RuleScope::Link, link, Page).unwrap();
        let rules = store.load();
        assert!(rules.links.is_empty());
        assert_eq!(rules.pages["docs.a.com/x"], "firefox");
        assert!(store.widen(Page, "docs.a.com/x", Page).is_err());

        store.widen(Page, "docs.a.com/x", Site).unwrap();
        let rules = store.load();
        assert!(rules.pages.is_empty());
        assert_eq!(rules.sites["a.com"], "firefox");
    }

    #[test]
    fn a_local_file_has_no_rules() {
        let link = Link::from_arg(r"C:\page.html").unwrap();
        assert_eq!(Page.key(&link), None);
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
        assert!(store.remember(Site, "a.com", "firefox").is_err());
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
