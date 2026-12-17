# Changelog

All notable changes to XerahS are documented in this file.

## [Unreleased]

## [XerahS 0.1.0](https://github.com/BriarForge/XerahS/releases/tag/v0.1.0) - 2026-12-17

- **Unified Native Shell (NSH) Architecture ([BXIP002](docs/proposals/BXIP002-nsh-unified-native-architecture.md)):** Single Pure Rust workspace targeting Linux (GTK 4 + Wayland `layer-shell`), macOS (AppKit), Windows (Win32/D2D), iOS, and Android, pinning `ShareX/nsh` at `6e78abefcefa3adfe29d417dfbbf0ae1ab18e4bf` (`0.10.0+kovaforge.1`), with official XerahS app icons (`assets/icon.{png,icns,ico}`).
- **Contract Conformance:** **203/203** English Product Contract conformance vectors passing across all 9 vector capabilities and **10/10** Rust workspace & NSH Headless tests passing.
- **Cross-Platform OS Backends (`xerahs-platform`):** Native Linux (`slurp`/`grim`/`hyprctl`/`wl-copy`/`wf-recorder`/`secret-tool`/`tesseract`), macOS (`screencapture`/`pbcopy`/`osascript`/`security`), Windows (.NET/Win32 capture, clipboard, `explorer`, `ffmpeg`, DPAPI), and deterministic Headless backends.
- **Press-to-Record Global Hotkeys:** ShareX-Lite-style click-to-record hotkey capture in **Workflows** (`Ctrl+4`) with live modifier preview, manual override, custom workflow builder, automatic `~/.config/xerahs/workflows.json` persistence, and automatic `com.xerahs.app.desktop` registration for `xdg-desktop-portal` + Hyprland IPC binds.
- **Full-Viewport Interactive Image Editor:** 12 live annotation tools (`Select`, `Rectangle`, `Ellipse`, `Line`, `Arrow`, `Highlighter`, `Text`, `Step`, `Spotlight`, `Blur`, `Pixelate`, `Crop`), cached `ImageSrc` 4K rendering, 9 pixel effects (`Grayscale`, `Invert`, `Pixelate`, `Box Blur`, `Sepia`, `Brightness+`, `Contrast+`, `Border`, `Rounded Corners`), canvas transforms (`Rotate 90° CW`, `Flip H`, `Flip V`), z-order (`Fwd`/`Back`), floating **Pin** window, clipboard **Copy**, **Upload**, and multi-format **Save** (`PNG`/`JPG`/`WebP`/`BMP`) + `.xann` sidecar.
- **Uploaders, History, Tools & Settings:** Real `.sxcu` custom uploader importer & HTTP executor, atomic persistence for `settings.json`/`workflows.json`/`destinations.json`/`history.json`, History **Copy/Reveal/Edit** + Optimistic Undo, Tools (**SHA-256/512**, **Base64**, **URL-encode**, **Hex/RGB/HSL Color Converter**, **OCR**, **QR matrix preview**), System/Light/Dark theme toggle, and explicit legacy Avalonia settings migration with one-click rollback.
- **System Tray, CLI & MCP Server:** Native desktop tray menu (`set_tray`), CLI flags (`--capture-region`, `--capture-screen`, `--capture-window`, `--version`), `--mcp` stdio JSON-RPC 2.0 server, and GitHub Release CI workflow (`.github/workflows/release.yml`).
