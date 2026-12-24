//! Platform-independent logic for LinkRouter.
//!
//! Everything in this crate is pure Rust with no OS calls beyond reading and
//! writing files, so it builds and is tested on every platform. The
//! OS-specific parts (browser discovery, registering as a browser, finding
//! the app that opened a link) live in `linkrouter-platform`.

pub mod browser;
pub mod cmdline;
pub mod desktop_entry;
pub mod history;
pub mod icon;
pub mod link;
pub mod paths;
pub mod profiles;
pub mod rules;
pub mod safety;
pub mod source;
pub mod terms;
pub mod update;

pub use browser::{BrowserFamily, BrowserTarget};
pub use history::{BlockedBy, CancelReason, Decision, HistoryEntry, HistoryStore};
pub use link::{Link, LinkError};
pub use rules::{RuleStore, Rules};
pub use safety::LinkCheck;
pub use source::SourceApp;
pub use terms::TermsStore;
