//! Verifies `grow-together` step 4: every `nsh-*` crate in `Cargo.lock` resolves to the
//! exact pinned `ShareX/nsh` fork commit and version suffix.

use std::path::PathBuf;

const EXPECTED_FORK_REV: &str = "6e78abefcefa3adfe29d417dfbbf0ae1ab18e4bf";
const EXPECTED_VERSION_PREFIX: &str = "0.10.0+kovaforge.1";

#[test]
fn cargo_lock_pins_expected_nsh_fork_commit() {
    let lock_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("Cargo.lock");
    let lock = std::fs::read_to_string(&lock_path)
        .expect("Cargo.lock must exist at workspace root");

    let mut checked = 0usize;
    for block in lock.split("[[package]]").skip(1) {
        let name = extract_field(block, "name");
        if let Some(name) = name {
            if name.starts_with("nsh-") {
                let version = extract_field(block, "version").unwrap_or_default();
                let source = extract_field(block, "source").unwrap_or_default();
                assert_eq!(
                    version, EXPECTED_VERSION_PREFIX,
                    "package `{name}` has version `{version}`, expected `{EXPECTED_VERSION_PREFIX}`"
                );
                assert!(
                    source.contains("github.com/ShareX/nsh") && source.contains(EXPECTED_FORK_REV),
                    "package `{name}` resolved from `{source}`, expected ShareX/nsh@{EXPECTED_FORK_REV}"
                );
                checked += 1;
            }
        }
    }
    assert!(checked >= 4, "expected at least 4 nsh-* packages in Cargo.lock, found {checked}");
}

fn extract_field<'a>(block: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key} = \"");
    for line in block.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(&prefix) {
            return rest.strip_suffix('"');
        }
    }
    None
}
