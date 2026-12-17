//! Windows native platform backend (Win32/.NET PowerShell capture, clipboard, explorer).

use crate::{
    CaptureBackend, CapturedFrame, ClipboardBackend, CredentialStoreBackend, MonitorInfo,
    PlatformError, SystemShellBackend,
};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct WindowsBackend;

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

fn run_ps(script: &str) -> Result<std::process::Output, PlatformError> {
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .output()
        .map_err(|e| PlatformError::Unavailable(e.to_string()))
}

impl CaptureBackend for WindowsBackend {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$screens = [System.Windows.Forms.Screen]::AllScreens | ForEach-Object {
  @{ id=$_.DeviceName; name=$_.DeviceName; x=$_.Bounds.X; y=$_.Bounds.Y; width=$_.Bounds.Width; height=$_.Bounds.Height; primary=$_.Primary }
}
$screens | ConvertTo-Json -Compress
"#;
        if let Ok(out) = run_ps(script) {
            if out.status.success() {
                let raw = String::from_utf8_lossy(&out.stdout);
                let parsed: Result<serde_json::Value, _> = serde_json::from_str(raw.trim());
                if let Ok(val) = parsed {
                    let items = match val {
                        serde_json::Value::Array(a) => a,
                        obj @ serde_json::Value::Object(_) => vec![obj],
                        _ => Vec::new(),
                    };
                    let monitors: Vec<MonitorInfo> = items
                        .into_iter()
                        .map(|m| MonitorInfo {
                            id: m.get("id").and_then(|v| v.as_str()).unwrap_or("DISPLAY1").to_owned(),
                            name: m.get("name").and_then(|v| v.as_str()).unwrap_or("Display").to_owned(),
                            x: m.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            y: m.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            width: m.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32,
                            height: m.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32,
                            scale: 1.0,
                            primary: m.get("primary").and_then(|v| v.as_bool()).unwrap_or(false),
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
        let tmp = temp_capture_path("screen");
        let path_str = tmp.display().to_string().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; \
             $b = [System.Windows.Forms.SystemInformation]::VirtualScreen; \
             $bmp = New-Object System.Drawing.Bitmap($b.Width, $b.Height); \
             $g = [System.Drawing.Graphics]::FromImage($bmp); \
             $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size); \
             $bmp.Save('{path_str}', [System.Drawing.Imaging.ImageFormat]::Png); \
             $g.Dispose(); $bmp.Dispose()"
        );
        let out = run_ps(&script)?;
        if !out.status.success() || !tmp.exists() {
            let _ = std::fs::remove_file(&tmp);
            return crate::headless::HeadlessBackend.capture_screen();
        }
        load_and_remove_png(&tmp)
    }

    fn capture_region(&self, x: i32, y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError> {
        let tmp = temp_capture_path("region");
        let path_str = tmp.display().to_string().replace('\'', "''");
        let w = w.max(1);
        let h = h.max(1);
        let script = format!(
            "Add-Type -AssemblyName System.Drawing; \
             $bmp = New-Object System.Drawing.Bitmap({w}, {h}); \
             $g = [System.Drawing.Graphics]::FromImage($bmp); \
             $g.CopyFromScreen({x}, {y}, 0, 0, $bmp.Size); \
             $bmp.Save('{path_str}', [System.Drawing.Imaging.ImageFormat]::Png); \
             $g.Dispose(); $bmp.Dispose()"
        );
        let out = run_ps(&script)?;
        if !out.status.success() || !tmp.exists() {
            let _ = std::fs::remove_file(&tmp);
            return crate::headless::HeadlessBackend.capture_region(x, y, w, h);
        }
        load_and_remove_png(&tmp)
    }
}

impl ClipboardBackend for WindowsBackend {
    fn set_text(&self, text: &str) -> Result<(), PlatformError> {
        let mut child = Command::new("clip")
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
        let path_str = tmp.display().to_string().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; \
             $img = [System.Drawing.Image]::FromFile('{path_str}'); \
             [System.Windows.Forms.Clipboard]::SetImage($img); $img.Dispose()"
        );
        let _ = run_ps(&script);
        let _ = std::fs::remove_file(&tmp);
        Ok(())
    }
}

impl SystemShellBackend for WindowsBackend {
    fn reveal_in_file_manager(&self, path: &Path) -> Result<(), PlatformError> {
        Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| PlatformError::Io(e.to_string()))?;
        Ok(())
    }

    fn notify(&self, _title: &str, _body: &str) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl CredentialStoreBackend for WindowsBackend {
    fn set_secret(&self, key: &str, secret: &str) -> Result<(), PlatformError> {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("XerahS")
            .join("secrets");
        let _ = std::fs::create_dir_all(&dir);
        let safe_key: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let file = dir.join(format!("{safe_key}.dpapi"));
        let path_str = file.display().to_string().replace('\'', "''");
        let sec_str = secret.replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Security; \
             $bytes = [System.Text.Encoding]::UTF8.GetBytes('{sec_str}'); \
             $enc = [System.Security.Cryptography.ProtectedData]::Protect($bytes, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser); \
             [System.IO.File]::WriteAllBytes('{path_str}', $enc)"
        );
        let out = run_ps(&script)?;
        if out.status.success() {
            Ok(())
        } else {
            Err(PlatformError::PermissionDenied("DPAPI protect failed".to_owned()))
        }
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, PlatformError> {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("XerahS")
            .join("secrets");
        let safe_key: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let file = dir.join(format!("{safe_key}.dpapi"));
        if !file.exists() {
            return Ok(None);
        }
        let path_str = file.display().to_string().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Security; \
             $enc = [System.IO.File]::ReadAllBytes('{path_str}'); \
             $dec = [System.Security.Cryptography.ProtectedData]::Unprotect($enc, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser); \
             [System.Text.Encoding]::UTF8.GetString($dec)"
        );
        let out = run_ps(&script)?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim_end().to_owned();
            Ok((!s.is_empty()).then_some(s))
        } else {
            Ok(None)
        }
    }

    fn delete_secret(&self, key: &str) -> Result<(), PlatformError> {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("XerahS")
            .join("secrets");
        let safe_key: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let _ = std::fs::remove_file(dir.join(format!("{safe_key}.dpapi")));
        Ok(())
    }
}
