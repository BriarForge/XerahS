//! macOS native platform backend (`screencapture`, `pbcopy`, `osascript`, `open`).

use crate::{
    CaptureBackend, CapturedFrame, ClipboardBackend, CredentialStoreBackend, MonitorInfo,
    PlatformError, SystemShellBackend,
};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct MacOsBackend;

fn temp_capture_path(tag: &str) -> PathBuf {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("xerahs-{tag}-{}-{ts}.png", std::process::id()))
}

fn load_and_remove_png(path: &Path) -> Result<CapturedFrame, PlatformError> {
    let bytes = std::fs::read(path).map_err(|e| PlatformError::Io(e.to_string()))?;
    let _ = std::fs::remove_file(path);
    let img = image::load_from_memory(&bytes).map_err(|e| PlatformError::Io(e.to_string()))?;
    let rgba = img.to_rgba8();
    Ok(CapturedFrame {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

impl CaptureBackend for MacOsBackend {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        if let Ok(out) = Command::new("system_profiler")
            .args(["SPDisplaysDataType", "-json"])
            .output()
        {
            if out.status.success() {
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    let mut monitors = Vec::new();
                    if let Some(gpus) = val.get("SPDisplaysDataType").and_then(|v| v.as_array()) {
                        for gpu in gpus {
                            if let Some(displays) =
                                gpu.get("spdisplays_ndrvs").and_then(|v| v.as_array())
                            {
                                for (idx, d) in displays.iter().enumerate() {
                                    let name = d
                                        .get("_name")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("Display")
                                        .to_owned();
                                    let res = d
                                        .get("_spdisplays_pixels")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("1920 x 1080");
                                    let mut parts = res.split('x').map(|s| s.trim().parse::<u32>());
                                    let w = parts.next().and_then(Result::ok).unwrap_or(1920);
                                    let h = parts.next().and_then(Result::ok).unwrap_or(1080);
                                    monitors.push(MonitorInfo {
                                        id: format!("macos-{idx}"),
                                        name,
                                        x: 0,
                                        y: 0,
                                        width: w,
                                        height: h,
                                        scale: 2.0,
                                        primary: monitors.is_empty(),
                                    });
                                }
                            }
                        }
                    }
                    if !monitors.is_empty() {
                        return Ok(monitors);
                    }
                }
            }
        }
        crate::headless::HeadlessBackend.list_monitors()
    }

    fn capture_screen(&self) -> Result<CapturedFrame, PlatformError> {
        let tmp = temp_capture_path("screen");
        let status = Command::new("screencapture")
            .args(["-x", "-t", "png"])
            .arg(&tmp)
            .status()
            .map_err(|e| PlatformError::Unavailable(e.to_string()))?;
        if !status.success() || !tmp.exists() {
            let _ = std::fs::remove_file(&tmp);
            return Err(PlatformError::PermissionDenied(
                "screencapture failed (check Screen Recording permission)".to_owned(),
            ));
        }
        load_and_remove_png(&tmp)
    }

    fn capture_region(&self, x: i32, y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError> {
        let tmp = temp_capture_path("region");
        let rect = format!("{x},{y},{w},{h}");
        let status = Command::new("screencapture")
            .args(["-x", "-t", "png", "-R", &rect])
            .arg(&tmp)
            .status()
            .map_err(|e| PlatformError::Unavailable(e.to_string()))?;
        if !status.success() || !tmp.exists() {
            let _ = std::fs::remove_file(&tmp);
            return crate::headless::HeadlessBackend.capture_region(x, y, w, h);
        }
        load_and_remove_png(&tmp)
    }

    fn capture_interactive_region(&self) -> Result<Option<CapturedFrame>, PlatformError> {
        let tmp = temp_capture_path("interactive");
        let status = Command::new("screencapture")
            .args(["-i", "-x", "-t", "png"])
            .arg(&tmp)
            .status()
            .map_err(|e| PlatformError::Unavailable(e.to_string()))?;
        if !status.success() || !tmp.exists() {
            let _ = std::fs::remove_file(&tmp);
            return Ok(None);
        }
        load_and_remove_png(&tmp).map(Some)
    }

    fn capture_active_window(&self) -> Result<CapturedFrame, PlatformError> {
        let tmp = temp_capture_path("window");
        let status = Command::new("screencapture")
            .args(["-i", "-W", "-x", "-t", "png"])
            .arg(&tmp)
            .status()
            .map_err(|e| PlatformError::Unavailable(e.to_string()))?;
        if !status.success() || !tmp.exists() {
            let _ = std::fs::remove_file(&tmp);
            return self.capture_screen();
        }
        load_and_remove_png(&tmp)
    }
}

impl ClipboardBackend for MacOsBackend {
    fn set_text(&self, text: &str) -> Result<(), PlatformError> {
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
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
        let tmp = temp_capture_path("clip");
        std::fs::write(&tmp, png_bytes).map_err(|e| PlatformError::Io(e.to_string()))?;
        let script = format!(
            "set the clipboard to (read (POSIX file \"{}\") as «class PNGf»)",
            tmp.display()
        );
        let _ = Command::new("osascript").args(["-e", &script]).status();
        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }
}

impl SystemShellBackend for MacOsBackend {
    fn reveal_in_file_manager(&self, path: &Path) -> Result<(), PlatformError> {
        Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map_err(|e| PlatformError::Io(e.to_string()))?;
        Ok(())
    }

    fn notify(&self, title: &str, body: &str) -> Result<(), PlatformError> {
        let safe_title = title.replace('"', "\\\"");
        let safe_body = body.replace('"', "\\\"");
        let script = format!("display notification \"{safe_body}\" with title \"{safe_title}\"");
        let _ = Command::new("osascript").args(["-e", &script]).spawn();
        Ok(())
    }
}

impl CredentialStoreBackend for MacOsBackend {
    fn set_secret(&self, key: &str, secret: &str) -> Result<(), PlatformError> {
        let status = Command::new("security")
            .args([
                "add-generic-password",
                "-U",
                "-s",
                "com.xerahs.app",
                "-a",
                key,
                "-w",
                secret,
            ])
            .status()
            .map_err(|e| PlatformError::Unavailable(e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::PermissionDenied("Keychain store failed".to_owned()))
        }
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, PlatformError> {
        let out = Command::new("security")
            .args(["find-generic-password", "-s", "com.xerahs.app", "-a", key, "-w"])
            .output()
            .map_err(|e| PlatformError::Unavailable(e.to_string()))?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim_end().to_owned();
            Ok((!s.is_empty()).then_some(s))
        } else {
            Ok(None)
        }
    }

    fn delete_secret(&self, key: &str) -> Result<(), PlatformError> {
        let _ = Command::new("security")
            .args(["delete-generic-password", "-s", "com.xerahs.app", "-a", key])
            .status();
        Ok(())
    }
}
