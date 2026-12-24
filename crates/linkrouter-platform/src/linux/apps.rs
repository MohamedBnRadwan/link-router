//! Installed apps, from their `.desktop` files, and their icons.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use linkrouter_core::desktop_entry::{file_name, DesktopEntry};
use linkrouter_core::icon::icon_file_data_url;

/// Where Flatpak and Snap put their apps. Some systems leave these out of
/// `XDG_DATA_DIRS`.
const EXTRA_DATA_DIRS: &[&str] = &["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop"];

/// Icon folders to try, best size for the picker first.
const ICON_SIZES: &[&str] = &[
    "64x64", "128x128", "96x96", "256x256", "512x512", "scalable", "48x48", "32x32",
];

pub struct App {
    /// File name of its `.desktop` file, such as `firefox.desktop`.
    pub id: String,
    pub path: PathBuf,
    pub entry: DesktopEntry,
}

/// Folders with shared app data. The person's own folder comes first and wins.
pub fn data_dirs() -> Vec<PathBuf> {
    let shared = std::env::var_os("XDG_DATA_DIRS")
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs: Vec<PathBuf> = Vec::new();
    let own = dirs::data_dir();
    let own_flatpaks = own.as_ref().map(|dir| dir.join("flatpak/exports/share"));
    let all = own
        .into_iter()
        .chain(own_flatpaks)
        .chain(std::env::split_paths(&shared))
        .chain(EXTRA_DATA_DIRS.iter().map(PathBuf::from));
    for dir in all {
        if dir.is_absolute() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// All installed apps. A `.desktop` file hides others with the same name in
/// later folders.
pub fn installed_apps() -> Vec<App> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for dir in data_dirs() {
        let Ok(files) = fs::read_dir(dir.join("applications")) else {
            continue;
        };
        for path in files.flatten().map(|file| file.path()) {
            if path.extension() != Some(OsStr::new("desktop")) {
                continue;
            }
            let id = path.file_name().unwrap_or_default().to_string_lossy();
            if !seen.insert(id.to_string()) {
                continue;
            }
            if let Some(entry) = read_entry(&path) {
                apps.push(App {
                    id: id.into_owned(),
                    path,
                    entry,
                });
            }
        }
    }
    // Folders list their files in any order.
    apps.sort_by(|a, b| a.id.cmp(&b.id));
    apps
}

pub fn read_entry(path: &Path) -> Option<DesktopEntry> {
    DesktopEntry::parse(&fs::read_to_string(path).ok()?)
}

/// The full path of a program, with links followed.
pub fn resolve_program(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return fs::canonicalize(program).ok();
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .find_map(|dir| fs::canonicalize(dir.join(program)).ok())
}

/// Finds the installed app that a running program belongs to.
pub fn app_of_program(exe_path: &str) -> Option<App> {
    let exe = Path::new(exe_path);
    let name = file_name(exe_path);
    let is_name = |text: &str| text.eq_ignore_ascii_case(name);
    let mut apps = installed_apps();
    // Entries for the person come before hidden ones for the same program.
    apps.sort_by_key(|app| app.entry.hidden);
    let found = apps
        .iter()
        .position(|app| resolve_program(app.entry.program()).is_some_and(|p| p == exe))
        // Many apps start through a script, so compare names too.
        .or_else(|| {
            apps.iter().position(|app| {
                is_name(file_name(app.entry.program()))
                    || is_name(app.id.trim_end_matches(".desktop"))
                    || app.entry.wm_class.as_deref().is_some_and(is_name)
            })
        })?;
    Some(apps.swap_remove(found))
}

/// The icon of an app, given its `.desktop` file or its executable.
pub fn app_icon_data_url(path: &str) -> Option<String> {
    let entry = if path.ends_with(".desktop") {
        read_entry(Path::new(path))?
    } else {
        app_of_program(path)?.entry
    };
    icon_file_data_url(&find_icon(&entry.icon?)?)
}

fn find_icon(icon: &str) -> Option<PathBuf> {
    if icon.starts_with('/') {
        return Some(PathBuf::from(icon)).filter(|path| path.is_file());
    }
    let files = [format!("{icon}.png"), format!("{icon}.svg")];
    let dirs = data_dirs();
    let themed = ICON_SIZES.iter().flat_map(|size| {
        dirs.iter()
            .map(move |dir| dir.join("icons/hicolor").join(size).join("apps"))
    });
    themed
        .chain(dirs.iter().map(|dir| dir.join("pixmaps")))
        .flat_map(|dir| files.each_ref().map(|file| dir.join(file)))
        .find(|path| path.is_file())
}
