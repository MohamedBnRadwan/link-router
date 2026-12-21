//! Platform-independent logic for LinkRouter.
//!
//! Everything in this crate is pure Rust with no OS calls beyond reading and
//! writing files, so it builds and is tested on every platform. The
//! OS-specific parts (browser discovery, registering as a browser, finding
//! the app that opened a link) live in `linkrouter-platform`.

pub mod browser;
pub mod history;
pub mod icon;
pub mod link;
pub mod paths;
pub mod profiles;
pub mod source;

pub use browser::{BrowserFamily, BrowserTarget};
pub use history::{CancelReason, Decision, HistoryEntry, HistoryStore};
pub use link::{Link, LinkError};
pub use source::SourceApp;
