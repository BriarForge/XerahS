//! A/B slot self-updater modelled on ShareX-Rust's `sharex-updater` (`slots.rs` / `swap.rs`).
//!
//! Two immutable slots (`slot_a/`, `slot_b/`) plus one atomically replaced `slots.json`
//! state file:
//! - Downloads are verified by SHA-256 before staging into the *inactive* slot (`active.other()`).
//! - The running binary is never overwritten in place (safe on Windows, macOS, and Linux).
//! - A pending slot is promoted to `active` once the new build starts cleanly; if it fails
//!   `MAX_ATTEMPTS` (2) times, it automatically rolls back to the active slot and adds the
//!   version to `failed_versions` so it is not offered again.

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};

/// State file name inside the A/B slot root.
pub const STATE_FILE: &str = "slots.json";
/// Maximum boot attempts for a pending slot before automatic rollback + skiplist.
pub const MAX_ATTEMPTS: u32 = 2;

/// The two A/B installation slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Slot {
    A,
    B,
}

impl Slot {
    pub fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    pub fn directory(self) -> &'static str {
        match self {
            Self::A => "slot_a",
            Self::B => "slot_b",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::A => "Slot A",
            Self::B => "Slot B",
        }
    }
}

/// A newly staged release waiting to be tried on the next restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingSlot {
    pub slot: Slot,
    pub version: String,
    pub attempts: u32,
    pub max_attempts: u32,
    pub exe_sha256: String,
    pub exe_name: String,
}

/// Persistent A/B slot state written atomically to `slots.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotState {
    pub active: Slot,
    pub active_version: String,
    #[serde(default)]
    pub active_sha256: Option<String>,
    #[serde(default)]
    pub pending: Option<PendingSlot>,
    #[serde(default)]
    pub failed_versions: Vec<String>,
}

impl Default for SlotState {
    fn default() -> Self {
        Self {
            active: Slot::A,
            active_version: "0.0.0".to_owned(),
            active_sha256: None,
            pending: None,
            failed_versions: Vec::new(),
        }
    }
}

impl SlotState {
    pub fn is_failed_version(&self, version: &str) -> bool {
        self.failed_versions.iter().any(|v| v == version)
    }
}

/// Explicit UI state machine for the Sidebar Update Island & About updater panel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdatePhase {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        download_url: String,
        asset_name: String,
    },
    Downloading {
        version: String,
        progress: u8,
    },
    Ready {
        version: String,
        slot: Slot,
        exe_path: PathBuf,
    },
    Restarting {
        version: String,
    },
    Error(String),
}

impl UpdatePhase {
    pub fn is_island_visible(&self) -> bool {
        matches!(
            self,
            Self::Available { .. }
                | Self::Downloading { .. }
                | Self::Ready { .. }
                | Self::Restarting { .. }
                | Self::Error(_)
        )
    }
}

/// Parsed release metadata from GitHub Releases API (`BriarForge/XerahS/releases/latest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub asset_name: String,
    pub download_url: String,
}

/// Computes lowercase hex SHA-256 digest of bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Compares dotted SemVer strings (`"0.2.1"` > `"0.2.0"`, strips leading `'v'`).
pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    let parse = |s: &str| -> (u64, u64, u64) {
        let clean = s.trim().trim_start_matches('v').split('-').next().unwrap_or("");
        let mut parts = clean.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(candidate) > parse(current)
}

/// Parses GitHub `/releases/latest` JSON and selects the matching platform archive asset.
pub fn parse_github_release(raw: &str, target_os: &str, target_arch: &str) -> Result<ReleaseInfo, String> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid GitHub release JSON: {e}"))?;
    let tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Release missing tag_name".to_owned())?;
    let version = tag.trim_start_matches('v').to_owned();
    let assets = val
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Release has no assets".to_owned())?;

    let needle = match (target_os, target_arch) {
        ("linux", _) => "linux-x64",
        ("macos", _) => "macos-arm64",
        ("windows", "aarch64") => "windows-arm64",
        ("windows", _) => "windows-x64",
        _ => "linux-x64",
    };

    let picked = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|v| v.as_str())
                .is_some_and(|n| n.contains(needle) && !n.ends_with(".sha256"))
        })
        .or_else(|| {
            // Fallback for windows-arm64 if only windows-x64 is published
            if target_os == "windows" {
                assets.iter().find(|a| {
                    a.get("name")
                        .and_then(|v| v.as_str())
                        .is_some_and(|n| n.contains("windows-") && !n.ends_with(".sha256"))
                })
            } else {
                None
            }
        })
        .ok_or_else(|| format!("No release asset found matching {needle}"))?;

    let asset_name = picked
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_owned();
    let download_url = picked
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Asset missing browser_download_url".to_owned())?
        .to_owned();

    if !download_url.starts_with("https://") {
        return Err("Refusing non-HTTPS release asset URL".to_owned());
    }

    Ok(ReleaseInfo {
        version,
        asset_name,
        download_url,
    })
}

/// Manages the two A/B slot directories and atomic `slots.json` state under `root`.
#[derive(Debug, Clone)]
pub struct SlotStore {
    root: PathBuf,
}

impl SlotStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn state_path(&self) -> PathBuf {
        self.root.join(STATE_FILE)
    }

    pub fn slot_dir(&self, slot: Slot) -> PathBuf {
        self.root.join(slot.directory())
    }

    pub fn load(&self) -> SlotState {
        let path = self.state_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(state) = serde_json::from_str::<SlotState>(&raw) {
                return state;
            }
        }
        SlotState::default()
    }

    pub fn save_atomic(&self, state: &SlotState) -> Result<(), String> {
        crate::settings::write_private_json_atomic(&self.state_path(), state)
            .map_err(|e| format!("Failed to write slots.json: {e}"))
    }

    /// Stages a verified binary payload into the *inactive* slot (`active.other()`),
    /// atomically swapping the slot directory and recording `pending` in `slots.json`.
    pub fn stage_binary_into_inactive_slot(
        &self,
        version: &str,
        exe_name: &str,
        binary_bytes: &[u8],
        expected_sha256: Option<&str>,
    ) -> Result<PendingSlot, String> {
        let actual_sha = sha256_hex(binary_bytes);
        if let Some(expected) = expected_sha256 {
            if !expected.eq_ignore_ascii_case(&actual_sha) {
                return Err(format!(
                    "SHA-256 mismatch: expected {expected}, got {actual_sha}"
                ));
            }
        }

        let mut state = self.load();
        if state.is_failed_version(version) {
            return Err(format!(
                "Version {version} previously failed to boot and is skiplisted"
            ));
        }

        let target_slot = state.active.other();
        std::fs::create_dir_all(&self.root)
            .map_err(|e| format!("Failed to create slot root: {e}"))?;

        let staging = self
            .root
            .join(format!(".staging-{}-{}", target_slot.directory(), std::process::id()));
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging)
            .map_err(|e| format!("Failed to create staging dir: {e}"))?;

        let staged_exe = staging.join(exe_name);
        std::fs::write(&staged_exe, binary_bytes)
            .map_err(|e| format!("Failed to write staged binary: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&staged_exe, std::fs::Permissions::from_mode(0o755));
        }

        // Atomic directory swap (move old inactive slot aside first so Windows rename succeeds)
        let target_dir = self.slot_dir(target_slot);
        let old_dir = self
            .root
            .join(format!(".old-{}-{}", target_slot.directory(), std::process::id()));
        let _ = std::fs::remove_dir_all(&old_dir);
        let had_old = target_dir.exists();
        if had_old {
            std::fs::rename(&target_dir, &old_dir)
                .map_err(|e| format!("Failed to rotate inactive slot: {e}"))?;
        }
        if let Err(err) = std::fs::rename(&staging, &target_dir) {
            if had_old {
                let _ = std::fs::rename(&old_dir, &target_dir);
            }
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("Failed to swap staged slot into place: {err}"));
        }
        if had_old {
            let _ = std::fs::remove_dir_all(&old_dir);
        }

        let pending = PendingSlot {
            slot: target_slot,
            version: version.to_owned(),
            attempts: 0,
            max_attempts: MAX_ATTEMPTS,
            exe_sha256: actual_sha,
            exe_name: exe_name.to_owned(),
        };
        state.pending = Some(pending.clone());
        self.save_atomic(&state)?;
        Ok(pending)
    }

    /// Marks the pending slot as healthy and promotes it to `active`.
    pub fn confirm_pending_boot(&self, running_version: &str) -> Result<SlotState, String> {
        let mut state = self.load();
        if let Some(pending) = state.pending.clone() {
            if pending.version == running_version {
                state.active = pending.slot;
                state.active_version = pending.version;
                state.active_sha256 = Some(pending.exe_sha256);
                state.pending = None;
                self.save_atomic(&state)?;
            }
        }
        Ok(state)
    }

    /// Records a boot attempt on `pending`. If `attempts >= max_attempts`, rolls back
    /// to `active` and adds the version to `failed_versions` (skiplist).
    pub fn record_pending_attempt_or_rollback(&self) -> Result<(Slot, bool), String> {
        let mut state = self.load();
        if let Some(mut pending) = state.pending.take() {
            if pending.attempts >= pending.max_attempts {
                if !state.is_failed_version(&pending.version) {
                    state.failed_versions.push(pending.version);
                }
                self.save_atomic(&state)?;
                return Ok((state.active, true));
            }
            pending.attempts += 1;
            let chosen = pending.slot;
            state.pending = Some(pending);
            self.save_atomic(&state)?;
            return Ok((chosen, false));
        }
        Ok((state.active, false))
    }

    pub fn pending_exe_path(&self) -> Option<PathBuf> {
        let state = self.load();
        let p = state.pending?;
        Some(self.slot_dir(p.slot).join(p.exe_name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ab_slot_stage_promote_and_rollback_skiplist() {
        let root = std::env::temp_dir().join(format!("xerahs-ab-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = SlotStore::new(root.clone());

        // Initial state is Slot A; staging goes into inactive Slot B
        let payload = b"fake-xerahs-0.3.0-binary";
        let expected_sha = sha256_hex(payload);
        let pending = store
            .stage_binary_into_inactive_slot("0.3.0", "XerahS", payload, Some(&expected_sha))
            .unwrap();
        assert_eq!(pending.slot, Slot::B);
        assert!(store.slot_dir(Slot::B).join("XerahS").exists());

        // Confirming healthy boot promotes Slot B -> active
        let promoted = store.confirm_pending_boot("0.3.0").unwrap();
        assert_eq!(promoted.active, Slot::B);
        assert_eq!(promoted.active_version, "0.3.0");
        assert!(promoted.pending.is_none());

        // Next update stages into inactive Slot A; simulate 2 failed boots -> automatic rollback to Slot B + skiplist
        let bad = b"bad-0.4.0";
        let pending_bad = store
            .stage_binary_into_inactive_slot("0.4.0", "XerahS", bad, None)
            .unwrap();
        assert_eq!(pending_bad.slot, Slot::A);
        assert_eq!(store.record_pending_attempt_or_rollback().unwrap(), (Slot::A, false));
        assert_eq!(store.record_pending_attempt_or_rollback().unwrap(), (Slot::A, false));
        // 3rd call sees attempts == max_attempts -> rolls back to Slot B & skiplists 0.4.0
        assert_eq!(store.record_pending_attempt_or_rollback().unwrap(), (Slot::B, true));
        assert!(store.load().is_failed_version("0.4.0"));
        assert!(store
            .stage_binary_into_inactive_slot("0.4.0", "XerahS", bad, None)
            .is_err());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn semver_and_github_release_parsing() {
        assert!(is_newer_version("v0.2.1", "0.2.0"));
        assert!(is_newer_version("0.3.0", "0.2.9"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.1.9", "0.2.0"));

        let raw = r#"{
            "tag_name": "v0.3.0",
            "assets": [
                {"name": "XerahS-0.3.0-linux-x64.tar.gz", "browser_download_url": "https://github.com/BriarForge/XerahS/releases/download/v0.3.0/XerahS-0.3.0-linux-x64.tar.gz"},
                {"name": "XerahS-0.3.0-windows-x64.zip", "browser_download_url": "https://github.com/BriarForge/XerahS/releases/download/v0.3.0/XerahS-0.3.0-windows-x64.zip"}
            ]
        }"#;
        let rel = parse_github_release(raw, "linux", "x86_64").unwrap();
        assert_eq!(rel.version, "0.3.0");
        assert!(rel.asset_name.contains("linux-x64"));
    }
}
