//! Checks a link for signs that it is not what it seems.
//!
//! Everything here works offline, from the text of the link and the lists
//! below, so no link ever leaves this computer. That also sets the limits: it
//! catches tricks in the address, not a dangerous page on an honest-looking
//! one, and "no warning signs" does not mean a site is safe.

use std::net::{Ipv4Addr, Ipv6Addr};

use serde::Serialize;
use url::{Host, Url};

use crate::link::Link;

/// How worrying a link looks. Ordered from least to most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    Caution,
    Danger,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub level: Level,
    pub message: String,
}

/// The result of checking one link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkCheck {
    /// The worst level among the findings.
    pub level: Level,
    /// Worst first.
    pub findings: Vec<Finding>,
    /// The part of the host that someone registered, such as `example.co.uk`
    /// for `www.example.co.uk`. This is what says who runs the site. Empty for
    /// a local file.
    pub site: String,
    /// The well-known company this domain belongs to.
    pub owner: Option<&'static str>,
    /// Says whose page this is when it is on a shared hosting service.
    pub hosting: Option<String>,
}

struct Brand {
    name: &'static str,
    /// Domain names people recognise, without the ending.
    labels: &'static [&'static str],
    domains: &'static [&'static str],
    /// The name is also an ordinary word, so other sites may well contain it.
    word: bool,
}

type Names = &'static [&'static str];

const fn brand(name: &'static str, labels: Names, domains: Names) -> Brand {
    Brand {
        name,
        labels,
        domains,
        word: false,
    }
}

const fn word_brand(name: &'static str, labels: Names, domains: Names) -> Brand {
    Brand {
        name,
        labels,
        domains,
        word: true,
    }
}

/// Names that fake links often imitate.
#[rustfmt::skip]
const BRANDS: &[Brand] = &[
    brand(
        "Microsoft",
        &["microsoft", "microsoftonline", "office365", "outlook", "onedrive", "sharepoint"],
        &[
            "microsoft.com", "cloud.microsoft", "microsoftonline.com", "office.com",
            "office365.com", "outlook.com", "live.com", "sharepoint.com", "azure.com",
            "azurewebsites.net", "windows.com", "windows.net", "visualstudio.com", "bing.com",
            "msn.com", "xbox.com", "skype.com", "aka.ms",
        ],
    ),
    brand(
        "Google",
        &["google", "gmail"],
        &[
            "google.com", "gmail.com", "googleapis.com", "googleusercontent.com",
            "withgoogle.com", "google.dev", "goo.gl", "g.co",
        ],
    ),
    brand("YouTube", &["youtube"], &["youtube.com", "youtu.be"]),
    word_brand("Apple", &["apple", "icloud"], &["apple.com", "icloud.com"]),
    brand("Amazon", &["amazon"], &["amazon.com", "amazonaws.com", "amazon.dev", "amzn.to"]),
    brand("Facebook", &["facebook"], &["facebook.com", "fb.com", "fb.me"]),
    brand("Instagram", &["instagram"], &["instagram.com"]),
    brand("WhatsApp", &["whatsapp"], &["whatsapp.com", "whatsapp.net", "wa.me"]),
    brand("Telegram", &["telegram"], &["telegram.org", "telegram.me", "t.me"]),
    brand("LinkedIn", &["linkedin"], &["linkedin.com", "lnkd.in"]),
    brand("X (Twitter)", &["twitter"], &["twitter.com", "x.com"]),
    brand("TikTok", &["tiktok"], &["tiktok.com"]),
    brand("Snapchat", &["snapchat"], &["snapchat.com"]),
    brand("Reddit", &["reddit"], &["reddit.com", "redd.it"]),
    brand("Discord", &["discord"], &["discord.com", "discord.gg", "discordapp.com"]),
    brand("Netflix", &["netflix"], &["netflix.com"]),
    brand("Spotify", &["spotify"], &["spotify.com"]),
    brand("GitHub", &["github"], &["github.com", "github.io", "githubusercontent.com", "github.dev"]),
    brand("GitLab", &["gitlab"], &["gitlab.com", "gitlab.io"]),
    word_brand("Slack", &["slack"], &["slack.com"]),
    word_brand("Zoom", &["zoom"], &["zoom.us", "zoom.com"]),
    brand("Dropbox", &["dropbox"], &["dropbox.com", "dropboxusercontent.com"]),
    brand("Adobe", &["adobe"], &["adobe.com"]),
    word_brand("Notion", &["notion"], &["notion.so", "notion.com", "notion.site"]),
    brand("Atlassian", &["atlassian"], &["atlassian.com", "atlassian.net"]),
    brand("Cloudflare", &["cloudflare"], &["cloudflare.com"]),
    brand("Anthropic", &["anthropic"], &["anthropic.com"]),
    word_brand("Claude", &["claude"], &["claude.ai", "claude.com"]),
    brand("OpenAI", &["openai", "chatgpt"], &["openai.com", "chatgpt.com"]),
    brand("PayPal", &["paypal"], &["paypal.com", "paypal.me"]),
    word_brand("Stripe", &["stripe"], &["stripe.com"]),
    brand("Binance", &["binance"], &["binance.com"]),
    brand("Coinbase", &["coinbase"], &["coinbase.com"]),
    brand("Steam", &["steampowered", "steamcommunity"], &["steampowered.com", "steamcommunity.com"]),
    brand("eBay", &["ebay"], &["ebay.com"]),
    brand("AliExpress", &["aliexpress"], &["aliexpress.com"]),
    word_brand("Booking.com", &["booking"], &["booking.com"]),
    brand("DHL", &["dhl"], &["dhl.com"]),
    brand("FedEx", &["fedex"], &["fedex.com"]),
];

/// Second-level names that work like an ending in many countries, as in
/// `example.co.uk`.
#[rustfmt::skip]
const COUNTRY_SECOND_LEVELS: Names = &[
    "ac", "co", "com", "edu", "go", "gob", "gov", "mil", "ne", "net", "or", "org", "sch",
];

/// A service where every customer gets their own name in front of `suffix`.
struct Hosting {
    suffix: &'static str,
    service: &'static str,
    company: &'static str,
}

const fn hosting(suffix: &'static str, service: &'static str, company: &'static str) -> Hosting {
    Hosting {
        suffix,
        service,
        company,
    }
}

const SHARED_HOSTING: &[Hosting] = &[
    hosting("azurewebsites.net", "Azure App Service", "Microsoft"),
    hosting("blob.core.windows.net", "Azure Storage", "Microsoft"),
    hosting("blogspot.com", "Blogger", "Google"),
    hosting("firebaseapp.com", "Firebase Hosting", "Google"),
    hosting("github.io", "GitHub Pages", "GitHub"),
    hosting("gitlab.io", "GitLab Pages", "GitLab"),
    hosting("herokuapp.com", "Heroku", "Heroku"),
    hosting("netlify.app", "Netlify", "Netlify"),
    hosting("notion.site", "Notion", "Notion"),
    hosting("onrender.com", "Render", "Render"),
    hosting("pages.dev", "Cloudflare Pages", "Cloudflare"),
    hosting("sharepoint.com", "SharePoint", "Microsoft"),
    hosting("vercel.app", "Vercel", "Vercel"),
    hosting("web.app", "Firebase Hosting", "Google"),
    hosting("wordpress.com", "WordPress.com", "WordPress.com"),
    hosting("workers.dev", "Cloudflare Workers", "Cloudflare"),
];

/// Two-letter endings that anyone uses, not just companies in that country.
#[rustfmt::skip]
const GLOBAL_COUNTRY_TLDS: Names = &[
    "ai", "cc", "cf", "co", "ga", "gq", "io", "me", "ml", "tk", "to", "tv", "ws",
];

#[rustfmt::skip]
const RISKY_TLDS: Names = &[
    "buzz", "cam", "cf", "click", "country", "cyou", "ga", "gq", "icu", "loan", "ml", "monster",
    "mov", "quest", "rest", "sbs", "tk", "top", "zip",
];

#[rustfmt::skip]
const SHORTENERS: Names = &[
    "bit.ly", "cutt.ly", "is.gd", "ow.ly", "rb.gy", "rebrand.ly", "shorturl.at", "t.co", "t.ly",
    "tiny.cc", "tinyurl.com",
];

/// Plain letters, each with the characters that can pass for it.
#[rustfmt::skip]
const LOOKALIKES: &[(char, &str)] = &[
    ('a', "4аαáàâäãåāąạ"),
    ('b', "вь"),
    ('c', "сçćč"),
    ('d', "ԁďḍđ"),
    ('e', "3еёєéèêëēėęẹ"),
    ('g', "ɡğģ"),
    ('h', "һн"),
    ('j', "ј"),
    ('k', "кκķ"),
    ('l', "1iіιıíìîïīịӏłľḷ"),
    ('m', "мṃ"),
    ('n', "ñńňņṇпη"),
    ('o', "0оοσöóòôõøōọ"),
    ('p', "рρ"),
    ('r', "гřŕ"),
    ('s', "5ѕśšşșṣ"),
    ('t', "тτţțťṭ"),
    ('u', "υúùûüūųụ"),
    ('v', "νѵ"),
    ('w', "ԝωŵ"),
    ('x', "хχ"),
    ('y', "уγýÿ"),
    ('z', "žźż"),
];

/// Checks a link. Local files have nothing to check.
pub fn check(link: &Link) -> LinkCheck {
    let mut findings = Vec::new();
    let mut site = String::new();
    let mut owner = None;
    let mut hosting = None;

    if let Ok(url) = Url::parse(link.as_str()) {
        let plain_http = url.scheme() == "http";
        match url.host() {
            Some(Host::Domain(host)) => {
                let host = host.trim_end_matches('.');
                let name = split_host(host);
                site = name.site.to_string();
                owner = owner_of(host);
                hosting = shared_hosting(host).map(|h| {
                    format!(
                        "Hosted on {} by “{}”. It isn't an official {} site.",
                        h.service, name.label, h.company
                    )
                });
                check_domain(host, &name, owner.is_some(), &mut findings);
                if plain_http && !is_local_name(host) {
                    findings.push(not_encrypted());
                }
            }
            Some(Host::Ipv4(ip)) => {
                site = ip.to_string();
                check_ip(plain_http, is_local_v4(ip), &mut findings);
            }
            Some(Host::Ipv6(ip)) => {
                site = format!("[{ip}]");
                check_ip(plain_http, is_local_v6(ip), &mut findings);
            }
            None => {}
        }
        if !site.is_empty() && (!url.username().is_empty() || url.password().is_some()) {
            findings.push(danger(format!(
                "The text before the @ is there to mislead you. This link really goes to {site}."
            )));
        }
    }

    findings.sort_by_key(|f| std::cmp::Reverse(f.level));
    LinkCheck {
        level: findings.first().map_or(Level::Ok, |f| f.level),
        findings,
        site,
        owner,
        hosting,
    }
}

fn caution(message: impl Into<String>) -> Finding {
    Finding {
        level: Level::Caution,
        message: message.into(),
    }
}

fn danger(message: impl Into<String>) -> Finding {
    Finding {
        level: Level::Danger,
        message: message.into(),
    }
}

fn not_encrypted() -> Finding {
    caution("Not encrypted (HTTP). Others on the network could read or change this page.")
}

fn check_ip(plain_http: bool, local: bool, findings: &mut Vec<Finding>) {
    if local {
        return;
    }
    findings.push(caution(
        "This link goes to a bare number address. Real companies almost never do this.",
    ));
    if plain_http {
        findings.push(not_encrypted());
    }
}

fn is_local_name(host: &str) -> bool {
    !host.contains('.') || host.ends_with(".localhost") || host.ends_with(".local")
}

fn is_local_v4(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

fn is_local_v6(ip: Ipv6Addr) -> bool {
    // fc00::/7 is private and fe80::/10 is link-local.
    let first = ip.segments()[0];
    ip.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
}

/// A host name cut at the part that someone registered.
struct HostName<'a> {
    /// `www.shop` in `www.shop.example.co.uk`.
    subdomain: &'a str,
    /// `example.co.uk`.
    site: &'a str,
    /// `example`.
    label: &'a str,
    /// `uk`.
    tld: &'a str,
}

/// Uses a short list of endings rather than the full Public Suffix List, which
/// is enough for the endings people meet day to day.
fn split_host(host: &str) -> HostName<'_> {
    let dots: Vec<usize> = host.match_indices('.').map(|(i, _)| i).collect();
    let labels: Vec<&str> = host.split('.').collect();
    let count = labels.len();
    let tld = labels[count - 1];

    let country_ending =
        count > 2 && tld.len() == 2 && COUNTRY_SECOND_LEVELS.contains(&labels[count - 2]);
    let suffix_labels = match shared_hosting(host) {
        Some(hosting) => hosting.suffix.split('.').count(),
        None if country_ending => 2,
        None => 1,
    };
    if count <= suffix_labels + 1 {
        return HostName {
            subdomain: "",
            site: host,
            label: labels[0],
            tld,
        };
    }
    let first = count - suffix_labels - 1;
    let cut = dots[first - 1];
    HostName {
        subdomain: &host[..cut],
        site: &host[cut + 1..],
        label: labels[first],
        tld,
    }
}

/// The shared service that `host` is a customer of.
fn shared_hosting(host: &str) -> Option<&'static Hosting> {
    SHARED_HOSTING
        .iter()
        .find(|h| host != h.suffix && is_under(host, h.suffix))
}

/// Whether `host` is `domain` or one of its subdomains.
fn is_under(host: &str, domain: &str) -> bool {
    host.strip_suffix(domain)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn owner_of(host: &str) -> Option<&'static str> {
    // A customer's site on a company's hosting is not that company's site.
    if shared_hosting(host).is_some() {
        return None;
    }
    BRANDS
        .iter()
        .find(|b| b.domains.iter().any(|d| is_under(host, d)))
        .map(|b| b.name)
}

fn check_domain(host: &str, name: &HostName<'_>, known: bool, findings: &mut Vec<Finding>) {
    if !known {
        let label = url::quirks::domain_to_unicode(name.label);
        let imitation = find_imitation(name, &label);
        let imitates = imitation.is_some();
        findings.extend(imitation);
        findings.extend(find_borrowed_domain(name));

        let unicode = url::quirks::domain_to_unicode(host);
        if unicode.split('.').any(mixes_alphabets) {
            findings.push(danger(format!(
                "This address mixes letters from different alphabets: {unicode}"
            )));
        } else if !unicode.is_ascii() && !imitates {
            findings.push(caution(format!(
                "This address uses letters outside English: {unicode}"
            )));
        }
        if RISKY_TLDS.contains(&name.tld) {
            findings.push(caution(format!(
                "Addresses ending in .{} are often used for scams.",
                name.tld
            )));
        }
    }
    if SHORTENERS.contains(&name.site) {
        findings.push(caution(
            "This is a short link, so you can't see where it really goes.",
        ));
    }
}

/// Every recognisable domain name with its brand.
fn brand_labels() -> impl Iterator<Item = (&'static Brand, &'static str)> {
    BRANDS
        .iter()
        .flat_map(|b| b.labels.iter().map(move |label| (b, *label)))
}

/// Looks for a well-known name being imitated by the registered part.
fn find_imitation(name: &HostName<'_>, label: &str) -> Option<Finding> {
    let site = name.site;

    // rnicrosoft, paypa1, micro-soft, rnicrosoft-support and Cyrillic copies.
    for (brand, real) in brand_labels() {
        let real_look = skeleton(real);
        let copies = |part: &str| part != real && skeleton(part) == real_look;
        if copies(label) || label.split('-').any(copies) {
            return Some(danger(format!(
                "This looks like {}, but it isn't. The real address here is {site}.",
                brand.name
            )));
        }
    }

    // microsoft.top. A company's own country sites, such as amazon.de, are fine.
    if let Some((brand, _)) = brand_labels().find(|(_, real)| label == *real) {
        let country_site = name.tld.len() == 2 && !GLOBAL_COUNTRY_TLDS.contains(&name.tld);
        return (!country_site).then(|| {
            caution(format!(
                "This uses the name {}, but it isn't one of its usual addresses.",
                brand.name
            ))
        });
    }

    for (brand, real) in brand_labels().filter(|(b, l)| !b.word && l.len() >= 6) {
        // microsoft-support, paypalsecure.
        if label.contains(real) {
            return Some(caution(format!(
                "This contains the name {}, but it isn't one of its usual addresses.",
                brand.name
            )));
        }
        // mircosoft, gogle.
        if one_typo_apart(label, real) {
            return Some(caution(format!(
                "This is one letter away from {real}. Check that {site} is the site you expect."
            )));
        }
    }
    None
}

/// Finds a real address used as a subdomain, as in `paypal.com.example.net`.
fn find_borrowed_domain(name: &HostName<'_>) -> Option<Finding> {
    let subdomain = format!(".{}.", name.subdomain);
    BRANDS
        .iter()
        .flat_map(|b| b.domains)
        .find(|domain| subdomain.contains(&format!(".{domain}.")))
        .map(|domain| {
            danger(format!(
                "This contains {domain}, but it really goes to {}.",
                name.site
            ))
        })
}

/// Reduces a name to how it looks, so that lookalikes come out the same.
fn skeleton(label: &str) -> String {
    label
        .chars()
        .filter(|c| *c != '-')
        .flat_map(char::to_lowercase)
        .map(plain_letter)
        .collect::<String>()
        .replace("rn", "m")
        .replace("vv", "w")
        .replace("cl", "d")
}

fn plain_letter(c: char) -> char {
    LOOKALIKES
        .iter()
        .find(|(_, others)| others.contains(c))
        .map_or(c, |(plain, _)| *plain)
}

/// Whether a name has letters from more than one of the alphabets that share
/// lookalike letters.
fn mixes_alphabets(label: &str) -> bool {
    let has = |test: fn(char) -> bool| label.chars().any(test);
    let latin = has(|c| c.is_ascii_alphabetic() || ('\u{c0}'..='\u{24f}').contains(&c));
    let greek = has(|c| ('\u{370}'..='\u{3ff}').contains(&c));
    let cyrillic = has(|c| ('\u{400}'..='\u{52f}').contains(&c));
    [latin, greek, cyrillic].iter().filter(|x| **x).count() > 1
}

/// Whether one added, missing, changed or swapped letter turns `a` into `b`.
fn one_typo_apart(a: &str, b: &str) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    if a.is_empty() && b.is_empty() {
        return false;
    }
    if a.len() == b.len() {
        let swapped = a.len() > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..];
        return swapped || a[1..] == b[1..];
    }
    (a.len() == b.len() + 1 && a[1..] == *b) || (a.len() + 1 == b.len() && *a == b[1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(url: &str) -> LinkCheck {
        check(&Link::parse(url).unwrap())
    }

    fn level(url: &str) -> Level {
        run(url).level
    }

    #[test]
    fn finds_the_registered_domain() {
        for (url, site) in [
            ("https://github.com/a", "github.com"),
            ("https://www.docs.example.com/", "example.com"),
            ("https://www.example.co.uk/", "example.co.uk"),
            ("https://t.co/x", "t.co"),
            ("https://a.me.github.io/", "me.github.io"),
            ("http://localhost:3000/", "localhost"),
            ("http://192.168.1.1/", "192.168.1.1"),
        ] {
            assert_eq!(run(url).site, site, "{url}");
        }
    }

    #[test]
    fn ordinary_links_have_no_warnings() {
        for url in [
            "https://github.com/MohamedBnRadwan/link-router",
            "https://login.microsoftonline.com/",
            "https://www.example.com/",
            "https://www.google.com.eg/",
            "https://www.amazon.de/",
            "https://claude.ai/",
            "https://apple-pie-recipes.com/",
            "http://localhost:3000/",
            "http://192.168.1.1/",
        ] {
            assert_eq!(run(url).findings, vec![], "{url}");
        }
    }

    #[test]
    fn names_the_owner_of_known_domains_only() {
        assert_eq!(run("https://www.microsoft.com/").owner, Some("Microsoft"));
        assert_eq!(run("https://github.com/").owner, Some("GitHub"));
        assert_eq!(run("https://someone.github.io/").owner, None);
        assert_eq!(run("https://notmicrosoft.com/").owner, None);
    }

    #[test]
    fn says_who_made_a_page_on_shared_hosting() {
        let check = run("https://someone.github.io/page");
        assert_eq!(check.level, Level::Ok);
        assert_eq!(
            check.hosting.as_deref(),
            Some("Hosted on GitHub Pages by “someone”. It isn't an official GitHub site.")
        );
        assert!(run("https://www.shop.vercel.app/").hosting.is_some());
        assert_eq!(run("https://github.com/").hosting, None);
        assert_eq!(run("https://github.io/").hosting, None);
    }

    #[test]
    fn lookalikes_are_dangerous() {
        for url in [
            "https://rnicrosoft.com/login",
            "https://www.rnicrosoft.com/",
            "https://paypa1.com/",
            "https://g00gle.com/",
            "https://micro-soft.com/",
            "https://rnicrosoft-support.com/",
            // "apple" in Cyrillic.
            "https://аррӏе.com/",
            // "paypal" with a Cyrillic first a.
            "https://pаypal.com/",
        ] {
            assert_eq!(level(url), Level::Danger, "{url}");
        }
        let check = run("https://rnicrosoft.com/");
        assert!(check.findings[0].message.contains("looks like Microsoft"));
    }

    #[test]
    fn misleading_addresses_are_dangerous() {
        let check = run("https://microsoft.com@evil.example/");
        assert_eq!(check.level, Level::Danger);
        assert_eq!(check.site, "evil.example");
        assert_eq!(level("https://paypal.com.a.example.net/"), Level::Danger);
    }

    #[test]
    fn doubtful_links_get_a_caution() {
        for url in [
            "http://example.com/",
            "https://mircosoft.com/",
            "https://microsoft-support.com/",
            "https://microsoft.click/",
            "https://prize.top/",
            "https://8.8.8.8/",
            "https://bit.ly/abc",
            "https://bücher.example/",
        ] {
            assert_eq!(level(url), Level::Caution, "{url}");
        }
    }

    #[test]
    fn typos() {
        assert!(one_typo_apart("gogle", "google"));
        assert!(one_typo_apart("googlee", "google"));
        assert!(one_typo_apart("goople", "google"));
        assert!(one_typo_apart("googel", "google"));
        assert!(!one_typo_apart("google", "google"));
        assert!(!one_typo_apart("giggle", "google"));
    }

    #[test]
    fn local_files_are_not_checked() {
        let check = check(&Link::from_arg(r"C:\page.html").unwrap());
        assert_eq!(check.level, Level::Ok);
        assert_eq!(check.site, "");
    }
}
