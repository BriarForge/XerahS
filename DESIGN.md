# XerahS Design System (NSH)

## Targets

- **Desktop (primary)**: Linux (GTK 4 + Wayland layer-shell), macOS (AppKit), Windows (Win32/Direct2D). Compact pointer density, persistent sidebar navigation (`220px`), keyboard shortcuts, native tray/menu bar.
- **Mobile**: iOS (UIKit) and Android (Android Views). Adaptive navigation stack (`when(desktop, ..)`), 44pt+ touch targets, share-intake workflow (`MOBILE-PLATFORM-001`).

## Semantic Theme Tokens

All UI colors live exclusively in `theme.json` and are consumed via `theme()` in `crates/xerahs-app/src/ui/`. Zero raw hex/RGBA/HSLA literals appear in presentation code (user-selected annotation/canvas colors remain data).

## Motion Inventory

Per NSH Design Guides, every state change names its tool and tokens and honors reduced motion:

| Surface | State change | Tool & tokens |
|---|---|---|
| `ui::btn` | Hover background wash, press opacity/scale | `hover` / `active` state styles (`fast`: 120ms ease-out) |
| `ui::nav_item` | Active route highlight & hover wash | `theme().sidebar_accent` / `theme().sidebar_primary` (`fast`: 120ms) |
| `ui::toggle_row` | Switch thumb slide & track tint | `nsh_base::switch` styled track/thumb parts (`fast`: 140ms) |
| `shell` | Page route swap | Reactive route binding (`when`/`match`) with crisp cross-content update |
| `pages::capture` | Capture trigger feedback & pipeline status badge | Status chip reactive state (`standard`: 180ms) |
| `pages::editor` | Active tool selection, canvas zoom/pan, undo/redo feedback | Reactive tool pill + `Canvas` repaint (`draw_image_src`) |
| `pages::history` | Virtualized `List` scroll & item selection | Native `nsh_core::list` recycling, selected row border/tint |
| `pages::settings` | Tab switching & live filename pattern preview | `nsh_base::tabs` + instant reactive `FILENAME-GENERATION-001` preview |
