# Linux (Unified NSH Architecture)

The legacy C++/Qt prototype (`platforms/linux/linux-qt/`) has been superseded by the unified **Pure Rust Native Shell (NSH)** workspace under [BXIP002](../../docs/proposals/BXIP002-nsh-unified-native-architecture.md).

- **Linux native UI backend**: GTK 4 + Pango + Wayland `zwlr_layer_shell_v1` (`nsh-platform-linux` with `layer-shell` feature from pinned `ShareX/nsh`).
- **Linux system integration**: [crates/xerahs-platform/src/linux.rs](../../crates/xerahs-platform/src/linux.rs) (`hyprctl`, `grim`, `wl-copy`, `xdg-open`, `notify-send`).
- **Run**: `cargo run -p xerahs-app`
- **Test**: `XERAHS_HEADLESS=1 cargo test --workspace`
- **Conformance**: `python3 conformance/runner/xerahs_conformance.py --adapter <adapter> --platform linux --edition nsh` (203/203 passing).
