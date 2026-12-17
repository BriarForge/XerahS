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
