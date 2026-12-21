//! Remembers that the person accepted the terms of use.

use std::path::{Path, PathBuf};
use std::{fs, io};

/// Version of the terms in `src-tauri/terms.txt`. Raise it when they change,
/// so everyone is asked again.
pub const TERMS_VERSION: u32 = 2;

/// The file in the data folder that holds the last accepted version.
#[derive(Debug, Clone)]
pub struct TermsStore {
    path: PathBuf,
}

impl TermsStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("accepted-terms"),
        }
    }

    pub fn accepted(&self) -> bool {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
            .is_some_and(|version| version >= TERMS_VERSION)
    }

    pub fn accept(&self) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&self.path, TERMS_VERSION.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_acceptance_of_the_current_version() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("LinkRouter");
        let store = TermsStore::new(&data);
        assert!(!store.accepted());
        store.accept().unwrap();
        assert!(store.accepted());

        fs::write(data.join("accepted-terms"), "1").unwrap();
        assert!(!store.accepted());
        fs::write(data.join("accepted-terms"), "garbage").unwrap();
        assert!(!store.accepted());
    }
}
