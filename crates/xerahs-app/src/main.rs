//! Runs XerahS directly on the machine's native NSH backend (`cargo run`).

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

#[cfg(target_os = "linux")]
fn ensure_linux_desktop_entry() {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return;
    }
    let system_path = std::path::Path::new("/usr/share/applications/com.xerahs.app.desktop");
    if system_path.exists() {
        return;
    }
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
        });
    let Some(data_home) = data_home else {
        return;
    };
    let apps_dir = data_home.join("applications");
    let desktop_file = apps_dir.join("com.xerahs.app.desktop");
    if desktop_file.exists() {
        return;
    }
    let exec = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "xerahs-app".to_owned());
    let contents = format!(
        "[Desktop Entry]\nType=Application\nName=XerahS\nComment=Screen capture, annotation, and sharing\nExec=\"{exec}\"\nTerminal=false\nCategories=Utility;Graphics;\nStartupWMClass=com.xerahs.app\n"
    );
    if std::fs::create_dir_all(&apps_dir).is_ok() {
        if let Err(err) = std::fs::write(&desktop_file, contents) {
            log::warn!("failed to write {}: {err}", desktop_file.display());
        }
    }
}

/// Handles headless CLI subcommands (`INTERFACE-CATALOG-001`).
/// Returns `Some(exit_code)` if a CLI action completed and the GUI should not start.
fn try_handle_cli() -> Option<std::process::ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first()?.as_str();
    match first {
        "-V" | "--version" => {
            println!("XerahS {} (Native Shell · Contract 0.4.6)", env!("CARGO_PKG_VERSION"));
            Some(std::process::ExitCode::SUCCESS)
        }
        "-h" | "--help" => {
            println!("XerahS — Native screen capture, annotation, and sharing");
            println!("Usage: xerahs [OPTIONS]");
            println!("  --capture-region [OUT.png]   Interactive region capture");
            println!("  --capture-screen [OUT.png]   Full screen capture");
            println!("  --capture-window [OUT.png]   Active window capture");
            println!("  -V, --version                Print version");
            println!("  -h, --help                   Print help");
            Some(std::process::ExitCode::SUCCESS)
        }
        "--capture-region" | "--capture-screen" | "--capture-window" => {
            let backend = xerahs_platform::default_capture_backend();
            let frame = match first {
                "--capture-region" => match backend.capture_interactive_region() {
                    Ok(Some(f)) => Some(f),
                    Ok(None) => return Some(std::process::ExitCode::SUCCESS),
                    Err(e) => {
                        eprintln!("capture failed: {e}");
                        return Some(std::process::ExitCode::FAILURE);
                    }
                },
                "--capture-window" => backend.capture_active_window().ok(),
                _ => backend.capture_screen().ok(),
            };
            let Some(f) = frame else {
                eprintln!("capture returned no frame");
                return Some(std::process::ExitCode::FAILURE);
            };
            let Ok(png) = xerahs_platform::encode_png_rgba(f.width, f.height, &f.rgba) else {
                eprintln!("PNG encoding failed");
                return Some(std::process::ExitCode::FAILURE);
            };
            let _ = xerahs_platform::default_clipboard_backend().set_image_png(&png);
            if let Some(out) = args.get(1) {
                if let Err(e) = std::fs::write(out, &png) {
                    eprintln!("failed to write {out}: {e}");
                    return Some(std::process::ExitCode::FAILURE);
                }
                println!("Saved {}x{} capture to {out}", f.width, f.height);
            } else {
                println!("Captured {}x{} and copied to clipboard", f.width, f.height);
            }
            Some(std::process::ExitCode::SUCCESS)
        }
        _ => None,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> std::process::ExitCode {
    env_logger::init();
    if let Some(code) = try_handle_cli() {
        return code;
    }
    #[cfg(target_os = "linux")]
    ensure_linux_desktop_entry();
    let _ = platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<xerahs_app::App>()),
        platform::AppOptions {
            title: "XerahS".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "com.xerahs.app".to_owned(),
            size: (1160, 740),
            ..Default::default()
        },
    );
    std::process::ExitCode::SUCCESS
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!(
    "Run this binary on macOS, Windows or Linux; use nsh run for iOS, Android and the web."
);
