//! App icons, as macOS shows them.

use linkrouter_core::icon::png_data_url;
use objc2::AllocAnyThread;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

/// Sharp enough for the picker on a Retina screen.
const SIZE: f64 = 64.0;

/// The icon of an app bundle.
pub fn app_icon_data_url(path: &str) -> Option<String> {
    // For a missing file macOS would give a generic icon.
    if !std::path::Path::new(path).exists() {
        return None;
    }
    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
    let mut rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(SIZE, SIZE));
    // SAFETY: the rectangle is valid for the whole call, and there are no hints.
    let image = unsafe { image.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
    // SAFETY: an empty dictionary has no values of a wrong type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    png_data_url(&png.to_vec())
}
