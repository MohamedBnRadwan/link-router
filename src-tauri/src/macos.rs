//! How links reach LinkRouter on macOS.
//!
//! macOS doesn't pass a link as an argument. It starts LinkRouter if it isn't
//! running, and then sends the link as an event. The rest of the app is made for
//! one link per process, so the first link is handled here, and LinkRouter starts
//! another copy of itself, with the link as an argument, for each one after it.

use std::time::Duration;

use linkrouter_core::SourceApp;
use tauri::{AppHandle, Manager, RunEvent};

use crate::AppState;

/// Shows the setup screen right away, without waiting for a link.
pub const SETUP_ARG: &str = "--setup";

/// Carries the app that opened the link over to another copy, as JSON.
const SOURCE_ARG: &str = "--source-app=";

/// How long to wait for a link after starting. Without one, the person started
/// LinkRouter themselves.
const LINK_WAIT: Duration = Duration::from_millis(500);

pub fn source_from_args(args: &[String]) -> Option<SourceApp> {
    args.iter()
        .find_map(|arg| arg.strip_prefix(SOURCE_ARG))
        .and_then(|json| serde_json::from_str(json).ok())
}

pub fn handle_event(app: &AppHandle, event: &RunEvent) {
    match event {
        RunEvent::Ready => on_main_thread(app, LINK_WAIT, |app| {
            if app.try_state::<AppState>().is_none() {
                show(app, AppState::new(None, None));
            }
        }),
        RunEvent::Opened { urls } => {
            // Only known while the event is being handled.
            let source = linkrouter_platform::detect_source_app();
            for url in urls {
                let (raw, source) = (url.to_string(), source.clone());
                // The first link can come before the app is ready for windows.
                on_main_thread(app, Duration::ZERO, move |app| receive(app, raw, source));
            }
        }
        _ => {}
    }
}

/// The tray icon's process gets links too, because macOS sends them to a copy of
/// LinkRouter that is already running.
pub fn handle_tray_event(event: &RunEvent) {
    match event {
        RunEvent::Opened { urls } => {
            let source = linkrouter_platform::detect_source_app();
            for url in urls {
                hand_over(url.as_str(), source.as_ref());
            }
        }
        // The person opened LinkRouter from Finder or Spotlight.
        RunEvent::Reopen { .. } => crate::open_setup(),
        _ => {}
    }
}

fn receive(app: &AppHandle, raw: String, source: Option<SourceApp>) {
    if app.try_state::<AppState>().is_some() {
        hand_over(&raw, source.as_ref());
        return;
    }
    let state = AppState::new(Some(raw), source);
    if state.decide_by_rule() {
        app.exit(0);
    } else {
        show(app, state);
    }
}

fn show(app: &AppHandle, state: AppState) {
    if let Err(e) = crate::open_window(app, state) {
        eprintln!("LinkRouter: could not open its window: {e}");
        app.exit(1);
    }
}

fn hand_over(link: &str, source: Option<&SourceApp>) {
    let source = source
        .and_then(|source| serde_json::to_string(source).ok())
        .map(|json| format!("{SOURCE_ARG}{json}"));
    let args: Vec<String> = source.into_iter().chain([link.to_string()]).collect();
    if let Err(e) = linkrouter_platform::start_another(&args) {
        eprintln!("LinkRouter: could not open the link: {e}");
    }
}

fn on_main_thread(
    app: &AppHandle,
    delay: Duration,
    task: impl FnOnce(&AppHandle) + Send + 'static,
) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || task(&handle));
    });
}
