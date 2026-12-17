//! Captures exact dependency and compiler versions from `Cargo.lock` and `rustc` at build time
//! so the About page always reflects the shipped build without manual updates.

use std::path::Path;
use std::process::Command;

fn main() {
    let lock_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock_path.display());

    let lock = std::fs::read_to_string(&lock_path).unwrap_or_default();

    let (nsh_ver, nsh_src) = package_info(&lock, "nsh-core");
    let nsh_rev = nsh_src
        .as_deref()
        .and_then(|s| s.split('#').nth(1))
        .map(|h| &h[..h.len().min(8)])
        .unwrap_or("unknown");

    println!(
        "cargo:rustc-env=XERAHS_NSH_VERSION={}",
        nsh_ver.unwrap_or_else(|| "unknown".into())
    );
    println!("cargo:rustc-env=XERAHS_NSH_REV={nsh_rev}");

    for (pkg, env_key) in [
        ("image", "XERAHS_DEP_IMAGE"),
        ("serde", "XERAHS_DEP_SERDE"),
        ("sha2", "XERAHS_DEP_SHA2"),
        ("chrono", "XERAHS_DEP_CHRONO"),
    ] {
        let ver = package_info(&lock, pkg)
            .0
            .unwrap_or_else(|| "unknown".into());
        println!("cargo:rustc-env={env_key}={ver}");
    }

    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let rustc_ver = Command::new(rustc)
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=XERAHS_RUSTC_VERSION={rustc_ver}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_icon();
    } else if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
        && Command::new("pkg-config")
            .args(["--exists", "gtk4-layer-shell-0"])
            .status()
            .is_ok_and(|s| s.success())
    {
        // gtk4-layer-shell MUST precede libwayland-client in DT_NEEDED so its
        // Wayland client interposition activates (`gtk_layer_is_supported() == true`).
        println!("cargo:rustc-link-lib=dylib=gtk4-layer-shell");
    }
}

/// Embeds `assets/icon.ico` as Win32 resource ID `1` on `xerahs-app.exe` when a Windows
/// resource compiler (`rc.exe` or `llvm-rc.exe`) is available, so Explorer, taskbar,
/// Alt+Tab, and native NSH windows all display the app icon automatically.
fn embed_windows_icon() {
    let ico = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icon.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    if !ico.exists() {
        return;
    }
    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };
    let out_dir = Path::new(&out_dir);
    let rc_file = out_dir.join("xerahs_icon.rc");
    let res_file = out_dir.join("xerahs_icon.res");

    let ico_abs = std::fs::canonicalize(&ico).unwrap_or(ico);
    let ico_escaped = ico_abs
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");
    if std::fs::write(&rc_file, format!("1 ICON \"{ico_escaped}\"\n")).is_err() {
        return;
    }

    let Some(rc_tool) = find_rc_tool() else {
        return;
    };

    let status = Command::new(&rc_tool)
        .args(["/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .status();
    if status.is_ok_and(|s| s.success()) && res_file.exists() {
        println!("cargo:rustc-link-arg-bin=xerahs-app={}", res_file.display());
    }
}

fn find_rc_tool() -> Option<std::path::PathBuf> {
    for candidate in ["rc.exe", "llvm-rc.exe"] {
        if Command::new(candidate).arg("/?").output().is_ok() {
            return Some(std::path::PathBuf::from(candidate));
        }
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits) {
        let mut versions: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for dir in versions.into_iter().rev() {
            for arch in ["arm64", "x64", "x86"] {
                let p = dir.join(arch).join("rc.exe");
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let llvm_rc = Path::new(r"C:\Program Files\LLVM\bin\llvm-rc.exe");
    if llvm_rc.exists() {
        return Some(llvm_rc.to_path_buf());
    }
    None
}

fn package_info(lock: &str, name: &str) -> (Option<String>, Option<String>) {
    let target = format!("name = \"{name}\"");
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == target {
            let mut version = None;
            let mut source = None;
            for next in lines.by_ref() {
                let next = next.trim();
                if next.is_empty() || next == "[[package]]" {
                    break;
                }
                if let Some(v) = next.strip_prefix("version = \"") {
                    version = Some(v.trim_end_matches('"').to_owned());
                } else if let Some(s) = next.strip_prefix("source = \"") {
                    source = Some(s.trim_end_matches('"').to_owned());
                }
            }
            return (version, source);
        }
    }
    (None, None)
}
