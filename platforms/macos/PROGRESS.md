# macOS Progress (`macos-nsh`)

Product Contract **0.4.6** · See [Desktop Platform Progress](../PROGRESS.md) and [macOS README](README.md).

- **Architecture:** Shared Pure Rust `xerahs-core` (203/203 conformance vectors) + `xerahs-app` NSH UI (`nsh-platform-macos` AppKit) + native `crates/xerahs-platform/src/macos.rs` (`screencapture`, `pbcopy`, `osascript`, `open -R`, Keychain `security`).
- **CI Release Target:** `aarch64-apple-darwin` wired in `.github/workflows/release.yml`.
- **Remaining:** Native macOS runner smoke test and notarized `.dmg` signing (owner-gated).
