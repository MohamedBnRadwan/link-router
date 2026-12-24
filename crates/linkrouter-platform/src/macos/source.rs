//! Finds the app that opened a link.
//!
//! macOS sends links as Apple events, which name the process that sent them.
//! Some links come from a helper without a window, such as the `open` command.
//! The app in front is then the best guess, and is marked as one.

use linkrouter_core::SourceApp;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager};

use super::path_of;

/// `keySenderPIDAttr` from `AEDataModel.h`.
const SENDER_PID: u32 = u32::from_be_bytes(*b"spid");

pub fn detect_source_app() -> Option<SourceApp> {
    sender().or_else(|| {
        let front = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        Some(SourceApp {
            guessed: true,
            ..describe(&front)?
        })
    })
}

/// The app that sent the event being handled right now.
fn sender() -> Option<SourceApp> {
    let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent()?;
    // SAFETY: this method takes a four-letter code and returns a descriptor or nil.
    let sender: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![&event, attributeDescriptorForKeyword: SENDER_PID] };
    let pid = sender?.int32Value();
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    describe(&app)
}

fn describe(app: &NSRunningApplication) -> Option<SourceApp> {
    if app.processIdentifier() == std::process::id() as i32 {
        return None;
    }
    let name = app.localizedName().map(|name| name.to_string());
    let bundle = app.bundleURL().and_then(|url| path_of(&url))?;
    Some(SourceApp::from_path(bundle.trim_end_matches('/'), name))
}
