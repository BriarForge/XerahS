# Linux Progress (`linux-nsh`)

Product Contract **0.4.6** · See [Desktop Platform Progress](../PROGRESS.md) and [Linux README](README.md).

- **Edition:** `linux-nsh` (GTK 4 + Wayland `layer-shell` + `xdg-desktop-portal` + Hyprland IPC; supersedes retired `linux-qt`).
- **Conformance:** **203 / 203** published vectors passing (`conformance/reports/nsh-conformance.json`).
- **Workspace Tests:** **10 / 10** passing (`XERAHS_HEADLESS=1 cargo test --workspace`, zero warnings).
- **Local Deployment:** Verified live on Omarchy/Hyprland at `/home/mike/.local/lib/xerahs/XerahS` with `com.xerahs.app.desktop` global shortcut registration.
