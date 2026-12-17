# macOS (Native Shell / NSH)

[Implementation progress and desktop overview](PROGRESS.md).

Under [BXIP002](../../docs/proposals/BXIP002-nsh-unified-native-architecture.md), macOS ships from the unified Pure Rust Native Shell (NSH) workspace (`crates/xerahs-core`, `crates/xerahs-platform/src/macos.rs`, `crates/xerahs-app`) using NSH's native **AppKit + Core Animation + CoreText** backend (`nsh-platform-macos`).

## Native OS Integrations (`crates/xerahs-platform/src/macos.rs`)
- **Capture & Recording:** `screencapture` (`-i` interactive region, `-x` full screen, `-W` window, `-v` MP4 recording) + `system_profiler` monitor enumeration.
- **Clipboard & Shell:** `pbcopy`, `osascript` PNG clipboard & notifications, `open -R` Finder reveal.
- **Credentials (`CORE-013`):** macOS Keychain via `security`.
- **Global Shortcuts & Tray:** Native Carbon/AppKit global shortcuts and menu bar tray via NSH.
- **Release CI:** Built for `aarch64-apple-darwin` in `.github/workflows/release.yml`.
