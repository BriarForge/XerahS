//! Linux native platform backend (Wayland wlr-screencopy wl_shm + Hyprland Unix IPC + wl-copy).

use crate::{
    CaptureBackend, CapturedFrame, ClipboardBackend, CredentialStoreBackend, MonitorInfo,
    OverlaySeed, PlatformError, SystemShellBackend,
};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub struct LinuxBackend;

/// Sub-millisecond Hyprland IPC directly over `$XDG_RUNTIME_DIR/hypr/$SIG/.socket.sock`
/// (zero `hyprctl` process spawn).
fn hypr_ipc(cmd: &str) -> Option<String> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let runtime = std::env::var("XDG_RUNTIME_DIR").ok()?;
    let sock_path = PathBuf::from(&runtime)
        .join("hypr")
        .join(&sig)
        .join(".socket.sock");
    let mut stream = UnixStream::connect(&sock_path).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(120)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(120)));
    stream.write_all(cmd.as_bytes()).ok()?;
    let mut out = String::new();
    stream.read_to_string(&mut out).ok()?;
    Some(out)
}

#[derive(Debug, Clone)]
struct FocusedMonitor {
    name: String,
    x: f32,
    y: f32,
    logical_width: f32,
    logical_height: f32,
}

fn hypr_focused_monitor() -> Option<FocusedMonitor> {
    let raw = hypr_ipc("j/monitors")?;
    let arr: Vec<serde_json::Value> = serde_json::from_str(&raw).ok()?;
    let m = arr
        .iter()
        .find(|m| m.get("focused").and_then(|v| v.as_bool()) == Some(true))
        .or_else(|| arr.first())?;
    let name = m.get("name")?.as_str()?.to_owned();
    let x = m.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let y = m.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let pw = m.get("width").and_then(|v| v.as_f64()).unwrap_or(1920.0) as f32;
    let ph = m.get("height").and_then(|v| v.as_f64()).unwrap_or(1080.0) as f32;
    let scale = m.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0).max(0.1) as f32;
    let transform = m.get("transform").and_then(|v| v.as_i64()).unwrap_or(0);
    let (lw, lh) = if matches!(transform, 1 | 3 | 5 | 7) {
        (ph / scale, pw / scale)
    } else {
        (pw / scale, ph / scale)
    };
    Some(FocusedMonitor {
        name,
        x,
        y,
        logical_width: lw,
        logical_height: lh,
    })
}

/// Fast zero-PNG in-process Wayland `wlr-screencopy-unstable-v1` capture into `wl_shm` mmap
/// (~10–25 ms on Hyprland/Sway vs ~460 ms for `grim -` PNG roundtrip).
fn capture_wayland_shm(preferred_output: Option<&str>) -> Option<CapturedFrame> {
    let conn = libwayshot_xcap::WayshotConnection::new().ok()?;
    let outputs = conn.get_all_outputs();
    let output = preferred_output
        .and_then(|name| outputs.iter().find(|o| o.name == name))
        .or_else(|| outputs.first())?
        .clone();
    let mut copies = conn.capture_frame_copies(&[(output, None)], false).ok()?;
    let (copy, _guard, _) = copies.pop()?;
    let mut rgba = image::DynamicImage::try_from(&copy).ok()?.into_rgba8();
    // Wayland XRGB/XBGR formats may leave the alpha channel unset; force opaque 255.
    for px in rgba.pixels_mut() {
        px.0[3] = 255;
    }
    Some(CapturedFrame {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// Fast uncompressed PPM parser for `grim -t ppm` fallback (~5× faster than PNG).
fn parse_ppm_p6_to_rgba(bytes: &[u8]) -> Option<CapturedFrame> {
    if !bytes.starts_with(b"P6") {
        return None;
    }
    let mut i = 2usize;
    let mut tokens = [0u32; 3];
    let mut tok_idx = 0usize;
    while tok_idx < 3 {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if start == i {
            return None;
        }
        tokens[tok_idx] = std::str::from_utf8(&bytes[start..i]).ok()?.parse().ok()?;
        tok_idx += 1;
    }
    // Single whitespace byte after maxval
    if i >= bytes.len() || !bytes[i].is_ascii_whitespace() {
        return None;
    }
    i += 1;
    let (w, h, maxval) = (tokens[0], tokens[1], tokens[2]);
    if w == 0 || h == 0 || maxval != 255 {
        return None;
    }
    let rgb = &bytes[i..];
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(3)?;
    if rgb.len() < expected {
        return None;
    }
    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for chunk in rgb[..expected].chunks_exact(3) {
        rgba.push(chunk[0]);
        rgba.push(chunk[1]);
        rgba.push(chunk[2]);
        rgba.push(255);
    }
    Some(CapturedFrame {
        width: w,
        height: h,
        rgba,
    })
}

impl CaptureBackend for LinuxBackend {
    fn focused_overlay_seed(&self) -> Option<OverlaySeed> {
        let mon = hypr_focused_monitor()?;
        let (px, py) = hypr_ipc("j/cursorpos")
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .map(|v| {
                let cx = v.get("x").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;
                let cy = v.get("y").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;
                (
                    (cx - mon.x).clamp(0.0, mon.logical_width),
                    (cy - mon.y).clamp(0.0, mon.logical_height),
                )
            })
            .unwrap_or((mon.logical_width * 0.5, mon.logical_height * 0.5));
        Some(OverlaySeed {
            monitor_width: mon.logical_width,
            monitor_height: mon.logical_height,
            pointer_x: px,
            pointer_y: py,
        })
    }

    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        if let Some(raw) = hypr_ipc("j/monitors") {
            if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
                let monitors: Vec<MonitorInfo> = arr
                    .into_iter()
                    .enumerate()
                    .map(|(idx, m)| MonitorInfo {
                        id: m.get("name").and_then(|v| v.as_str()).unwrap_or("DP-1").to_owned(),
                        name: m
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Display")
                            .to_owned(),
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
        crate::headless::HeadlessBackend.list_monitors()
    }

    fn capture_screen(&self) -> Result<CapturedFrame, PlatformError> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            let focused_name = hypr_focused_monitor().map(|m| m.name);

            // 1. Fast path (~10–25 ms): in-process Wayland wlr-screencopy straight into wl_shm.
            if let Some(frame) = capture_wayland_shm(focused_name.as_deref()) {
                return Ok(frame);
            }

            // 2. Fallback (~40–80 ms): uncompressed PPM via grim (avoids ~400 ms PNG encode/decode).
            let mut cmd = Command::new("grim");
            cmd.args(["-t", "ppm"]);
            if let Some(ref out_name) = focused_name {
                cmd.args(["-o", out_name]);
            }
            cmd.arg("-");
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    if let Some(frame) = parse_ppm_p6_to_rgba(&out.stdout) {
                        return Ok(frame);
                    }
                }
            }
        }
        crate::headless::HeadlessBackend.capture_screen()
    }

    fn capture_region(&self, x: i32, y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            // Fast path (~10–25 ms): if (x, y) matches a full Hyprland monitor, grab that output
            // directly into wl_shm via wlr-screencopy (zero subprocess, zero PNG roundtrip).
            if let Some(raw) = hypr_ipc("j/monitors") {
                if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
                    if let Some(name) = arr.iter().find_map(|m| {
                        let mx = m.get("x").and_then(|v| v.as_i64())? as i32;
                        let my = m.get("y").and_then(|v| v.as_i64())? as i32;
                        let mw = m.get("width").and_then(|v| v.as_u64())? as u32;
                        let mh = m.get("height").and_then(|v| v.as_u64())? as u32;
                        if (mx - x).abs() <= 2 && (my - y).abs() <= 2 && mw.abs_diff(w) <= 2 && mh.abs_diff(h) <= 2 {
                            m.get("name").and_then(|v| v.as_str()).map(ToOwned::to_owned)
                        } else {
                            None
                        }
                    }) {
                        if let Some(frame) = capture_wayland_shm(Some(&name)) {
                            return Ok(frame);
                        }
                    }
                }
            }

            // Fast raw PPM fallback for arbitrary sub-regions (avoids PNG encode/decode).
            let geom = format!("{x},{y} {w}x{h}");
            if let Ok(out) = Command::new("grim").args(["-t", "ppm", "-g", &geom, "-"]).output() {
                if out.status.success() {
                    if let Some(frame) = parse_ppm_p6_to_rgba(&out.stdout) {
                        return Ok(frame);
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
