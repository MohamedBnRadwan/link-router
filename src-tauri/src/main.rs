// Hide the console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! LinkRouter's app.
//!
//! Windows starts LinkRouter with the link as its argument each time a link
//! is opened. LinkRouter then shows the picker so the person can choose a
//! browser or decline the link. Started without a link (for example from the
//! Start menu), it shows the setup screen instead.

use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicBool, Ordering};

use linkrouter_core::link::find_link_arg;
use linkrouter_core::{
    paths, BrowserTarget, CancelReason, Decision, HistoryEntry, HistoryStore, Link, SourceApp,
};
use serde::Serialize;
use tauri::{AppHandle, LogicalSize, Manager, State, WebviewWindow, WindowEvent};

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
    /// Set once the link has been opened or declined, so closing the window
    /// afterwards does not log a second entry.
    decided: AtomicBool,
}

impl AppState {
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
}

fn status() -> Status {
    let s = linkrouter_platform::registration_status();
    Status {
        supported: cfg!(windows),
        registered: s.registered,
        is_default: s.is_default,
    }
}

#[derive(Serialize)]
struct LinkInfo {
    url: String,
    host: String,
}

#[derive(Serialize)]
struct Context {
    mode: &'static str,
    link: Option<LinkInfo>,
    source: Option<SourceApp>,
    /// Icon of the source app as a PNG data URL, when it can be read.
    source_icon: Option<String>,
    error: Option<String>,
    raw: Option<String>,
    browsers: Vec<BrowserTarget>,
    status: Status,
    history_path: Option<String>,
}

#[tauri::command]
fn get_context(state: State<'_, AppState>) -> Context {
    let (mode, link, source, error, raw) = match &state.mode {
        Mode::Pick { link, source } => (
            "pick",
            Some(LinkInfo {
                url: link.as_str().to_string(),
                host: link.host().to_string(),
            }),
            source.clone(),
            None,
            None,
        ),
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
        link,
        source,
        source_icon,
        error,
        raw,
        browsers: state.browsers.clone(),
        status: status(),
        history_path: state
            .history
            .as_ref()
            .map(|h| h.path().display().to_string()),
    }
}

/// Called by the page once it has rendered, so the window appears at the
/// right size without flashing.
#[tauri::command]
fn show_window(window: WebviewWindow, height: f64) -> Result<(), String> {
    let height = height.clamp(240.0, 760.0);
    window
        .set_size(LogicalSize::new(440.0, height))
        .and_then(|_| window.center())
        .and_then(|_| window.show())
        .and_then(|_| window.set_focus())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_in(app: AppHandle, state: State<'_, AppState>, browser_id: String) -> Result<(), String> {
    let Mode::Pick { link, .. } = &state.mode else {
        return Err("there is no link to open".into());
    };
    let browser = state
        .browsers
        .iter()
        .find(|b| b.id == browser_id)
        .ok_or_else(|| format!("unknown browser: {browser_id}"))?;
    Command::new(&browser.exe)
        .args(browser.launch_args(link))
        .spawn()
        .map_err(|e| format!("could not start {}: {e}", browser.name))?;
    state.record(Decision::Opened {
        browser_id: browser.id.clone(),
        browser_name: browser.name.clone(),
    });
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn cancel(app: AppHandle, state: State<'_, AppState>, reason: String) -> Result<(), String> {
    let reason =
        CancelReason::from_key(&reason).ok_or_else(|| format!("unknown reason: {reason}"))?;
    state.record(Decision::Cancelled { reason });
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn register_app() -> Result<(), String> {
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

#[tauri::command]
fn close_app(app: AppHandle) {
    app.exit(0);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Command-line setup, for installers and scripts.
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
        return cli_result(linkrouter_platform::unregister().map_err(|e| e.to_string()));
    }

    // Find the app that opened the link first, before it has a chance to exit.
    let source = linkrouter_platform::detect_source_app();
    let mode = match find_link_arg(&args) {
        Some(raw) => match Link::parse(&raw) {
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
        history: paths::history_file().map(HistoryStore::new),
        decided: AtomicBool::new(false),
    };

    tauri::Builder::default()
        .manage(state)
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                // Closing the picker with the window's X button counts as
                // declining the link.
                window.state::<AppState>().record(Decision::Cancelled {
                    reason: CancelReason::Dismissed,
                });
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_context,
            show_window,
            open_in,
            cancel,
            register_app,
            unregister_app,
            get_status,
            open_default_apps,
            close_app,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start LinkRouter");
    ExitCode::SUCCESS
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
