//! OS-native system integrations for XerahS behind testable traits.

pub mod headless;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use thiserror::Error;

/// Platform operation error.
#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("platform capability unavailable: {0}")]
    Unavailable(String),
    #[error("i/o failure: {0}")]
    Io(String),
}

/// Captured RGBA image buffer from a display or region.
#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Display monitor descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub primary: bool,
}

/// System capture backend trait.
pub trait CaptureBackend: Send + Sync {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError>;
    fn capture_screen(&self) -> Result<CapturedFrame, PlatformError>;
    fn capture_region(&self, x: i32, y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError>;

    /// Prompts the user to select a region interactively on screen.
    /// Returns `Ok(None)` when the user cancels selection (e.g., presses Escape).
    fn capture_interactive_region(&self) -> Result<Option<CapturedFrame>, PlatformError> {
        self.capture_screen().map(Some)
    }

    /// Captures the currently focused/active window.
    fn capture_active_window(&self) -> Result<CapturedFrame, PlatformError> {
        self.capture_screen()
    }
}

/// System clipboard backend trait.
pub trait ClipboardBackend: Send + Sync {
    fn set_text(&self, text: &str) -> Result<(), PlatformError>;
    fn set_image_png(&self, png_bytes: &[u8]) -> Result<(), PlatformError>;
}

/// OS shell helpers (reveal file, open URL, notifications).
pub trait SystemShellBackend: Send + Sync {
    fn reveal_in_file_manager(&self, path: &std::path::Path) -> Result<(), PlatformError>;
    fn notify(&self, title: &str, body: &str) -> Result<(), PlatformError>;
}

/// Encodes an RGBA8 buffer into PNG bytes.
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, PlatformError> {
    use image::{ImageBuffer, ImageFormat, Rgba};
    use std::io::Cursor;
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| PlatformError::Io("invalid RGBA buffer dimensions".to_owned()))?;
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| PlatformError::Io(e.to_string()))?;
    Ok(out.into_inner())
}

/// Returns the active OS capture backend (or headless fallback in test environments).
pub fn default_capture_backend() -> Box<dyn CaptureBackend> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("XERAHS_HEADLESS").is_none() {
            return Box::new(linux::LinuxBackend);
        }
    }
    Box::new(headless::HeadlessBackend)
}

/// Returns the active OS clipboard backend (or headless fallback in test environments).
pub fn default_clipboard_backend() -> Box<dyn ClipboardBackend> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("XERAHS_HEADLESS").is_none() {
            return Box::new(linux::LinuxBackend);
        }
    }
    Box::new(headless::HeadlessBackend)
}

/// Returns the active OS shell backend (or headless fallback in test environments).
pub fn default_shell_backend() -> Box<dyn SystemShellBackend> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("XERAHS_HEADLESS").is_none() {
            return Box::new(linux::LinuxBackend);
        }
    }
    Box::new(headless::HeadlessBackend)
}
