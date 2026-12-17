# XerahS (Native Shell / NSH)

Contract-first native XerahS for Linux, macOS, Windows, Android, and iOS — built from a single **Pure Rust Native Shell (NSH)** workspace against the English Product Contract in `product-contract/`.

This repository is **not a fork** of [ShareX/XerahS](https://github.com/ShareX/XerahS). It implements the versioned Product Contract (`product-contract/`) natively on every OS via [Native Shell (NSH)](https://github.com/ShareX/nsh) (pinned at `6e78abefcefa3adfe29d417dfbbf0ae1ab18e4bf`, `0.10.0+kovaforge.1` under the `grow-together` protocol):

| Target | Native Backend (via NSH) |
|---|---|
| Linux | GTK 4 + Pango + Wayland `zwlr_layer_shell_v1` (`layer-shell`) |
| macOS | AppKit + Core Animation + CoreText |
| Windows | Win32 + Direct2D + DirectWrite |
| iOS / iPadOS | UIKit + CoreText |
| Android | Android Views + StaticLayout |

Application identity: `com.xerahs.app` / "XerahS". License: GNU GPL v3.

## Architecture ([BXIP002](docs/proposals/BXIP002-nsh-unified-native-architecture.md))

```text
Cargo.toml                           # Workspace root + ShareX/nsh exact commit pin
nsh.json                             # NSH app manifest ("rust": "crates/xerahs-app", "root": "App")
theme.json                           # Semantic shadcn cssVars theme tokens (light & dark)
DESIGN.md                            # XerahS NSH design system & motion inventory
product-contract/                    # English Product Contract (source of product truth)
conformance/                         # Shared conformance runner & JSON reports
crates/
  xerahs-core/                       # Pure Rust domain engine (zero UI/OS deps)
  xerahs-platform/                   # OS capture, clipboard, and shell traits + Linux/headless impls
  xerahs-app/                        # NSH Rust GUI app (ui/, pages/, shell, nav, store, Headless tests)
  xerahs-conformance-adapter/        # Thin CLI adapter linking xerahs-core directly
```

## Build, Run & Verify

```sh
# Run all unit tests, NSH Headless UI tests, and the grow-together fork-pin test
XERAHS_HEADLESS=1 cargo test --workspace

# Run the native desktop app (GTK 4 on Linux, AppKit on macOS, Win32 on Windows)
cargo run -p xerahs-app

# Run the full English Product Contract conformance suite (all 9 vector capabilities)
cargo build -p xerahs-conformance-adapter
ADAPTER=$(cargo metadata --format-version 1 --no-deps | python3 -c "import sys,json; print(json.load(sys.stdin)['target_directory'])")/debug/xerahs-conformance-adapter
python3 conformance/runner/xerahs_conformance.py --adapter "$ADAPTER" --platform linux --edition nsh --report conformance/reports/nsh-conformance.json
```
