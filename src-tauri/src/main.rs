// Hide the console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! LinkRouter's app.
//!
//! Windows starts LinkRouter with the link as its argument each time a link
//! is opened. LinkRouter then shows the picker so the person can choose a
//! browser or decline the link. Started without a link (for example from the
//! Start menu), it shows the setup screen instead. Started with
//! `--background` (when Windows starts), it only shows a tray icon.

use std::collections::HashMap;
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicBool, Ordering};

use linkrouter_core::icon::png_file_data_url;
use linkrouter_core::link::find_link_arg;
use linkrouter_core::rules::{site_of, RuleScope};
use linkrouter_core::safety::{self, Level};
use linkrouter_core::{
    paths, update, BrowserTarget, CancelReason, Decision, HistoryEntry, HistoryStore, Link,
    LinkCheck, RuleStore, Rules, SourceApp, TermsStore,
};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, LogicalSize, Manager, State, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

/// Shown before registering, and by the installer.
const TERMS: &str = include_str!("../terms.txt");

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Label of the "Rules and sites" window.
const RULES_WINDOW: &str = "rules";

/// How many blocked links the "Rules and sites" window lists.
const BLOCKED_LINKS_SHOWN: usize = 20;

/// Why LinkRouter was started.
enum Mode {
    /// Choose a browser for this link.
    Pick {
        link: Link,
        source: Option<SourceApp>,
    },
    /// Started directly: show setup and status.
    Setup,
    /// Started with something that is not a web link.
    Invalid { raw: String, error: String },
}

struct AppState {
    mode: Mode,
    browsers: Vec<BrowserTarget>,
    history: Option<HistoryStore>,
    rules: Option<RuleStore>,
    /// Set once the link has been opened or declined, so closing the window
    /// afterwards does not log a second entry.
    decided: AtomicBool,
}

impl AppState {
    /// Handles the link without the picker when a rule covers it: drops it if
    /// its site or app is blocked, or opens it in the browser chosen earlier.
    /// A link that looks dangerous is never opened without asking.
    fn decide_by_rule(&self) -> bool {
        let (Mode::Pick { link, source }, Some(rules)) = (&self.mode, &self.rules) else {
            return false;
        };
        let rules = rules.load();
        let check = safety::check(link);
        if let Some(by) = rules.blocks(&check.site, source.as_ref()) {
            self.record(Decision::Blocked { by });
            return true;
        }
        if check.site.is_empty() || check.level == Level::Danger {
            return false;
        }
        // A browser or profile may be gone; then a wider rule counts, or the
        // picker shows again.
        let Some(browser) = rules
            .browsers_for(link, &check.site)
            .find_map(|id| self.browsers.iter().find(|b| b.id == *id))
        else {
            return false;
        };
        if linkrouter_platform::launch(&browser.exe, &browser.launch_args(link)).is_err() {
            return false;
        }
        self.record(Decision::Opened {
            browser_id: browser.id.clone(),
            browser_name: browser.name.clone(),
            by_rule: true,
        });
        true
    }

    fn record(&self, decision: Decision) {
        if self.decided.swap(true, Ordering::SeqCst) {
            return;
        }
        let (Mode::Pick { link, source }, Some(history)) = (&self.mode, &self.history) else {
            return;
        };
        let entry = HistoryEntry::now(link, source.clone(), decision);
        if let Err(e) = history.append(&entry) {
            eprintln!("LinkRouter: could not write history: {e}");
        }
    }
}

#[derive(Serialize)]
struct Status {
    supported: bool,
    registered: bool,
    is_default: bool,
    /// Installed as an MSIX package, so Windows handles the registration.
    packaged: bool,
    terms_accepted: bool,
    /// Starts with Windows. `None` when only Windows Settings can tell.
    autostart: Option<bool>,
}

fn status() -> Status {
    let s = linkrouter_platform::registration_status();
    let packaged = linkrouter_platform::package_family_name().is_some();
    Status {
        supported: cfg!(windows),
        registered: s.registered,
        is_default: s.is_default,
        packaged,
        terms_accepted: terms_store().is_some_and(|t| t.accepted()),
        autostart: (!packaged).then(linkrouter_platform::autostart_enabled),
    }
}

fn terms_store() -> Option<TermsStore> {
    paths::data_dir(linkrouter_platform::package_family_name()).map(|dir| TermsStore::new(&dir))
}

#[derive(Serialize)]
struct LinkInfo {
    url: String,
    host: String,
    check: LinkCheck,
}

#[derive(Serialize)]
struct Context {
    mode: &'static str,
    version: &'static str,
    link: Option<LinkInfo>,
    source: Option<SourceApp>,
    /// Icon of the source app as a PNG data URL, when it can be read.
    source_icon: Option<String>,
    can_block_app: bool,
    error: Option<String>,
    raw: Option<String>,
    browsers: Vec<BrowserEntry>,
    status: Status,
    history_path: Option<String>,
}

/// A browser with the pictures that make it easy to recognize, as PNG data
/// URLs. Both are read from files on this PC.
#[derive(Serialize)]
struct BrowserEntry {
    #[serde(flatten)]
    browser: BrowserTarget,
    icon: Option<String>,
    /// The account picture of the profile.
    picture: Option<String>,
}

fn browser_entries(browsers: &[BrowserTarget]) -> Vec<BrowserEntry> {
    // Profiles of one browser share its icon.
    let mut icons: HashMap<&str, Option<String>> = HashMap::new();
    browsers
        .iter()
        .map(|b| BrowserEntry {
            browser: b.clone(),
            icon: icons
                .entry(&b.exe)
                .or_insert_with(|| linkrouter_platform::app_icon_data_url(&b.exe))
                .clone(),
            picture: b.picture.as_deref().and_then(png_file_data_url),
        })
        .collect()
}

#[tauri::command]
fn get_context(window: WebviewWindow, state: State<'_, AppState>) -> Context {
    let (mode, link, source, error, raw) = match &state.mode {
        Mode::Pick { link, source } => (
            "pick",
            Some(LinkInfo {
                url: link.as_str().to_string(),
                host: link.host().to_string(),
                check: safety::check(link),
            }),
            source.clone(),
            None,
            None,
        ),
        Mode::Setup if window.label() == RULES_WINDOW => ("rules", None, None, None, None),
        Mode::Setup => ("setup", None, None, None, None),
        Mode::Invalid { raw, error } => (
            "invalid",
            None,
            None,
            Some(error.clone()),
            Some(raw.clone()),
        ),
    };
    let source_icon = source
        .as_ref()
        .and_then(|s| s.exe_path.as_deref())
        .and_then(linkrouter_platform::app_icon_data_url);
    Context {
        mode,
        version: VERSION,
        link,
        can_block_app: source.as_ref().is_some_and(SourceApp::can_be_blocked),
        source,
        source_icon,
        error,
        raw,
        browsers: browser_entries(&state.browsers),
        status: status(),
        history_path: state
            .history
            .as_ref()
            .map(|h| h.path().display().to_string()),
    }
}

/// What the "Rules and sites" window shows.
#[derive(Serialize)]
struct SavedRules {
    rules: Rules,
    /// The latest blocked links, newest first.
    blocked_links: Vec<HistoryEntry>,
}

fn saved_rules(state: &AppState) -> SavedRules {
    SavedRules {
        rules: state
            .rules
            .as_ref()
            .map(RuleStore::load)
            .unwrap_or_default(),
        blocked_links: state
            .history
            .as_ref()
            .and_then(|history| history.blocked(BLOCKED_LINKS_SHOWN).ok())
            .unwrap_or_default(),
    }
}

/// Changes the saved rules and returns what they are now.
fn change_rules(
    state: &AppState,
    change: impl FnOnce(&RuleStore) -> std::io::Result<()>,
) -> Result<SavedRules, String> {
    let store = state
        .rules
        .as_ref()
        .ok_or("could not find the app data folder")?;
    change(store).map_err(|e| format!("could not save your change: {e}"))?;
    Ok(saved_rules(state))
}

#[tauri::command]
fn get_rules(state: State<'_, AppState>) -> SavedRules {
    saved_rules(&state)
}

/// Opens the "Rules and sites" window, or brings it to the front. It is async
/// because creating a window in a normal command freezes on Windows.
#[tauri::command]
async fn open_rules(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(RULES_WINDOW) {
        return window.set_focus().map_err(|e| e.to_string());
    }
    let mut config = app.config().app.windows[0].clone();
    config.label = RULES_WINDOW.into();
    config.title = "Rules and sites".into();
    WebviewWindowBuilder::from_config(&app, &config)
        .and_then(|builder| builder.build())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Always opens a site, page or link in this browser.
#[tauri::command]
fn remember_rule(
    state: State<'_, AppState>,
    scope: RuleScope,
    key: String,
    browser_id: String,
) -> Result<SavedRules, String> {
    if !state.browsers.iter().any(|b| b.id == browser_id) {
        return Err(format!("unknown browser: {browser_id}"));
    }
    change_rules(&state, |rules| rules.remember(scope, &key, &browser_id))
}

/// Makes a rule for a link cover its page or site, or a page's rule its site.
#[tauri::command]
fn widen_rule(
    state: State<'_, AppState>,
    scope: RuleScope,
    key: String,
    to: RuleScope,
) -> Result<SavedRules, String> {
    change_rules(&state, |rules| rules.widen(scope, &key, to))
}

/// Blocks the site of an address, which may be typed by the person.
#[tauri::command]
fn block_site(state: State<'_, AppState>, address: String) -> Result<SavedRules, String> {
    let site = site_of(&address).ok_or("Type a site address, such as example.com.")?;
    change_rules(&state, |rules| rules.block_site(&site))
}

#[tauri::command]
fn forget_rule(
    state: State<'_, AppState>,
    scope: RuleScope,
    key: String,
) -> Result<SavedRules, String> {
    change_rules(&state, |rules| rules.forget(scope, &key))
}

/// Blocks the app that opened the current link.
#[tauri::command]
fn block_app(state: State<'_, AppState>) -> Result<SavedRules, String> {
    let source = match &state.mode {
        Mode::Pick { source, .. } => source.as_ref(),
        _ => None,
    };
    let app = source
        .filter(|app| app.can_be_blocked())
        .ok_or("this app can't be blocked")?;
    change_rules(&state, |rules| rules.block_app(app))
}

#[tauri::command]
fn unblock_app(state: State<'_, AppState>, exe_name: String) -> Result<SavedRules, String> {
    change_rules(&state, |rules| rules.unblock_app(&exe_name))
}

/// Called by the page once it has rendered, so the window appears at the
/// right size without flashing.
#[tauri::command]
fn show_window(window: WebviewWindow, height: f64) -> Result<(), String> {
    let height = height.clamp(240.0, 760.0);
    let width = if window.label() == RULES_WINDOW {
        540.0
    } else {
        440.0
    };
    #[cfg(windows)]
    if let Ok(handle) = window.hwnd() {
        linkrouter_platform::set_window_icon(handle.0 as isize);
    }
    window
        .set_size(LogicalSize::new(width, height))
        .and_then(|_| window.center())
        .and_then(|_| window.show())
        .and_then(|_| window.set_focus())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_in(
    app: AppHandle,
    state: State<'_, AppState>,
    browser_id: String,
    remember: Option<RuleScope>,
) -> Result<(), String> {
    let Mode::Pick { link, .. } = &state.mode else {
        return Err("there is no link to open".into());
    };
    let browser = state
        .browsers
        .iter()
        .find(|b| b.id == browser_id)
        .ok_or_else(|| format!("unknown browser: {browser_id}"))?;
    let rule = remember.and_then(|scope| Some((scope, scope.key(link)?)));
    if let (Some((scope, key)), Some(rules)) = (rule, &state.rules) {
        rules
            .remember(scope, &key, &browser.id)
            .map_err(|e| format!("could not remember your choice: {e}"))?;
    }
    linkrouter_platform::launch(&browser.exe, &browser.launch_args(link))
        .map_err(|e| format!("could not start {}: {e}", browser.name))?;
    state.record(Decision::Opened {
        browser_id: browser.id.clone(),
        browser_name: browser.name.clone(),
        by_rule: false,
    });
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn cancel(app: AppHandle, state: State<'_, AppState>, reason: String) -> Result<(), String> {
    let reason =
        CancelReason::from_key(&reason).ok_or_else(|| format!("unknown reason: {reason}"))?;
    state.record(Decision::Cancelled { reason });
    // After "I didn't click this", the page offers to block the app or site.
    if reason != CancelReason::DidNotClick {
        app.exit(0);
    }
    Ok(())
}

#[tauri::command]
fn register_app() -> Result<(), String> {
    if !status().terms_accepted {
        return Err("accept the terms first".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    linkrouter_platform::register(&exe.to_string_lossy()).map_err(|e| e.to_string())
}

#[tauri::command]
fn unregister_app() -> Result<(), String> {
    linkrouter_platform::unregister().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_status() -> Status {
    status()
}

#[tauri::command]
fn open_default_apps() -> Result<(), String> {
    linkrouter_platform::open_default_apps_settings().map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct UpdateCheck {
    latest: String,
    /// The latest release is newer than this version.
    newer: bool,
    /// This version is newer than the latest release.
    ahead: bool,
}

/// Asks GitHub for the newest version. Runs only when the person presses the
/// button, and off the main thread so the window stays responsive.
#[tauri::command(async)]
fn check_for_updates() -> Result<UpdateCheck, String> {
    let host = update::LATEST_RELEASE_HOST;
    let path = update::LATEST_RELEASE_PATH;
    let answer = linkrouter_platform::https_get(host, path).map_err(|e| e.to_string())?;
    let latest = update::release_version(&answer).ok_or("the answer had no version in it")?;
    Ok(UpdateCheck {
        newer: update::is_newer(&latest, VERSION),
        ahead: update::is_newer(VERSION, &latest),
        latest,
    })
}

#[tauri::command]
fn open_download_page() -> Result<(), String> {
    linkrouter_platform::open_web_page(update::DOWNLOAD_PAGE).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_terms() -> &'static str {
    TERMS
}

#[tauri::command]
fn accept_terms() -> Result<(), String> {
    terms_store()
        .ok_or("could not find the app data folder")?
        .accept()
        .map_err(|e| format!("could not save your choice: {e}"))
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    linkrouter_platform::set_autostart(&exe.to_string_lossy(), enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_startup_settings() -> Result<(), String> {
    linkrouter_platform::open_startup_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn close_window(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn close_app(app: AppHandle) {
    app.exit(0);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Command-line setup, for installers and scripts.
    if args.iter().any(|a| a == "--accept-terms") {
        if let Err(e) = accept_terms() {
            eprintln!("LinkRouter: {e}");
        }
    }
    if args.iter().any(|a| a == "--register") {
        return cli_result(
            std::env::current_exe()
                .map_err(|e| e.to_string())
                .and_then(|exe| {
                    linkrouter_platform::register(&exe.to_string_lossy()).map_err(|e| e.to_string())
                }),
        );
    }
    if args.iter().any(|a| a == "--unregister") {
        return cli_result(
            linkrouter_platform::unregister()
                .and_then(|()| linkrouter_platform::set_autostart("", false))
                .map_err(|e| e.to_string()),
        );
    }
    if args.iter().any(|a| a == "--background") {
        run_tray();
        return ExitCode::SUCCESS;
    }

    // Find the app that opened the link first, before it has a chance to exit.
    let source = linkrouter_platform::detect_source_app();
    let mode = match find_link_arg(&args) {
        Some(raw) => match Link::from_arg(&raw) {
            Ok(link) => Mode::Pick { link, source },
            Err(e) => Mode::Invalid {
                raw,
                error: e.to_string(),
            },
        },
        None => Mode::Setup,
    };

    let state = AppState {
        mode,
        browsers: linkrouter_platform::discover_browsers(),
        history: paths::history_file(linkrouter_platform::package_family_name())
            .map(HistoryStore::new),
        rules: paths::data_dir(linkrouter_platform::package_family_name())
            .map(|dir| RuleStore::new(&dir)),
        decided: AtomicBool::new(false),
    };
    if state.decide_by_rule() {
        return ExitCode::SUCCESS;
    }

    tauri::Builder::default()
        .manage(state)
        .setup(|app| {
            let config = &app.config().app.windows[0];
            WebviewWindowBuilder::from_config(app.handle(), config)?.build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                // Closing the picker with the window's X button counts as
                // declining the link.
                window.state::<AppState>().record(Decision::Cancelled {
                    reason: CancelReason::DontOpen,
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_context,
            show_window,
            open_in,
            get_rules,
            open_rules,
            remember_rule,
            widen_rule,
            block_site,
            forget_rule,
            block_app,
            unblock_app,
            cancel,
            register_app,
            unregister_app,
            get_status,
            open_default_apps,
            check_for_updates,
            open_download_page,
            get_terms,
            accept_terms,
            set_autostart,
            open_startup_settings,
            close_window,
            close_app,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start LinkRouter");
    ExitCode::SUCCESS
}

/// Shows only a tray icon. Links don't need it: Windows starts a separate
/// LinkRouter for each one.
fn run_tray() {
    tauri::Builder::default()
        .setup(|app| {
            let open = MenuItem::with_id(app, "open", "Open LinkRouter", true, None::<&str>)?;
            let exit = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &exit])?;
            let mut tray = TrayIconBuilder::new()
                .tooltip("LinkRouter")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => open_setup(),
                    "exit" => app.exit(0),
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start LinkRouter");
}

/// Opens the setup screen in its own process.
fn open_setup() {
    let started = std::env::current_exe().and_then(|exe| Command::new(exe).spawn());
    if let Err(e) = started {
        eprintln!("LinkRouter: could not open the setup screen: {e}");
    }
}

fn cli_result(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("LinkRouter: {e}");
            ExitCode::FAILURE
        }
    }
}
