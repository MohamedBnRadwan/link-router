//! Finds the app that opened a link.
//!
//! Like on Windows, the source app is normally our parent process, often with
//! helpers such as `xdg-open` in between. Some helpers, such as `gio open` on
//! GNOME, exit before we can look. Then what we inherited from the app may still
//! name it: a variable that Chromium and Electron apps set, or the group of
//! processes that systemd put the app in.
//!
//! Sandboxed apps (Flatpak and Snap) ask a desktop service to open links, and
//! that service doesn't say for whom, so their links have no source app.

use std::fs;

use linkrouter_core::desktop_entry::{app_ids_from_unit, file_name};
use linkrouter_core::SourceApp;

use super::apps::{app_of_program, installed_apps, App};
use super::register::DESKTOP_FILE;

/// Shells and launch helpers that stand between the real app and LinkRouter.
const HELPERS: &[&str] = &[
    "bash",
    "dash",
    "env",
    "exo-open",
    "fish",
    "gio",
    "gio-launch-desktop",
    "gvfs-open",
    "kde-open",
    "kde-open5",
    "kioclient",
    "kioclient5",
    "ksh",
    "nohup",
    "setsid",
    "sh",
    "xdg-open",
    "zsh",
];

/// Services that open links on behalf of the real app. The names of processes
/// can be cut off, so these are compared by how they start.
const BROKERS: &[&str] = &["dbus-", "init", "systemd", "xdg-desktop-por"];

/// Programs that run other apps, which are scripts.
const INTERPRETERS: &[&str] = &["gjs", "java", "node", "perl", "python", "ruby"];

/// How far up the process tree to look past helpers.
const MAX_DEPTH: usize = 10;

pub fn detect_source_app() -> Option<SourceApp> {
    parent_app()
        .or_else(app_from_environment)
        .or_else(app_from_own_group)
}

fn parent_app() -> Option<SourceApp> {
    let mut pid = std::process::id();
    for _ in 0..MAX_DEPTH {
        pid = parent_of(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)?;
        if pid <= 1 {
            return None;
        }
        let process = Process::read(pid)?;
        let name = process.name.as_str();
        if BROKERS.iter().any(|broker| name.starts_with(broker)) {
            return None;
        }
        if !HELPERS.contains(&name) {
            return Some(process.describe());
        }
    }
    None
}

/// Reads the parent's id from `/proc/<pid>/stat`, such as `42 (name) S 7 ...`.
/// The name may itself contain spaces and brackets.
fn parent_of(stat: &str) -> Option<u32> {
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_whitespace().nth(1)?.parse().ok()
}

struct Process {
    name: String,
    /// Not readable for processes of other users.
    exe: Option<String>,
}

impl Process {
    fn read(pid: u32) -> Option<Self> {
        let exe = fs::read_link(format!("/proc/{pid}/exe")).ok().map(|path| {
            let path = path.to_string_lossy();
            // Added when the app was updated while it runs.
            path.trim_end_matches(" (deleted)").to_string()
        });
        let name = match &exe {
            Some(path) => file_name(path).to_string(),
            None => fs::read_to_string(format!("/proc/{pid}/comm"))
                .ok()?
                .trim()
                .to_string(),
        };
        if INTERPRETERS.iter().any(|i| name.starts_with(i)) {
            let cmdline = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            if let Some(script) = script_of(&String::from_utf8_lossy(&cmdline)) {
                return Some(Self {
                    name: file_name(&script).to_string(),
                    exe: Some(script),
                });
            }
        }
        Some(Self { name, exe })
    }

    fn describe(self) -> SourceApp {
        let path = self.exe.as_deref().unwrap_or(&self.name);
        let app_name = app_of_program(path).map(|app| app.entry.name);
        SourceApp {
            exe_path: self.exe.clone(),
            ..SourceApp::from_path(path, app_name)
        }
    }
}

/// The script an interpreter runs, from its command line with a zero byte
/// after each argument.
fn script_of(cmdline: &str) -> Option<String> {
    cmdline
        .split('\0')
        .skip(1)
        .find(|arg| !arg.is_empty())
        // With options first, it isn't clear which argument is the script.
        .filter(|arg| !arg.starts_with('-'))
        .map(str::to_string)
}

/// Chromium and Electron apps, such as Slack, put the name of their `.desktop`
/// file in `CHROME_DESKTOP`, which the programs they start inherit.
fn app_from_environment() -> Option<SourceApp> {
    let id = std::env::var("CHROME_DESKTOP").ok()?;
    guessed_app(&[id.trim_end_matches(".desktop").to_string()])
}

fn app_from_own_group() -> Option<SourceApp> {
    let groups = fs::read_to_string("/proc/self/cgroup").ok()?;
    let unit = groups.lines().find_map(|line| {
        line.rsplit('/')
            .next()
            .filter(|unit| unit.starts_with("app-"))
    })?;
    guessed_app(&app_ids_from_unit(unit))
}

/// The installed app with one of these ids.
fn guessed_app(ids: &[String]) -> Option<SourceApp> {
    let is_app = |app: &App| {
        let id = app.id.trim_end_matches(".desktop");
        app.id != DESKTOP_FILE && ids.iter().any(|candidate| candidate == id)
    };
    let app = installed_apps().into_iter().find(is_app)?;
    let source = SourceApp::from_path(app.entry.program(), Some(app.entry.name.clone()));
    Some(SourceApp {
        guessed: true,
        ..source
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_parent_id() {
        assert_eq!(parent_of("42 (Web Content) S 7 42 42 0"), Some(7));
        assert_eq!(parent_of("42 (a) b) (c) S 1234 42"), Some(1234));
        assert_eq!(parent_of(""), None);
    }

    #[test]
    fn finds_the_script_of_an_interpreter() {
        assert_eq!(
            script_of("/usr/bin/python3\0/usr/bin/terminator\0--new\0").as_deref(),
            Some("/usr/bin/terminator")
        );
        assert_eq!(script_of("python3\0-m\0http.server\0"), None);
        assert_eq!(script_of("java\0"), None);
    }

    #[test]
    fn finds_its_own_parent() {
        // Whatever runs the tests is a process that can be read.
        let stat = fs::read_to_string("/proc/self/stat").unwrap();
        assert!(parent_of(&stat).is_some());
    }
}
