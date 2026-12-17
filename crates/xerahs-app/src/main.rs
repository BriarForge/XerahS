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
        "[Desktop Entry]\nType=Application\nName=XerahS\nComment=Screen capture, annotation, and sharing\nExec=\"{exec}\"\nIcon=com.xerahs.app\nTerminal=false\nCategories=Utility;Graphics;\nStartupWMClass=com.xerahs.app\n"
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
            println!("  --mcp                        Start MCP stdio JSON-RPC 2.0 server");
            println!("  -V, --version                Print version");
            println!("  -h, --help                   Print help");
            Some(std::process::ExitCode::SUCCESS)
        }
        "--mcp" => Some(run_mcp_stdio()),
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

/// Minimal standards-compliant MCP stdio JSON-RPC 2.0 server (`INTERFACE-CATALOG-001`).
fn run_mcp_stdio() -> std::process::ExitCode {
    use serde_json::{Value, json};
    use std::io::{BufRead, Write};

    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let result = match method {
            "initialize" => json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "xerahs-mcp", "version": env!("CARGO_PKG_VERSION") }
            }),
            "tools/list" => json!({
                "tools": [
                    {
                        "name": "list_monitors",
                        "description": "List connected display monitors",
                        "inputSchema": { "type": "object", "properties": {} }
                    },
                    {
                        "name": "capture_screen",
                        "description": "Capture full screen and optionally write PNG to output_path",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "output_path": { "type": "string" } }
                        }
                    },
                    {
                        "name": "expand_filename",
                        "description": "Expand a FILENAME-GENERATION-001 pattern",
                        "inputSchema": {
                            "type": "object",
                            "properties": { "pattern": { "type": "string" } },
                            "required": ["pattern"]
                        }
                    }
                ]
            }),
            "tools/call" => {
                let params = req.get("params").cloned().unwrap_or(Value::Null);
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(Value::Null);
                let text = match name {
                    "list_monitors" => {
                        let mons = xerahs_platform::default_capture_backend()
                            .list_monitors()
                            .unwrap_or_default();
                        let summary: Vec<Value> = mons
                            .into_iter()
                            .map(|m| json!({"id": m.id, "name": m.name, "width": m.width, "height": m.height, "primary": m.primary}))
                            .collect();
                        serde_json::to_string(&summary).unwrap_or_else(|_| "[]".to_owned())
                    }
                    "capture_screen" => {
                        match xerahs_platform::default_capture_backend().capture_screen() {
                            Ok(f) => {
                                if let Some(out) = args.get("output_path").and_then(Value::as_str) {
                                    if let Ok(png) = xerahs_platform::encode_png_rgba(f.width, f.height, &f.rgba) {
                                        let _ = std::fs::write(out, &png);
                                    }
                                }
                                format!("Captured {}x{}", f.width, f.height)
                            }
                            Err(e) => format!("Error: {e}"),
                        }
                    }
                    "expand_filename" => {
                        let pat = args.get("pattern").and_then(Value::as_str).unwrap_or("%y%mo%d_%ra{6}");
                        let now = chrono::Local::now();
                        let out = xerahs_core::filename::preview(&xerahs_core::filename::ExpandInput {
                            mode: xerahs_core::filename::ParseMode::Filename,
                            pattern: pat.to_owned(),
                            extension: Some("png".to_owned()),
                            max_length: Some(128),
                            context: xerahs_core::filename::ExpansionContext {
                                local_time: now.to_rfc3339(),
                                unix_time: now.timestamp(),
                                locale: "en-US".to_owned(),
                                counter: 1,
                                width: Some(1920),
                                height: Some(1080),
                                window_title: None,
                                process_name: None,
                                user_name: None,
                                login_domain: None,
                                computer_name: None,
                                random_bytes: None,
                                random_files: std::collections::BTreeMap::new(),
                            },
                        });
                        serde_json::to_string(&out).unwrap_or_default()
                    }
                    _ => format!("Unknown tool: {name}"),
                };
                json!({ "content": [{ "type": "text", "text": text }] })
            }
            _ => continue,
        };
        let resp = json!({ "jsonrpc": "2.0", "id": id, "result": result });
        let _ = writeln!(stdout, "{resp}");
        let _ = stdout.flush();
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> std::process::ExitCode {
    env_logger::init();
    if let Some(code) = try_handle_cli() {
        return code;
    }
    #[cfg(target_os = "linux")]
    ensure_linux_desktop_entry();
    #[cfg(target_os = "windows")]
    let windows_icon = {
        let candidates = [
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("assets").join("icon.ico"))),
            Some(std::path::PathBuf::from("assets").join("icon.ico")),
        ];
        candidates.into_iter().flatten().find(|p| p.exists())
    };
    let _ = platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<xerahs_app::App>()),
        platform::AppOptions {
            title: "XerahS".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "com.xerahs.app".to_owned(),
            #[cfg(target_os = "windows")]
            icon: windows_icon,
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
