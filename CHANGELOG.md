# Changelog

All notable changes to XerahS are documented in this file.

## [Unreleased]

- Unified Pure Rust Native Shell (NSH) architecture ([BXIP002](docs/proposals/BXIP002-nsh-unified-native-architecture.md)) targeting Linux (GTK 4 + Wayland `layer-shell`), macOS (AppKit), Windows (Win32/D2D), iOS, and Android.
- 203/203 English Product Contract conformance vectors passing across all 9 vector capabilities.
- Full-viewport interactive Image Editor with `Select`, `Rectangle`, `Arrow`, `Step`, `Blur`, `Pixelate`, and `Crop` tools plus cached `ImageSrc` 4K rendering.
- `desktop-native-ui` HIG design system with explicit state machines (`CaptureLifecycle`, `UndoBannerState`, `AppCommand`, `SettingsTab`).
