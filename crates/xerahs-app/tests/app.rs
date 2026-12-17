//! Headless NSH UI tests verifying explicit state machines, desktop-native-ui controls,
//! live Canvas editor, Optimistic Undo + empty state, and tabbed Settings via stable IDs.

use nsh_core::{Points, Size};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

fn desktop_config() -> EngineConfig {
    let mut cfg = EngineConfig::new(Root::of::<xerahs_app::App>());
    cfg.viewport = Size::new(Points(1280.0), Points(800.0));
    cfg
}

#[test]
fn app_mounts_and_navigates_all_surfaces_via_stable_ids() {
    let mut app = Headless::start(desktop_config()).unwrap();
    app.wait_for("XerahS").unwrap();
    app.wait_for("Capture Actions").unwrap();

    // Image Editor: full-viewport interactive Canvas, typed tool tabs, zoom, effects, undo/redo, save
    app.press("id:nav-editor").unwrap();
    app.wait_for("Effects:").unwrap();
    app.press("id:zoom-in").unwrap();
    app.press("id:zoom-fit").unwrap();
    app.press("id:tool-arrow").unwrap();
    app.press("id:cmd-editor-add-rect").unwrap();
    app.wait_for("Added rectangle #1 in editor").unwrap();
    app.press("id:fx-grayscale").unwrap();
    app.wait_for("Applied effect: Grayscale").unwrap();
    app.press("id:cmd-editor-undo").unwrap();
    app.wait_for("Undid last editor operation").unwrap();
    app.press("id:cmd-editor-redo").unwrap();
    app.wait_for("Redid editor operation").unwrap();
    app.press("id:cmd-editor-save").unwrap();
    app.wait_for("Saved raster image and .xann annotation sidecar").unwrap();

    // History: optimistic delete -> empty state -> undo restore
    app.press("id:nav-history").unwrap();
    app.wait_for("20261217T0800_welcome.png").unwrap();
    app.press("id:delete-seed-1").unwrap();
    app.wait_for("No captures yet").unwrap();
    app.wait_for("Deleted 20261217T0800_welcome.png").unwrap();
    app.press("id:cmd-undo-history-delete").unwrap();
    app.wait_for("20261217T0800_welcome.png").unwrap();

    // Workflows, Destinations, Tools
    app.press("id:nav-workflows").unwrap();
    app.wait_for("Configured Workflows").unwrap();

    app.press("id:nav-destinations").unwrap();
    app.wait_for("Configured Destinations").unwrap();

    app.press("id:nav-tools").unwrap();
    app.wait_for("SHA-256 Hash Calculator").unwrap();

    // Tabbed Settings (General -> Capture -> Editor)
    app.press("id:nav-settings").unwrap();
    app.wait_for("Filename Generation (FILENAME-GENERATION-001)").unwrap();
    app.press("id:settings-tab-capture").unwrap();
    app.wait_for("Region Capture (REGION-CAPTURE-001)").unwrap();
    app.press("id:settings-tab-editor").unwrap();
    app.wait_for("Editor Defaults (EDITOR-SETTINGS-001)").unwrap();
}

#[test]
fn quick_capture_drives_lifecycle_and_updates_editor_canvas() {
    let mut app = Headless::start(desktop_config()).unwrap();
    app.wait_for("XerahS").unwrap();
    app.press("id:cmd-capture-region").unwrap();
    app.press("id:nav-editor").unwrap();
    app.wait_for("Canvas 640x360 (rev 2) — 0 vector annotation(s)").unwrap();
}
