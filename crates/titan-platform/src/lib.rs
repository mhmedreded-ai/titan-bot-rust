#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformBackend {
    Windows,
    LinuxX11,
    LinuxWayland,
    MacOs,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenPoint {
    pub x: f64,
    pub y: f64,
}

pub trait CursorTracker: Send + Sync {
    fn global_cursor_position(&self) -> Option<ScreenPoint>;
}

pub trait SelectionWatcher: Send + Sync {
    fn poll_selected_text(&mut self) -> Option<String>;
}

pub trait OverlayHost: Send + Sync {
    fn backend(&self) -> PlatformBackend;
}

#[derive(Debug, Default)]
pub struct SelectionFilter {
    last_emitted: Option<String>,
}

impl SelectionFilter {
    /// Normalizes, validates (2..=600 chars, at least one alphanumeric), and deduplicates selected text.
    pub fn accept(&mut self, raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let clipped: String = trimmed.chars().take(600).collect();
        let char_count = clipped.chars().count();
        if char_count < 2 || !clipped.chars().any(|c| c.is_alphanumeric()) {
            return None;
        }
        if self.last_emitted.as_deref() == Some(clipped.as_str()) {
            return None;
        }
        self.last_emitted = Some(clipped.clone());
        Some(clipped)
    }
}

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "macos")]
pub mod macos;

pub fn detect_backend() -> PlatformBackend {
    #[cfg(target_os = "windows")]
    {
        return PlatformBackend::Windows;
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return PlatformBackend::LinuxWayland;
        }
        if std::env::var_os("DISPLAY").is_some() {
            return PlatformBackend::LinuxX11;
        }
        return PlatformBackend::Unsupported;
    }
    #[cfg(target_os = "macos")]
    {
        return PlatformBackend::MacOs;
    }
    #[allow(unreachable_code)]
    PlatformBackend::Unsupported
}

pub fn create_cursor_tracker() -> Box<dyn CursorTracker> {
    #[cfg(target_os = "windows")]
    {
        return Box::new(windows::WindowsPlatform);
    }
    #[cfg(target_os = "linux")]
    {
        return linux::create_linux_cursor_tracker();
    }
    #[cfg(target_os = "macos")]
    {
        return Box::new(macos::MacOsPlatform);
    }
    #[allow(unreachable_code)]
    Box::new(NullCursorTracker)
}

pub fn create_selection_watcher() -> Box<dyn SelectionWatcher> {
    #[cfg(target_os = "windows")]
    {
        return Box::new(windows::WindowsSelectionWatcher::new());
    }
    #[cfg(target_os = "linux")]
    {
        return linux::create_linux_selection_watcher();
    }
    #[cfg(target_os = "macos")]
    {
        return Box::new(macos::MacOsPlatform);
    }
    #[allow(unreachable_code)]
    Box::new(NullSelectionWatcher)
}

#[derive(Debug, Default)]
pub struct NullCursorTracker;

impl CursorTracker for NullCursorTracker {
    fn global_cursor_position(&self) -> Option<ScreenPoint> {
        None
    }
}

#[derive(Debug, Default)]
pub struct NullSelectionWatcher;

impl SelectionWatcher for NullSelectionWatcher {
    fn poll_selected_text(&mut self) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_backend_returns_known_variant() {
        let backend = detect_backend();
        assert!(matches!(
            backend,
            PlatformBackend::Windows
                | PlatformBackend::LinuxX11
                | PlatformBackend::LinuxWayland
                | PlatformBackend::MacOs
                | PlatformBackend::Unsupported
        ));
    }

    #[test]
    fn test_selection_filter_dedup_and_bounds() {
        let mut f = SelectionFilter::default();
        assert_eq!(f.accept("   "), None);
        assert_eq!(f.accept("a"), None);
        assert_eq!(f.accept("...!!"), None);

        assert_eq!(f.accept("  Hello Rust  "), Some("Hello Rust".into()));
        // Duplicate ignored
        assert_eq!(f.accept("Hello Rust"), None);
        // Arabic accepted
        assert_eq!(f.accept("أهلاً يا تايتان"), Some("أهلاً يا تايتان".into()));

        // Clamped to 600 chars
        let long: String = "x".repeat(750);
        let out = f.accept(&long).expect("long accepted");
        assert_eq!(out.chars().count(), 600);
    }
}
