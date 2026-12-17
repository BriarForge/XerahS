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

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> impl std::process::Termination {
    env_logger::init();
    #[cfg(target_os = "linux")]
    ensure_linux_desktop_entry();
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<xerahs_app::App>()),
        platform::AppOptions {
            title: "XerahS".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "com.xerahs.app".to_owned(),
            size: (1160, 740),
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!(
    "Run this binary on macOS, Windows or Linux; use nsh run for iOS, Android and the web."
);
