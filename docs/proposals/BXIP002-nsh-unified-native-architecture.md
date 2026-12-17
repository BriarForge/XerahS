# BXIP002: Unified Native Architecture on Native Shell (NSH)

**Status**: Implemented — Owner-Directed Unified NSH Architecture (203/203 conformance vectors, 10/10 workspace tests)  
**Date**: 2026-12-17  
**Supersedes**: BXIP001 per-OS separate-codebase framework defaults (`D-WIN-001`, `D-MAC-001`, `D-LIN-001`, `D-LIN-002`, `D-AND-001`, `D-IOS-001`, `D-SHARE-001`)  
**Preserves**: `product-contract/` as the sole source of product truth (`ROOT-CONTRACT-001`), `conformance/` vector verification, `com.xerahs.app` identity (`ROOT-IDENTITY-001`), GNU GPL v3 (`ROOT-LICENSE-001`), and security/privacy/accessibility invariants (`ROOT-SECURITY-001`).

## 1. Decision

XerahS fulfills the English Product Contract across **Linux, macOS, Windows, Android, and iOS** from a single **Pure Rust Native Shell (NSH)** workspace rather than five separate per-OS GUI codebases.

NSH (`ShareX/nsh`, fork of `longbridge/nsh` maintained under the `grow-together` protocol) compiles one Rust codebase into native OS views on every target:

| Target | Native Backend (via NSH) |
|---|---|
| Linux | GTK 4 + Pango (+ Wayland `zwlr_layer_shell_v1` via `layer-shell` feature) |
| macOS | AppKit + Core Animation + CoreText |
| Windows | Win32 + Direct2D + DirectWrite |
| iOS / iPadOS | UIKit + CoreText |
| Android | Android Views + StaticLayout |

## 2. Why Pure Rust NSH Mode (per NSH Developer Guides)

Per NSH's official architecture guide (`skills/nsh/SKILL.md`, `coding-guides.md`, `rust.md`):

- **Pure Rust (`"rust": "crates/xerahs-app"`, `"root": "App"`)** is the recommended mode when *"the app's core is heavy computation or system work, and it ships in its binary with no JavaScript VM."*
- XerahS is a system capture, compositor overlay, pixel-buffer image editor, hotkey, tray, uploader, and CLI tool: zero QuickJS VM overhead, zero JS-to-Rust serialization for pixel buffers or annotations, single native binary per OS.
- Because `xerahs-app` exports `#[native_module("xerahs/native")]`, NSH guarantees TSX screens or signed extension packages (`D-PLUG-001`) can be added later without changing the core.
- **Zero-duplication conformance**: `xerahs-conformance-adapter` links directly against `xerahs-core` production code, satisfying `product-contract/VECTORS.md` across all targets from one authoritative Rust core.

## 3. Workspace Architecture

Dependencies strictly point downward (per NSH Coding Guides):

```text
crates/xerahs-app (NSH GUI: App, shell, nav, store, ui/, pages/)
    ├──▶ crates/xerahs-platform (OS traits: capture, clipboard, tray, hotkeys, reveal, headless)
    └──▶ crates/xerahs-core     (Pure Rust domain truth: zero UI or OS dependency)
crates/xerahs-conformance-adapter
    └──▶ crates/xerahs-core     (Thin JSON stdin/stdout harness for xerahs_conformance.py)
```

- **`xerahs-core`**: Pure Rust domain modules matching the English Product Contract (`filename`, `pipeline`, `capture`, `editor`, `settings`, `workflows`, `uploads`, `mobile`). Tested directly with `cargo test` and `conformance/runner/xerahs_conformance.py`.
- **`xerahs-platform`**: OS-specific system integrations behind Rust traits (`CaptureBackend`, `ClipboardBackend`, `SystemShellBackend`), with a `headless` deterministic implementation for tests.
- **`xerahs-app`**: Follows NSH's idiomatic layout:
  - `lib.rs` (`#[native_module("xerahs/native")]` and root `#[component] pub fn App()`)
  - `main.rs` (desktop runner via `nsh-platform-{linux,macos,windows}`)
  - `shell.rs` (adaptive desktop sidebar / mobile stack via `when(desktop, ..)`)
  - `nav.rs` (route enum + `global::<Routes>()`)
  - `store.rs` (app-wide private `Signal<T>`s behind public methods — one owner per state)
  - `ui/` (app-owned styled controls wrapping `nsh_base`, consuming only semantic `theme()` tokens — zero raw hex)
  - `pages/` (feature screens composed strictly from `ui/` and `store`)
  - `tests/app.rs` (`nsh_testing::Headless` real UI tests) and `tests/fork_pin.rs` (`grow-together` lockfile pin check)

## 4. Fork Pinning (`grow-together`)

The workspace pins `https://github.com/ShareX/nsh.git` at exact commit `6e78abefcefa3adfe29d417dfbbf0ae1ab18e4bf` (`0.10.0+kovaforge.1`). `crates/xerahs-app/tests/fork_pin.rs` parses `Cargo.lock` and fails if any `nsh-*` crate resolves to a different revision or version.
