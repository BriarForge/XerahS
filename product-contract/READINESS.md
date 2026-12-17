# Native implementation readiness

Contract version `0.4.0` (approval `APPROVAL-2026-11-14-CORE-025-WATCH-PUBLICATION`) is ready
for native coding to start on Windows, macOS, Linux, Android, and iOS. This page
states what each platform team starts with, in what order, and which gates stay
open without blocking the start.

## Status by target

Under [BXIP002](decisions/BXIP002-nsh-unified-native.md), all native targets ship from one Pure Rust **Native Shell (NSH)** workspace (`crates/xerahs-core`, `crates/xerahs-platform`, `crates/xerahs-app`, `crates/xerahs-conformance-adapter`) using native OS renderers (GTK 4 on Linux, AppKit on macOS, Win32/Direct2D on Windows, UIKit on iOS, Android Views on Android).

| Target | Framework decision | Status |
|---|---|---|
| Linux `linux-nsh` (reference edition: GNOME, KDE, Hyprland/Omarchy) | BXIP002: Native Shell (NSH), Pure Rust, GTK 4 + Wayland `layer-shell` + `xdg-desktop-portal` + Hyprland IPC | Active — builds, runs, and passes 203/203 conformance vectors |
| macOS `macos-nsh` | BXIP002: Native Shell (NSH), Pure Rust, AppKit (`nsh-platform-macos`) | Shared core & UI built; OS capture/clipboard/shell backend in `xerahs-platform/src/macos.rs` pending |
| Windows `windows-nsh` | BXIP002: Native Shell (NSH), Pure Rust, Win32/D2D (`nsh-platform-windows`) | Shared core & UI built; OS capture/clipboard/shell backend in `xerahs-platform/src/windows.rs` pending |
| Android `android-nsh` | BXIP002: Native Shell (NSH), Pure Rust, Android Views within `mobile-scope.json` | Shared core & mobile vectors (3/3) passing; Android host & platform bindings pending |
| iOS and iPadOS `ios-nsh` | BXIP002: Native Shell (NSH), Pure Rust, UIKit within `mobile-scope.json` | Shared core & mobile vectors (3/3) passing; iOS host & MOB-018 licensing review pending |
| Linux `linux-qt` (superseded) | D-LIN-001: Qt 6, C++17 | Retired — superseded by `linux-nsh` (BXIP002) |

## Start order

1. **Wave 1 qualification**, on every ready target:
   `FILENAME-GENERATION-001`, `POST-CAPTURE-ACTIONS-001`,
   `REGION-CAPTURE-001`, and `EDITOR-SESSION-001`, plus `MOBILE-PLATFORM-001`
   on Android and iOS. Each has normative text,
   scenarios, and deterministic vectors that decide the cross-platform
   behavior an implementation would otherwise have to guess.
2. **ImageEditor expansion**: `EDITOR-ANNOTATIONS-001`, `EDITOR-EFFECTS-001`,
   `EDITOR-CANVAS-001`, `EDITOR-OUTPUT-ACTIONS-001`, `EDITOR-SETTINGS-001`, and
   `EDITOR-UTILITIES-001`.
3. **Foundation and catalogues**: `CORE-PLATFORM-001`, `SETTINGS-CATALOG-001`,
   `WORKFLOW-CATALOG-001`, `INTERFACE-CATALOG-001`, and
   `COMPATIBILITY-CATALOG-001`, delivered by the waves in BXIP001 section 21.

## Headless test seams each implementation provides

Every implementation exposes these operations to its conformance adapter under
[`VECTORS.md`](VECTORS.md), using production code with injected inputs:

| Capability | Operations |
|---|---|
| `FILENAME-GENERATION-001` | `expand`, `preview` |
| `POST-CAPTURE-ACTIONS-001` | `run-pipeline`, `map-legacy-flags` |
| `REGION-CAPTURE-001` | `map-selection`, `keyboard-adjust`, `composite-coverage`, `state-events`, `last-region` |
| `EDITOR-SESSION-001` | `history`, `render`, `parse-document`, `round-trip`, `sidecar-path`, `save-sidecar` |
| `EDITOR-CANVAS-001` | `apply-operations` |
| `EDITOR-SETTINGS-001` | `load-settings`, `recent-files-add`, `settings-round-trip` |
| `MOBILE-PLATFORM-001` (Android, iOS) | `share-intake`, plus `expand` and `run-pipeline` with a `platform` input |

## Open gates that do not block starting

BXIP001 section 20.8 allows implementation before census closure. These gates
block activation or release, not coding:

- baseline census closure and product-owner signature;
- the shared conformance runner and per-platform adapters (built alongside the
  first platform code);
- golden-image fixtures and `conformance/image-editor/tolerances.yaml`
  (D-GOLD-001) for editor visual evidence beyond the ES-025 pixel vectors;
- runtime observation of the baseline `.xann` sidecar name (ES-030);
- the MOB-018 licensing review before any iOS release, and per-row mobile
  dispositions for `WORKFLOW-CATALOG-001` before it activates on mobile;
- named Windows, macOS, Linux, Android, iOS, and conformance owners (D-OWN-001);
- security, privacy, accessibility, licensing, and compatibility reviews;
- conformance evidence and parity review for every requirement on every
  supported target, including each supported Linux edition.

## Rule for ambiguity found during coding

When an implementation finds behavior the contract does not decide, it stops
guessing: record a clarification under ROOT-ESCALATE-001, add the deciding
text and vector through the product owner, and implement from the updated
contract on every target.
