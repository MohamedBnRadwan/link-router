//! Parsing and validating the link LinkRouter was asked to open.

use serde::Serialize;
use url::Url;

/// A link that is safe to hand to a browser.
///
/// Only `http` and `https` links are accepted, plus local `.htm` and `.html`
/// files given as a path (see [`Link::from_arg`]). Anything else
/// (`javascript:`, `file:` links, a stray command-line flag) is rejected, so a
/// crafted argument can never be passed to a browser as an option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    url: String,
    host: String,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LinkError {
    #[error("no link was given")]
    Empty,
    #[error("not a valid link: {0}")]
    Invalid(String),
    #[error("only http and https links are supported, got `{0}:`")]
    UnsupportedScheme(String),
    #[error("the link has no host name")]
    NoHost,
}

/// Shown as the host of a local HTML file.
const LOCAL_FILE_HOST: &str = "local file";

impl Link {
    /// Reads what the OS passed on the command line: a web link, or the full
    /// path of an `.htm` or `.html` file the person opened.
    pub fn from_arg(raw: &str) -> Result<Self, LinkError> {
        let path = raw.trim().trim_matches('"').trim();
        if is_html_path(path) {
            Self::from_html_path(path)
        } else {
            Self::parse(raw)
        }
    }

    fn from_html_path(path: &str) -> Result<Self, LinkError> {
        let invalid = |e: url::ParseError| LinkError::Invalid(e.to_string());
        let mut url = Url::parse("file:///").map_err(invalid)?;
        // `set_path` escapes everything a path needs except `%` itself.
        url.set_path(&path.replace('%', "%25").replace('\\', "/"));
        Ok(Self {
            url: url.into(),
            host: LOCAL_FILE_HOST.to_string(),
        })
    }

    /// Parses a link as passed on the command line by the OS.
    ///
    /// Surrounding whitespace and quotes are removed, since some apps pass
    /// `"%1"` with the quotes intact.
    pub fn parse(raw: &str) -> Result<Self, LinkError> {
        let trimmed = raw.trim().trim_matches('"').trim();
        if trimmed.is_empty() {
            return Err(LinkError::Empty);
        }
        let url = Url::parse(trimmed).map_err(|e| LinkError::Invalid(e.to_string()))?;
        match url.scheme() {
            "http" | "https" => {}
            other => return Err(LinkError::UnsupportedScheme(other.to_string())),
        }
        let host = url
            .host_str()
            .ok_or(LinkError::NoHost)?
            .to_ascii_lowercase();
        Ok(Self {
            url: url.into(),
            host,
        })
    }

    /// The normalized link, ready to pass to a browser.
    pub fn as_str(&self) -> &str {
        &self.url
    }

    /// The host name in lowercase, such as `github.com`.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The host without a leading `www.`, used for grouping in history.
    pub fn domain(&self) -> &str {
        self.host.strip_prefix("www.").unwrap_or(&self.host)
    }

    /// The host and path without parameters, such as `github.com/login`. It is
    /// the same with or without `www.` and a `/` at the end.
    pub fn page(&self) -> String {
        let Ok(url) = Url::parse(&self.url) else {
            return self.domain().to_string();
        };
        let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
        let path = url.path().trim_end_matches('/');
        let path = if path.is_empty() { "/" } else { path };
        format!("{}{port}{path}", self.domain())
    }
}

/// Whether `path` is a full Windows path, such as `C:\page.html`, of an HTML
/// file. Network paths are not accepted.
fn is_html_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    let absolute = bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let lower = path.to_ascii_lowercase();
    absolute && (lower.ends_with(".htm") || lower.ends_with(".html"))
}

/// Picks the link out of the process arguments (without the program name).
///
/// Returns `None` when no argument looks like a link, which means LinkRouter
/// was started directly (for example from the Start menu).
pub fn find_link_arg<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .map(|a| a.as_ref().to_string())
        .find(|a| !a.starts_with("--") && a.contains(':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_and_https() {
        let link = Link::parse("https://GitHub.com/rust-lang/rust").unwrap();
        assert_eq!(link.host(), "github.com");
        assert_eq!(link.as_str(), "https://github.com/rust-lang/rust");
        assert!(Link::parse("http://example.com").is_ok());
    }

    #[test]
    fn strips_quotes_and_whitespace() {
        let link = Link::parse("  \"https://example.com/a b\"  ").unwrap();
        assert_eq!(link.as_str(), "https://example.com/a%20b");
    }

    #[test]
    fn rejects_other_schemes() {
        assert_eq!(
            Link::parse("javascript:alert(1)"),
            Err(LinkError::UnsupportedScheme("javascript".into()))
        );
        assert!(matches!(
            Link::parse("file:///C:/Windows/system32"),
            Err(LinkError::UnsupportedScheme(_))
        ));
    }

    #[test]
    fn rejects_flags_and_garbage() {
        assert!(Link::parse("--disable-web-security").is_err());
        assert_eq!(Link::parse("   "), Err(LinkError::Empty));
    }

    #[test]
    fn domain_drops_www() {
        let link = Link::parse("https://www.example.com/").unwrap();
        assert_eq!(link.domain(), "example.com");
    }

    #[test]
    fn page_leaves_out_what_changes_between_visits() {
        for (url, page) in [
            ("https://www.a.com/login/?next=%2F#top", "a.com/login"),
            ("http://a.com/login", "a.com/login"),
            ("https://user:secret@a.com:8443/x?y", "a.com:8443/x"),
            ("https://a.com?q=1", "a.com/"),
        ] {
            assert_eq!(Link::parse(url).unwrap().page(), page, "{url}");
        }
    }

    #[test]
    fn accepts_local_html_files_by_path_only() {
        let link = Link::from_arg(r#""C:\My Docs\50% #1.HTML""#).unwrap();
        assert_eq!(link.as_str(), "file:///C:/My%20Docs/50%25%20%231.HTML");
        assert_eq!(link.host(), "local file");

        assert!(Link::from_arg(r"C:\Windows\notepad.exe").is_err());
        assert!(Link::from_arg(r"\\server\share\page.html").is_err());
        assert!(Link::from_arg("file:///C:/page.html").is_err());
        assert_eq!(
            Link::from_arg("https://example.com/page.html"),
            Link::parse("https://example.com/page.html")
        );
    }

    #[test]
    fn finds_link_among_args() {
        assert_eq!(
            find_link_arg(["--flag", "https://a.com"]),
            Some("https://a.com".to_string())
        );
        assert_eq!(find_link_arg(["--register"]), None);
        assert_eq!(find_link_arg(Vec::<String>::new()), None);
    }
}
