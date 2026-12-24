//! Reading and writing the files Linux desktops use to describe apps
//! (`.desktop` files) and to store default apps (`mimeapps.list`).
//!
//! Like the profile parsers, these take file contents rather than paths.

/// The parts of a `.desktop` file that LinkRouter needs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DesktopEntry {
    pub name: String,
    /// The command split into words, without placeholders such as `%u`.
    pub command: Vec<String>,
    /// An icon name to look up, or a full path.
    pub icon: Option<String>,
    pub mime_types: Vec<String>,
    pub wm_class: Option<String>,
    /// Not meant to be offered to the person.
    pub hidden: bool,
}

impl DesktopEntry {
    /// Reads the main section of a `.desktop` file. Returns `None` when it
    /// doesn't describe an app that can be started.
    pub fn parse(text: &str) -> Option<Self> {
        let mut entry = Self::default();
        let mut is_app = false;
        let main = text
            .lines()
            .map(str::trim)
            .skip_while(|line| *line != "[Desktop Entry]")
            .skip(1)
            .take_while(|line| !line.starts_with('['));
        for line in main {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "Type" => is_app = value == "Application",
                "Name" => entry.name = unescape(value),
                "Exec" => entry.command = split_exec(&unescape(value)),
                "Icon" if !value.is_empty() => entry.icon = Some(unescape(value)),
                "MimeType" => {
                    entry.mime_types = value
                        .split(';')
                        .filter(|t| !t.is_empty())
                        .map(str::to_string)
                        .collect();
                }
                "StartupWMClass" => entry.wm_class = Some(unescape(value)),
                "NoDisplay" | "Hidden" if value == "true" => entry.hidden = true,
                _ => {}
            }
        }
        (is_app && !entry.name.is_empty() && !entry.command.is_empty()).then_some(entry)
    }

    pub fn handles(&self, mime_type: &str) -> bool {
        self.mime_types.iter().any(|t| t == mime_type)
    }

    /// The program that the command really starts, looking past
    /// `env NAME=value`.
    pub fn program(&self) -> &str {
        let mut words = self.command.iter().map(String::as_str);
        let first = words.next().unwrap_or_default();
        if file_name(first) != "env" {
            return first;
        }
        words
            .find(|word| !word.starts_with('-') && !word.contains('='))
            .unwrap_or(first)
    }

    /// The app's id when it is a Flatpak, such as `com.google.Chrome`.
    pub fn flatpak_id(&self) -> Option<&str> {
        if file_name(self.program()) != "flatpak" {
            return None;
        }
        self.command
            .iter()
            .skip_while(|word| *word != "run")
            .skip(1)
            .find(|word| !word.starts_with('-'))
            .map(String::as_str)
    }

    /// Whether the app is a Snap.
    pub fn is_snap(&self) -> bool {
        self.program().starts_with("/snap/") || self.program().starts_with("/var/lib/snapd/")
    }
}

/// The last part of a path.
pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Undoes the escapes that every text value in a `.desktop` file may have.
fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => out.extend(['\\', other]),
            None => out.push('\\'),
        }
    }
    out
}

/// Splits an `Exec` value into words and drops its placeholders, because
/// LinkRouter always puts the link last.
fn split_exec(exec: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            '\\' if quoted => word.get_or_insert_default().extend(chars.next()),
            ' ' | '\t' if !quoted => words.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    // `@@u %u @@` marks files that Flatpak should share with the app.
    words.retain(|w| !is_placeholder(w) && !matches!(w.as_str(), "@@" | "@@u"));
    words.iter().map(|w| w.replace("%%", "%")).collect()
}

fn is_placeholder(word: &str) -> bool {
    let mut chars = word.chars();
    matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some('%'), Some(c), None) if c.is_ascii_alphabetic()
    )
}

/// Writes a program path as an `Exec` value, with quotes only when it needs
/// them: outside the large desktops, `xdg-open` doesn't understand quotes.
pub fn quote_exec(path: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "/._-+".contains(c);
    if path.chars().all(is_plain) {
        return path.to_string();
    }
    let mut out = String::from("\"");
    for c in path.chars() {
        match c {
            // Once for the quotes, and once more for the text value.
            '\\' => out.push_str(r"\\\\"),
            '"' | '`' | '$' => out.extend(['\\', '\\', c]),
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The default app for a type in a `mimeapps.list` file, as the name of its
/// `.desktop` file.
pub fn default_app<'a>(mimeapps: &'a str, mime_type: &str) -> Option<&'a str> {
    mimeapps
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[Default Applications]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == mime_type)
        .and_then(|(_, apps)| apps.split(';').map(str::trim).find(|app| !app.is_empty()))
}

/// The app id in the name systemd gives an app's group of processes, such as
/// `app-gnome-org.mozilla.Thunderbird-4242.scope`. A launcher name may come
/// before the id and can't be told apart from it, so this returns every id it
/// could be, the longest first.
pub fn app_ids_from_unit(unit: &str) -> Vec<String> {
    let id = if let Some(service) = unit.strip_suffix(".service") {
        let service = service.strip_prefix("app-");
        service.map(|s| s.split_once('@').map_or(s, |(id, _)| id))
    } else {
        unit.strip_suffix(".scope")
            .and_then(|scope| scope.strip_prefix("app-"))
            .and_then(|scope| scope.rsplit_once('-'))
            .map(|(id, _)| id)
    };
    let Some(id) = id else {
        return Vec::new();
    };
    // A dash inside an id is written as `\x2d`, so a plain one separates.
    let without_launcher = id.split_once('-').map(|(_, rest)| rest);
    std::iter::once(id)
        .chain(without_launcher)
        .map(|id| id.replace(r"\x2d", "-"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREFOX: &str = "[Desktop Entry]\nVersion=1.0\nType=Application\n\
        Name=Firefox\nName[ar]=فايرفوكس\nExec=/usr/lib/firefox/firefox %u\n\
        Icon=firefox\nStartupWMClass=firefox\n\
        MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;\n\n\
        [Desktop Action new-window]\nName=New Window\nExec=firefox --new-window\n";

    #[test]
    fn reads_the_main_section() {
        let entry = DesktopEntry::parse(FIREFOX).unwrap();
        assert_eq!(entry.name, "Firefox");
        assert_eq!(entry.command, ["/usr/lib/firefox/firefox"]);
        assert_eq!(entry.icon.as_deref(), Some("firefox"));
        assert!(entry.handles("x-scheme-handler/https"));
        assert!(!entry.handles("x-scheme-handler/ftp"));
        assert!(!entry.hidden);
        assert_eq!(entry.flatpak_id(), None);
    }

    #[test]
    fn skips_what_is_not_an_app() {
        assert_eq!(DesktopEntry::parse(""), None);
        let link = "[Desktop Entry]\nType=Link\nName=Docs\nURL=https://example.com\n";
        assert_eq!(DesktopEntry::parse(link), None);
        let hidden = format!("{}\n", FIREFOX.replace("Version=1.0", "NoDisplay=true"));
        assert!(DesktopEntry::parse(&hidden).unwrap().hidden);
    }

    fn with_exec(exec: &str) -> DesktopEntry {
        let text = format!("[Desktop Entry]\nType=Application\nName=App\nExec={exec}\n");
        DesktopEntry::parse(&text).unwrap()
    }

    #[test]
    fn flatpak_and_snap_commands() {
        let flatpak = with_exec(
            "/usr/bin/flatpak run --branch=stable --command=/app/bin/chrome \
             --file-forwarding com.google.Chrome @@u %U @@",
        );
        assert_eq!(flatpak.flatpak_id(), Some("com.google.Chrome"));
        assert_eq!(flatpak.command.last().unwrap(), "com.google.Chrome");

        let snap = with_exec(
            "env BAMF_DESKTOP_FILE_HINT=/var/lib/snapd/desktop/applications/firefox_firefox.desktop \
             /snap/bin/firefox %u",
        );
        assert_eq!(snap.program(), "/snap/bin/firefox");
        assert!(snap.is_snap());
        assert_eq!(snap.command.len(), 3);
    }

    #[test]
    fn quotes_only_when_needed() {
        assert_eq!(
            quote_exec("/opt/link-router/app_1.0"),
            "/opt/link-router/app_1.0"
        );
        assert_eq!(quote_exec("/my apps/a"), "\"/my apps/a\"");
    }

    #[test]
    fn quoting_survives_a_round_trip() {
        for path in [
            "/usr/bin/linkrouter",
            "/home/me/My Apps/linkrouter",
            r#"/odd/$HOME`"\100%/app"#,
        ] {
            let entry = with_exec(&format!("{} %u", quote_exec(path)));
            assert_eq!(entry.command, [path]);
        }
    }

    #[test]
    fn reads_the_default_app() {
        let list = "[Added Associations]\nx-scheme-handler/https=other.desktop;\n\n\
            [Default Applications]\nx-scheme-handler/http=LinkRouter.desktop\n\
            x-scheme-handler/https=LinkRouter.desktop;firefox.desktop;\ntext/html=\n";
        let default = |mime| default_app(list, mime);
        assert_eq!(default("x-scheme-handler/http"), Some("LinkRouter.desktop"));
        assert_eq!(
            default("x-scheme-handler/https"),
            Some("LinkRouter.desktop")
        );
        assert_eq!(default("text/html"), None);
        assert_eq!(default("image/png"), None);
        assert_eq!(default_app("", "text/html"), None);
    }

    #[test]
    fn reads_app_ids_from_systemd_units() {
        assert_eq!(
            app_ids_from_unit("app-gnome-org.mozilla.Thunderbird-4242.scope"),
            ["gnome-org.mozilla.Thunderbird", "org.mozilla.Thunderbird"]
        );
        assert_eq!(
            app_ids_from_unit(r"app-google\x2dchrome@1f2e.service"),
            ["google-chrome"]
        );
        assert!(app_ids_from_unit("xdg-desktop-portal.service").is_empty());
        assert!(app_ids_from_unit("session-2.scope").is_empty());
    }
}
