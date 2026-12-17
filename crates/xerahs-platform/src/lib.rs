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

/// Focused monitor logical geometry + live cursor position relative to that monitor.
#[derive(Debug, Clone, Copy)]
pub struct OverlaySeed {
    pub monitor_width: f32,
    pub monitor_height: f32,
    pub pointer_x: f32,
    pub pointer_y: f32,
}

/// System capture backend trait.
pub trait CaptureBackend: Send + Sync {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError>;
    fn capture_screen(&self) -> Result<CapturedFrame, PlatformError>;
    fn capture_region(&self, x: i32, y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError>;

    /// Fast focused monitor size + live pointer position so the region overlay crosshair
    /// appears directly under the cursor on frame 1 before any mouse movement.
    fn focused_overlay_seed(&self) -> Option<OverlaySeed> {
        None
    }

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

/// OS secret/credential storage trait (`CORE-013`, `ROOT-SECURITY-001`).
/// Secrets are never written in plaintext to settings JSON.
pub trait CredentialStoreBackend: Send + Sync {
    fn set_secret(&self, key: &str, secret: &str) -> Result<(), PlatformError>;
    fn get_secret(&self, key: &str) -> Result<Option<String>, PlatformError>;
    fn delete_secret(&self, key: &str) -> Result<(), PlatformError>;
}

/// Returns the active OS credential store backend (or in-memory headless backend in tests).
pub fn default_credential_backend() -> Box<dyn CredentialStoreBackend> {
    if std::env::var_os("XERAHS_HEADLESS").is_none() {
        #[cfg(target_os = "linux")]
        return Box::new(linux::LinuxBackend);
        #[cfg(target_os = "macos")]
        return Box::new(macos::MacOsBackend);
        #[cfg(target_os = "windows")]
        return Box::new(windows::WindowsBackend);
    }
    Box::new(headless::HeadlessBackend)
}

/// Encodes an RGBA8 buffer into PNG bytes.
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, PlatformError> {
    encode_image_rgba(width, height, rgba, "png")
}

/// Encodes an RGBA8 buffer into `png`, `jpg`/`jpeg`, `webp`, or `bmp` bytes.
pub fn encode_image_rgba(
    width: u32,
    height: u32,
    rgba: &[u8],
    format: &str,
) -> Result<Vec<u8>, PlatformError> {
    use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba};
    use std::io::Cursor;
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_raw(width, height, rgba.to_vec())
        .ok_or_else(|| PlatformError::Io("invalid RGBA buffer dimensions".to_owned()))?;
    let mut out = Cursor::new(Vec::new());
    match format.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => {
            DynamicImage::ImageRgba8(img)
                .to_rgb8()
                .write_to(&mut out, ImageFormat::Jpeg)
                .map_err(|e| PlatformError::Io(e.to_string()))?;
        }
        "webp" => {
            img.write_to(&mut out, ImageFormat::WebP)
                .map_err(|e| PlatformError::Io(e.to_string()))?;
        }
        "bmp" => {
            img.write_to(&mut out, ImageFormat::Bmp)
                .map_err(|e| PlatformError::Io(e.to_string()))?;
        }
        _ => {
            img.write_to(&mut out, ImageFormat::Png)
                .map_err(|e| PlatformError::Io(e.to_string()))?;
        }
    }
    Ok(out.into_inner())
}

fn new_background_command(program: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// Uploads file bytes to `img.fish` (`POST https://img.fish/up`) and returns the public link URL.
pub fn upload_imgfish(
    cfg: &xerahs_core::uploads::ImgFishConfig,
    filename: &str,
    bytes: &[u8],
) -> Result<String, PlatformError> {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return Ok(format!("https://img.fish/headless-{filename}"));
    }
    let len = cfg.file_id_length.clamp(8, 32);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("xerahs-if-{}-{ts}.bin", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| PlatformError::Io(e.to_string()))?;

    let mut cmd = new_background_command("curl");
    cmd.args([
        "-sS",
        "--fail-with-body",
        "-X",
        "POST",
        "-H",
        "Accept: application/json",
    ]);
    if !cfg.api_key.trim().is_empty() {
        cmd.args(["-H", &format!("x-api-key: {}", cfg.api_key.trim())]);
    }
    cmd.args([
        "-F",
        &format!("length={len}"),
        "-F",
        &format!("file=@{};filename={filename}", tmp.display()),
        "https://img.fish/up",
    ]);

    let out = cmd.output();
    let _ = std::fs::remove_file(&tmp);

    let out = out.map_err(|e| PlatformError::Unavailable(format!("curl unavailable: {e}")))?;
    let body = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        let err_msg = String::from_utf8_lossy(&out.stderr);
        return Err(PlatformError::Io(format!(
            "img.fish HTTP failure: {} {}",
            body.trim(),
            err_msg.trim()
        )));
    }
    let val: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| PlatformError::Io(format!("invalid img.fish JSON: {e}")))?;
    if let Some(err) = val.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
        return Err(PlatformError::Io(format!("img.fish error: {err}")));
    }
    val.get("link")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| PlatformError::Io("img.fish response missing 'link'".to_owned()))
}

/// Uploads file bytes to Amazon S3 (or S3-compatible service) via AWS SigV4 `PUT`
/// and returns the public URL (respecting `CustomDomain` / `UseCustomCNAME`).
pub fn upload_amazon_s3(
    cfg: &xerahs_core::uploads::AmazonS3Config,
    filename: &str,
    content_type: &str,
    bytes: &[u8],
) -> Result<String, PlatformError> {
    let key = xerahs_core::uploads::build_s3_object_key(cfg, filename, chrono::Local::now());
    let signed = xerahs_core::uploads::sign_s3_put_request(
        cfg,
        &key,
        content_type,
        bytes,
        chrono::Utc::now(),
    )
    .map_err(PlatformError::PermissionDenied)?;

    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return Ok(signed.public_url);
    }

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("xerahs-s3-{}-{ts}.bin", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| PlatformError::Io(e.to_string()))?;

    let mut cmd = new_background_command("curl");
    cmd.args(["-sS", "--fail-with-body", "-X", "PUT"]);
    for (k, v) in &signed.headers {
        cmd.args(["-H", &format!("{k}: {v}")]);
    }
    cmd.args(["--data-binary", &format!("@{}", tmp.display()), &signed.request_url]);

    let out = cmd.output();
    let _ = std::fs::remove_file(&tmp);

    let out = out.map_err(|e| PlatformError::Unavailable(format!("curl unavailable: {e}")))?;
    if !out.status.success() {
        let body = String::from_utf8_lossy(&out.stdout);
        let err_msg = String::from_utf8_lossy(&out.stderr);
        return Err(PlatformError::Io(format!(
            "Amazon S3 PUT failed: {} {}",
            body.trim(),
            err_msg.trim()
        )));
    }
    Ok(signed.public_url)
}

/// Uploads file bytes using any configured [`UploadDestination`] (`imgfish`, `s3`, or `sxcu`).
pub fn upload_to_destination(
    dest: &xerahs_core::uploads::UploadDestination,
    filename: &str,
    content_type: &str,
    bytes: &[u8],
) -> Result<String, PlatformError> {
    if let Some(ref s3) = dest.amazon_s3 {
        if dest.kind == "s3" {
            return upload_amazon_s3(s3, filename, content_type, bytes);
        }
    }
    if let Some(ref imf) = dest.img_fish {
        if dest.kind == "imgfish" {
            return upload_imgfish(imf, filename, bytes);
        }
    }
    if let Some(ref sxcu) = dest.sxcu {
        return upload_sxcu(sxcu, filename, bytes);
    }
    Err(PlatformError::Unavailable(format!(
        "destination '{}' ({}) is not a remote uploader",
        dest.name, dest.kind
    )))
}

/// Uploads file bytes using a validated ShareX `.sxcu` custom uploader config
/// and extracts the resulting URL via `extract_sxcu_url`.
pub fn upload_sxcu(
    cfg: &xerahs_core::uploads::CustomUploaderConfig,
    filename: &str,
    bytes: &[u8],
) -> Result<String, PlatformError> {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return Ok(format!("https://headless.invalid/{filename}"));
    }
    let url = cfg.request_url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(PlatformError::PermissionDenied(
            "RequestURL must use http:// or https://".to_owned(),
        ));
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("xerahs-up-{}-{ts}.bin", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| PlatformError::Io(e.to_string()))?;

    let mut cmd = new_background_command("curl");
    cmd.args(["-sS", "--fail-with-body", "-X", cfg.request_method.as_str()]);
    for (k, v) in &cfg.headers {
        cmd.args(["-H", &format!("{k}: {v}")]);
    }
    if cfg.body.eq_ignore_ascii_case("Binary") {
        cmd.args(["--data-binary", &format!("@{}", tmp.display())]);
    } else {
        for (k, v) in &cfg.arguments {
            cmd.args(["-F", &format!("{k}={v}")]);
        }
        let field = if cfg.file_form_name.trim().is_empty() {
            "file"
        } else {
            cfg.file_form_name.trim()
        };
        cmd.args([
            "-F",
            &format!("{field}=@{};filename={filename}", tmp.display()),
        ]);
    }
    cmd.arg(url);

    let out = cmd.output();
    let _ = std::fs::remove_file(&tmp);

    let out = out.map_err(|e| PlatformError::Unavailable(format!("curl unavailable: {e}")))?;
    let body = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        let err_msg = String::from_utf8_lossy(&out.stderr);
        return Err(PlatformError::Io(format!(
            "upload HTTP failure: {} {}",
            body.trim(),
            err_msg.trim()
        )));
    }
    xerahs_core::uploads::extract_sxcu_url(&cfg.url_template, &body)
        .ok_or_else(|| PlatformError::Io("upload succeeded but URL template matched nothing".to_owned()))
}

use std::sync::Mutex;

static ACTIVE_RECORDER: Mutex<Option<(std::process::Child, std::path::PathBuf)>> = Mutex::new(None);

/// Starts a native screen recording to `output_path` (`wf-recorder` on Wayland,
/// `screencapture -v` on macOS, `ffmpeg` on Windows).
pub fn start_screen_recording(output_path: &std::path::Path) -> Result<(), PlatformError> {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return Ok(());
    }
    if let Some(parent) = output_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut guard = ACTIVE_RECORDER.lock().unwrap();
    if guard.is_some() {
        return Err(PlatformError::Unavailable("recording already active".to_owned()));
    }
    #[cfg(target_os = "linux")]
    let child = std::process::Command::new("wf-recorder")
        .args(["-f"])
        .arg(output_path)
        .spawn()
        .or_else(|_| {
            std::process::Command::new("gpu-screen-recorder")
                .args(["-w", "screen", "-f", "60", "-o"])
                .arg(output_path)
                .spawn()
        })
        .map_err(|e| PlatformError::Unavailable(format!("no Wayland recorder (wf-recorder): {e}")))?;

    #[cfg(target_os = "macos")]
    let child = std::process::Command::new("screencapture")
        .args(["-v"])
        .arg(output_path)
        .spawn()
        .map_err(|e| PlatformError::Unavailable(e.to_string()))?;

    #[cfg(target_os = "windows")]
    let child = new_background_command("ffmpeg")
        .args(["-y", "-f", "gdigrab", "-framerate", "30", "-i", "desktop"])
        .arg(output_path)
        .spawn()
        .map_err(|e| PlatformError::Unavailable(e.to_string()))?;

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    return Err(PlatformError::Unavailable("unsupported target".to_owned()));

    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    {
        *guard = Some((child, output_path.to_path_buf()));
        Ok(())
    }
}

/// Stops the active screen recording and returns the saved file path.
pub fn stop_screen_recording() -> Result<Option<std::path::PathBuf>, PlatformError> {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return Ok(None);
    }
    let mut guard = ACTIVE_RECORDER.lock().unwrap();
    let Some((mut child, path)) = guard.take() else {
        return Ok(None);
    };
    #[cfg(unix)]
    {
        let _ = std::process::Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status();
    }
    #[cfg(not(unix))]
    {
        let _ = child.kill();
    }
    let _ = child.wait();
    Ok(Some(path))
}

/// Runs OCR on PNG image bytes via `tesseract` (`EU-004` recognition dependency gate).
pub fn run_ocr_png(png_bytes: &[u8]) -> Result<String, PlatformError> {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return Ok("XerahS OCR headless text".to_owned());
    }
    let mut child = new_background_command("tesseract")
        .args(["stdin", "stdout", "--psm", "3"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            PlatformError::Unavailable(format!(
                "OCR engine 'tesseract' not installed ({e})"
            ))
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(png_bytes);
    }
    let out = child
        .wait_with_output()
        .map_err(|e| PlatformError::Io(e.to_string()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(PlatformError::Io(
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        ))
    }
}

/// Returns the active OS capture backend (or headless fallback in test environments).
pub fn default_capture_backend() -> Box<dyn CaptureBackend> {
    if std::env::var_os("XERAHS_HEADLESS").is_none() {
        #[cfg(target_os = "linux")]
        return Box::new(linux::LinuxBackend);
        #[cfg(target_os = "macos")]
        return Box::new(macos::MacOsBackend);
        #[cfg(target_os = "windows")]
        return Box::new(windows::WindowsBackend);
    }
    Box::new(headless::HeadlessBackend)
}

/// Returns the active OS clipboard backend (or headless fallback in test environments).
pub fn default_clipboard_backend() -> Box<dyn ClipboardBackend> {
    if std::env::var_os("XERAHS_HEADLESS").is_none() {
        #[cfg(target_os = "linux")]
        return Box::new(linux::LinuxBackend);
        #[cfg(target_os = "macos")]
        return Box::new(macos::MacOsBackend);
        #[cfg(target_os = "windows")]
        return Box::new(windows::WindowsBackend);
    }
    Box::new(headless::HeadlessBackend)
}

/// Returns the active OS shell backend (or headless fallback in test environments).
pub fn default_shell_backend() -> Box<dyn SystemShellBackend> {
    if std::env::var_os("XERAHS_HEADLESS").is_none() {
        #[cfg(target_os = "linux")]
        return Box::new(linux::LinuxBackend);
        #[cfg(target_os = "macos")]
        return Box::new(macos::MacOsBackend);
        #[cfg(target_os = "windows")]
        return Box::new(windows::WindowsBackend);
    }
    Box::new(headless::HeadlessBackend)
}
