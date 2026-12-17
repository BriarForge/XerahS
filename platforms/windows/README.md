# Windows (Native Shell / NSH)

[Implementation progress and desktop overview](PROGRESS.md).

Under [BXIP002](../../docs/proposals/BXIP002-nsh-unified-native-architecture.md), Windows ships from the unified Pure Rust Native Shell (NSH) workspace (`crates/xerahs-core`, `crates/xerahs-platform/src/windows.rs`, `crates/xerahs-app`) using NSH's native **Win32 + Direct2D + DirectWrite** backend (`nsh-platform-windows`).

## Native OS Integrations (`crates/xerahs-platform/src/windows.rs`)
- **Capture & Recording:** Virtual-screen & region capture via .NET/Win32 (`System.Drawing`/`System.Windows.Forms`), `ffmpeg` `gdigrab` MP4 recording.
- **Clipboard & Shell:** `clip`, PNG clipboard via `System.Windows.Forms.Clipboard`, `explorer /select,`.
- **Credentials (`CORE-013`):** Current-user DPAPI encrypted secrets (`System.Security.Cryptography.ProtectedData`).
- **Global Shortcuts & Tray:** Native `RegisterHotKey` global shortcuts and Win32 system tray via NSH.
- **Release CI:** Built for `x86_64-pc-windows-msvc` in `.github/workflows/release.yml`.
