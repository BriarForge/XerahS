# BXIP002: Unified Native Shell (NSH) Architecture Decision

- **Date:** 2026-12-17
- **Status:** Approved (product owner direction)
- **Supersedes framework choices:** `D-WIN-001` (WinUI 3), `D-MAC-001` (SwiftUI), `D-LIN-001` (`linux-qt` / Qt 6), `D-LIN-002` (`linux-hyprland` / Qt 6), `D-AND-001` (Kotlin/Compose), `D-IOS-001` (SwiftUI)
- **Architecture proposal:** [BXIP002](../../docs/proposals/BXIP002-nsh-unified-native-architecture.md)

## Decision

XerahS delivers all supported native desktop and mobile targets from a single Pure Rust **Native Shell (NSH)** workspace (`crates/xerahs-core`, `crates/xerahs-platform`, `crates/xerahs-app`, `crates/xerahs-conformance-adapter`), pinning `ShareX/nsh` by exact commit hash (`grow-together`):

- **Linux (`linux-nsh`, supported reference edition):** GTK 4 + Wayland `layer-shell` + `xdg-desktop-portal` + Hyprland `global` IPC binds + `slurp`/`grim`/`wl-copy`. Supersedes `linux-qt` (retired).
- **macOS (`macos-nsh`):** Native AppKit renderer via NSH (`nsh-platform-macos`), sharing `xerahs-core` and `xerahs-app`, with OS capture/clipboard/shell adapters in `crates/xerahs-platform/src/macos.rs`.
- **Windows (`windows-nsh`):** Native Win32/Direct2D renderer via NSH (`nsh-platform-windows`), sharing `xerahs-core` and `xerahs-app`, with OS capture/clipboard/shell adapters in `crates/xerahs-platform/src/windows.rs`.
- **Android & iOS (`mobile-nsh`):** Native Android Views and iOS UIKit renderers via NSH, sharing `xerahs-core` within `MOBILE-PLATFORM-001`'s `mobile-scope.json`.

## Normative invariants preserved

- Every behavioral requirement across all 16 capability packages in `product-contract/manifest.yaml` (345 requirements; 324 desktop + 20 mobile + `CORE-029`) and all 203 conformance vectors remain unchanged and normative (`ROOT-CONTRACT-001`).
- No platform or requirement is waived by this architectural consolidation (`ROOT-PLATFORMS-001`, `ROOT-PROHIBIT-001`).
- Shared domain logic (`xerahs-core`) and shared UI (`xerahs-app`) eliminate cross-platform behavioral drift while keeping native OS rendering and OS-specific capture, clipboard, shell, and credential seams cleanly isolated in `xerahs-platform`.
