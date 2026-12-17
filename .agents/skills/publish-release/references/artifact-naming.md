# XerahS Release Artifact Naming & Payload Reference

- **Tag:** `vX.Y.Z`
- **GitHub Release Title:** `XerahS X.Y.Z`
- **Repository:** `BriarForge/XerahS`

## Required Release Assets

| Platform | Artifact | Contents |
|---|---|---|
| Linux x64 | `XerahS-X.Y.Z-linux-x64.tar.gz` | `xerahs` binary (GTK 4 + Wayland `layer-shell`), `LICENSE` |
| macOS arm64 | `XerahS-X.Y.Z-macos-arm64.tar.gz` | `xerahs` binary (AppKit), `LICENSE` |
| Windows x64 | `XerahS-X.Y.Z-windows-x64.zip` | `xerahs.exe` binary (Win32/Direct2D), `LICENSE` |

## GitHub Release Body Format

```markdown
**Changelog:** https://github.com/BriarForge/XerahS/blob/vX.Y.Z/CHANGELOG.md

| File | SHA256 |
| --- | --- |
| XerahS-X.Y.Z-linux-x64.tar.gz | `<sha256>` |
| XerahS-X.Y.Z-macos-arm64.tar.gz | `<sha256>` |
| XerahS-X.Y.Z-windows-x64.zip | `<sha256>` |
```
