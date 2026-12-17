//! Linux native platform backend (Wayland/Hyprland/XDG Portal + wl-copy + xdg-open).

use crate::{
    CaptureBackend, CapturedFrame, ClipboardBackend, CredentialStoreBackend, MonitorInfo,
    PlatformError, SystemShellBackend,
};
use std::path::Path;
use std::process::Command;

pub struct LinuxBackend;

impl CaptureBackend for LinuxBackend {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        if let Ok(out) = Command::new("hyprctl").args(["monitors", "-j"]).output() {
            if out.status.success() {
                if let Ok(arr) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout) {
                    let monitors: Vec<MonitorInfo> = arr
                        .into_iter()
                        .enumerate()
                        .map(|(idx, m)| MonitorInfo {
                            id: m.get("name").and_then(|v| v.as_str()).unwrap_or("DP-1").to_owned(),
                            name: m.get("description").and_then(|v| v.as_str()).unwrap_or("Display").to_owned(),
                            x: m.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            y: m.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            width: m.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32,
                            height: m.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32,
                            scale: m.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0),
                            primary: idx == 0,
                        })
                        .collect();
                    if !monitors.is_empty() {
                        return Ok(monitors);
                    }
                }
            }
        }
        crate::headless::HeadlessBackend.list_monitors()
    }

    fn capture_screen(&self) -> Result<CapturedFrame, PlatformError> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            if let Ok(out) = Command::new("grim").arg("-").output() {
                if out.status.success() && !out.stdout.is_empty() {
                    if let Ok(img) = image::load_from_memory(&out.stdout) {
                        let rgba = img.to_rgba8();
                        return Ok(CapturedFrame {
                            width: rgba.width(),
                            height: rgba.height(),
                            rgba: rgba.into_raw(),
                        });
                    }
                }
            }
        }
        crate::headless::HeadlessBackend.capture_screen()
    }

    fn capture_region(&self, x: i32, y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            let geom = format!("{x},{y} {w}x{h}");
            if let Ok(out) = Command::new("grim").args(["-g", &geom, "-"]).output() {
                if out.status.success() && !out.stdout.is_empty() {
                    if let Ok(img) = image::load_from_memory(&out.stdout) {
                        let rgba = img.to_rgba8();
                        return Ok(CapturedFrame {
                            width: rgba.width(),
                            height: rgba.height(),
                            rgba: rgba.into_raw(),
                        });
                    }
                }
            }
        }
        crate::headless::HeadlessBackend.capture_region(x, y, w, h)
    }

    fn capture_interactive_region(&self) -> Result<Option<CapturedFrame>, PlatformError> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            if let Ok(slurp_out) = Command::new("slurp").output() {
                if !slurp_out.status.success() {
                    // User cancelled selection (e.g. Escape)
                    return Ok(None);
                }
                let geom = String::from_utf8_lossy(&slurp_out.stdout).trim().to_owned();
                if !geom.is_empty() {
                    if let Ok(out) = Command::new("grim").args(["-g", &geom, "-"]).output() {
                        if out.status.success() && !out.stdout.is_empty() {
                            if let Ok(img) = image::load_from_memory(&out.stdout) {
                                let rgba = img.to_rgba8();
                                return Ok(Some(CapturedFrame {
                                    width: rgba.width(),
                                    height: rgba.height(),
                                    rgba: rgba.into_raw(),
                                }));
                            }
                        }
                    }
                }
            }
        }
        self.capture_screen().map(Some)
    }

    fn capture_active_window(&self) -> Result<CapturedFrame, PlatformError> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            if let Ok(out) = Command::new("hyprctl").args(["activewindow", "-j"]).output() {
                if out.status.success() {
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                        let at = val.get("at").and_then(|v| v.as_array());
                        let size = val.get("size").and_then(|v| v.as_array());
                        if let (Some(at), Some(size)) = (at, size) {
                            let x = at.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                            let y = at.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                            let w = size.first().and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                            let h = size.get(1).and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                            if w > 0 && h > 0 {
                                return self.capture_region(x, y, w, h);
                            }
                        }
                    }
                }
            }
        }
        self.capture_screen()
    }
}

impl ClipboardBackend for LinuxBackend {
    fn set_text(&self, text: &str) -> Result<(), PlatformError> {
        let mut child = Command::new("wl-copy")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| PlatformError::Unavailable(e.to_string()))?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
        Ok(())
    }

    fn set_image_png(&self, png_bytes: &[u8]) -> Result<(), PlatformError> {
        let mut child = Command::new("wl-copy")
            .args(["--type", "image/png"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| PlatformError::Unavailable(e.to_string()))?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(png_bytes);
        }
        let _ = child.wait();
        Ok(())
    }
}

impl SystemShellBackend for LinuxBackend {
    fn reveal_in_file_manager(&self, path: &Path) -> Result<(), PlatformError> {
        let parent = path.parent().unwrap_or(path);
        Command::new("xdg-open")
            .arg(parent)
            .spawn()
            .map_err(|e| PlatformError::Io(e.to_string()))?;
        Ok(())
    }

    fn notify(&self, title: &str, body: &str) -> Result<(), PlatformError> {
        let _ = Command::new("notify-send").args([title, body]).spawn();
        Ok(())
    }
}

impl CredentialStoreBackend for LinuxBackend {
    fn set_secret(&self, key: &str, secret: &str) -> Result<(), PlatformError> {
        let mut child = Command::new("secret-tool")
            .args([
                "store",
                "--label",
                &format!("XerahS ({key})"),
                "service",
                "com.xerahs.app",
                "account",
                key,
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| PlatformError::Unavailable(format!("secret-tool unavailable: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(secret.as_bytes());
        }
        let status = child.wait().map_err(|e| PlatformError::Io(e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::PermissionDenied(
                "Secret Service store failed".to_owned(),
            ))
        }
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, PlatformError> {
        let out = Command::new("secret-tool")
            .args(["lookup", "service", "com.xerahs.app", "account", key])
            .output()
            .map_err(|e| PlatformError::Unavailable(format!("secret-tool unavailable: {e}")))?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim_end().to_owned();
            Ok((!s.is_empty()).then_some(s))
        } else {
            Ok(None)
        }
    }

    fn delete_secret(&self, key: &str) -> Result<(), PlatformError> {
        let _ = Command::new("secret-tool")
            .args(["clear", "service", "com.xerahs.app", "account", key])
            .status();
        Ok(())
    }
}
