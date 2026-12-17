# Linux (Native Shell / NSH)

[Implementation progress and desktop overview](PROGRESS.md).

Under [BXIP002](../../docs/proposals/BXIP002-nsh-unified-native-architecture.md) and [linux-editions.json](../../product-contract/capabilities/CORE-PLATFORM-001/linux-editions.json), `linux-nsh` is the supported reference Linux edition (superseding the retired `linux-qt` tree), built from the unified Pure Rust Native Shell (NSH) workspace (`crates/xerahs-core`, `crates/xerahs-platform/src/linux.rs`, `crates/xerahs-app`) using NSH's native **GTK 4 + Wayland `layer-shell`** backend (`nsh-platform-linux`).

## Native OS Integrations (`crates/xerahs-platform/src/linux.rs`)
- **Capture & Recording:** `slurp` + `grim` (interactive region), `hyprctl activewindow -j` + `grim` (active window), `grim` (full screen), `wf-recorder` / `gpu-screen-recorder` (MP4 recording).
- **Global Shortcuts & Tray:** `xdg-desktop-portal` GlobalShortcuts + automatic Hyprland `global` IPC binds (`nsh-platform-linux`) with automatic `~/.local/share/applications/com.xerahs.app.desktop` registration, plus StatusNotifierItem tray (`set_tray`).
- **Clipboard, OCR, Shell & Credentials:** `wl-copy`, `tesseract` (`EU-004`), `xdg-open`, `notify-send`, and Secret Service (`secret-tool`, `CORE-013`).
- **Verification:** **10/10** Rust workspace & Headless UI tests passing, **203/203** English Product Contract conformance vectors passing (`conformance/reports/nsh-conformance.json`).
