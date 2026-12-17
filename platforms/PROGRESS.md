# Desktop Platform Progress (BXIP002 Unified NSH)

Product Contract **0.4.6** · Architecture: **[BXIP002 Unified Native Shell (NSH)](../docs/proposals/BXIP002-nsh-unified-native-architecture.md)**.

Under BXIP002, Linux (`linux-nsh`), macOS (`macos-nsh`), and Windows (`windows-nsh`) share one Pure Rust domain core (`crates/xerahs-core`), one NSH native UI (`crates/xerahs-app`), and per-OS adapters (`crates/xerahs-platform/src/{linux,macos,windows}.rs`).

| Target | UI Backend (NSH) | OS Adapter | Conformance Vectors | Status |
|---|---|---|---|---|
| [Linux (`linux-nsh`)](linux/PROGRESS.md) | GTK 4 + Wayland `layer-shell` | `xerahs-platform/src/linux.rs` | **203 / 203 (100%)** | Implemented, verified locally & deployed |
| [macOS (`macos-nsh`)](macos/PROGRESS.md) | AppKit + CoreText | `xerahs-platform/src/macos.rs` | Shared `xerahs-core` (203/203) | Shared core, UI & OS backend implemented; CI release target wired |
| [Windows (`windows-nsh`)](windows/PROGRESS.md) | Win32 + Direct2D | `xerahs-platform/src/windows.rs` | Shared `xerahs-core` (203/203) | Shared core, UI & OS backend implemented; CI release target wired |
| Mobile (`android-nsh`, `ios-nsh`) | Android Views / UIKit | `xerahs-core::mobile` | **3 / 3 (100%)** | Shared core & mobile viewport test passing; native mobile host packaging & `MOB-018` review remain |

## Implemented Surface Across All 16 Capability Packages

- **Core Qualification (Wave 1):** `FILENAME-GENERATION-001` (55/55 vectors), `POST-CAPTURE-ACTIONS-001` (19/19 vectors), `REGION-CAPTURE-001` (21/21 vectors), `EDITOR-SESSION-001` (26/26 vectors).
- **Image Editor:** `EDITOR-ANNOTATIONS-001` (20/20 vectors + 12 live canvas tools), `EDITOR-EFFECTS-001` (9 live pixel effects), `EDITOR-CANVAS-001` (3/3 vectors + zoom, crop, Rotate 90° CW, Flip H/V), `EDITOR-OUTPUT-ACTIONS-001` (multi-format PNG/JPG/WebP/BMP + `.xann` save, clipboard copy, upload, floating Pin window), `EDITOR-SETTINGS-001` (17/17 vectors), `EDITOR-UTILITIES-001` (SHA-256/512, Base64, URL-encode, Hex/RGB/HSL Color Converter, OCR `EU-004`, QR matrix preview).
- **Platform, Workflows, Compatibility & Interfaces:** `CORE-PLATFORM-001` (39/39 vectors + OS capture, recording, `.sxcu` HTTP uploads, `CORE-013` Secret Service / Keychain / DPAPI), `WORKFLOW-CATALOG-001` (press-to-record global hotkeys + custom workflow builder), `SETTINGS-CATALOG-001` (atomic private JSON persistence + theme/save-folder), `COMPATIBILITY-CATALOG-001` (`.sxcu` importer + explicit Avalonia migration with rollback), `INTERFACE-CATALOG-001` (7-surface GUI, system tray, CLI flags, `--mcp` stdio JSON-RPC 2.0 server), `MOBILE-PLATFORM-001` (3/3 vectors + mobile viewport test).
