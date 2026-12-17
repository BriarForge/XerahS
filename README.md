# XerahS (Native Shell / NSH)

Contract-first native XerahS for Linux, macOS, Windows, Android, and iOS — built from a single **Pure Rust Native Shell (NSH)** workspace against the English Product Contract in `product-contract/`.

This repository is **not a fork** of [ShareX/XerahS](https://github.com/ShareX/XerahS). It implements the versioned Product Contract (`product-contract/`, `0.4.6`) natively on every OS via [Native Shell (NSH)](https://github.com/ShareX/nsh) (pinned at `6e78abefcefa3adfe29d417dfbbf0ae1ab18e4bf`, `0.10.0+kovaforge.1` under the `grow-together` protocol):

| Target | Native UI Backend (NSH) | OS Platform Backend (`xerahs-platform`) |
|---|---|---|
| Linux | GTK 4 + Pango + Wayland `layer-shell` + `xdg-desktop-portal` + Hyprland IPC | `slurp`/`grim`/`hyprctl`, `wl-copy`, `wf-recorder`, `secret-tool`, `tesseract`, `notify-send` |
| macOS | AppKit + Core Animation + CoreText | `screencapture`, `pbcopy`, `osascript`, `open -R`, Keychain (`security`) |
| Windows | Win32 + Direct2D + DirectWrite | .NET/Win32 screen capture, clipboard, `explorer /select,`, `ffmpeg`, DPAPI |
| iOS / iPadOS | UIKit + CoreText | Shared `xerahs-core` + `MOBILE-PLATFORM-001` share-intake |
| Android | Android Views + StaticLayout | Shared `xerahs-core` + `MOBILE-PLATFORM-001` share-intake |

Application identity: `com.xerahs.app` / `"XerahS"`. License: GNU GPL v3.

## Highlights Implemented

- **Capture & Recording:** Interactive Region (`slurp`/`screencapture -i`), Full Screen, Active Window, and MP4 Screen Recording (`wf-recorder` / `screencapture -v` / `ffmpeg`) with full `FILENAME-GENERATION-001` & `POST-CAPTURE-ACTIONS-001` pipeline.
- **Press-to-Record Global Hotkeys:** Click any workflow's shortcut button in **Workflows** (`Ctrl+4`), press a combination (e.g. `Ctrl+Shift+X`), and it saves to `~/.config/xerahs/workflows.json` and binds system-wide immediately (`xdg-desktop-portal` + automatic Hyprland IPC binds on Linux, Carbon/AppKit on macOS, `RegisterHotKey` on Windows).
- **Full-Viewport Interactive Image Editor:** 12 live tools (`Select`, `Rectangle`, `Ellipse`, `Line`, `Arrow`, `Highlighter`, `Text`, `Step`, `Spotlight`, `Blur`, `Pixelate`, `Crop`), 8 pixel effects (`Grayscale`, `Invert`, `Pixelate`, `Box Blur`, `Sepia`, `Brightness+`, `Contrast+`, `Border`, `Rounded Corners`), canvas transforms (`Rotate 90° CW`, `Flip H`, `Flip V`), z-order (`Fwd`/`Back`), undo/redo, floating **Pin** window, clipboard **Copy**, **Upload**, and multi-format **Save** (`PNG`/`JPEG`/`WebP`/`BMP`) + `.xann` sidecar.
- **Destinations & `.sxcu` Custom Uploaders:** Import ShareX `.sxcu` JSON uploaders (strict HTTP/HTTPS validation, `$json:...$` URL extraction), execute multipart/binary uploads, and copy remote URLs automatically.
- **OS Credential Store (`CORE-013`):** Secret Service (`secret-tool`), macOS Keychain (`security`), and Windows DPAPI.
- **History, Tools & Settings:** Searchable History with Optimistic Undo + Copy/Reveal/Edit; Tools page with SHA-256/SHA-512, Base64, URL-encode, Hex/RGB/HSL Color Converter, OCR (`tesseract`, `EU-004`), and live QR matrix preview; tabbed Settings with Theme switcher, Save Folder, and explicit legacy Avalonia migration with one-click rollback (`ROOT-IDENTITY-001`).
- **System Tray, CLI & MCP:** Native desktop tray menu (`set_tray`), CLI capture flags (`--capture-region`, `--capture-screen`, `--capture-window`, `--version`), and `--mcp` stdio JSON-RPC 2.0 server (`list_monitors`, `capture_screen`, `expand_filename`).

## Architecture ([BXIP002](docs/proposals/BXIP002-nsh-unified-native-architecture.md))

```text
Cargo.toml                           # Workspace root + ShareX/nsh exact commit pin
nsh.json                             # NSH app manifest ("rust": "crates/xerahs-app", "root": "App")
theme.json                           # Semantic shadcn cssVars theme tokens (light & dark)
DESIGN.md                            # XerahS NSH design system & motion inventory
product-contract/                    # English Product Contract (source of product truth, 0.4.6)
conformance/                         # Shared conformance runner & JSON reports (203/203 passing)
crates/
  xerahs-core/                       # Pure Rust domain engine (zero UI/OS deps)
  xerahs-platform/                   # Cross-platform OS traits + Linux/macOS/Windows/Headless impls
  xerahs-app/                        # NSH Rust GUI app + CLI + MCP server + Headless UI tests
  xerahs-conformance-adapter/        # Thin CLI adapter linking xerahs-core directly
```

## Build, Run & Verify

```sh
# Run all unit tests, NSH Headless UI tests (desktop + mobile), and the fork-pin check (10/10)
XERAHS_HEADLESS=1 cargo test --workspace

# Run the native desktop app (GTK 4 on Linux, AppKit on macOS, Win32 on Windows)
cargo run -p xerahs-app

# CLI & MCP modes
cargo run -p xerahs-app -- --version
cargo run -p xerahs-app -- --capture-region out.png
cargo run -p xerahs-app -- --mcp

# Run the full English Product Contract conformance suite (203/203 passing)
cargo build -p xerahs-conformance-adapter
ADAPTER=$(cargo metadata --format-version 1 --no-deps | python3 -c "import sys,json; print(json.load(sys.stdin)['target_directory'])")/debug/xerahs-conformance-adapter
python3 conformance/runner/xerahs_conformance.py --adapter "$ADAPTER" --platform linux --report conformance/reports/nsh-conformance.json
```
