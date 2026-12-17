# Windows Progress (`windows-nsh`)

Product Contract **0.4.6** · See [Desktop Platform Progress](../PROGRESS.md) and [Windows README](README.md).

- **Architecture:** Shared Pure Rust `xerahs-core` (203/203 conformance vectors) + `xerahs-app` NSH UI (`nsh-platform-windows` Win32/Direct2D) + native `crates/xerahs-platform/src/windows.rs` (Win32/.NET capture, clipboard, `explorer /select,`, `ffmpeg`, DPAPI secrets).
- **CI Release Target:** `x86_64-pc-windows-msvc` wired in `.github/workflows/release.yml`.
- **Remaining:** Native Windows runner smoke test and Authenticode installer signing (owner-gated).
