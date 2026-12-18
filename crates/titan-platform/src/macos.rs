use crate::{CursorTracker, OverlayHost, PlatformBackend, ScreenPoint, SelectionWatcher};

/// macOS platform stub.
/// Implementing global selection watching on macOS requires Accessibility permissions
/// (`AXIsProcessTrusted`) and `CGEventTap` + `NSPasteboard` inspection via `objc2`.
#[derive(Debug, Default)]
pub struct MacOsPlatform;

impl OverlayHost for MacOsPlatform {
    fn backend(&self) -> PlatformBackend {
        PlatformBackend::MacOs
    }
}

impl CursorTracker for MacOsPlatform {
    fn global_cursor_position(&self) -> Option<ScreenPoint> {
        None
    }
}

impl SelectionWatcher for MacOsPlatform {
    fn poll_selected_text(&mut self) -> Option<String> {
        None
    }
}
