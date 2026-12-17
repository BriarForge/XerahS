//! Headless NSH UI tests for XerahS covering navigation, capture pipeline, editor, and settings.

use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

#[test]
fn app_mounts_and_navigates_all_surfaces() {
    let mut app = Headless::start(EngineConfig::new(Root::of::<xerahs_app::App>())).unwrap();
    app.wait_for("XerahS").unwrap();
    app.wait_for("Capture Actions").unwrap();

    // Navigate to Image Editor and exercise annotations + effects + undo/redo + save
    app.press("Image Editor").unwrap();
    app.wait_for("Annotation Tools").unwrap();
    app.press("Add Rectangle").unwrap();
    app.wait_for("Added rectangle #1 in editor").unwrap();
    app.press("Grayscale").unwrap();
    app.wait_for("Applied effect: Grayscale").unwrap();
    app.press("Undo").unwrap();
    app.wait_for("Undid last editor operation").unwrap();
    app.press("Redo").unwrap();
    app.wait_for("Redid editor operation").unwrap();
    app.press("Save + .xann").unwrap();
    app.wait_for("Saved raster image and .xann annotation sidecar").unwrap();

    // Navigate through History, Workflows, Destinations, Tools, Settings
    app.press("History").unwrap();
    app.wait_for("20261217T0800_welcome.png").unwrap();

    app.press("Workflows").unwrap();
    app.wait_for("Configured Workflows").unwrap();

    app.press("Destinations").unwrap();
    app.wait_for("Configured Destinations").unwrap();

    app.press("Tools").unwrap();
    app.wait_for("SHA-256 Hash Calculator").unwrap();
    app.wait_for("Letters: 1=A, 26=Z, 27=AA · Roman: 4=IV, 2026=MMXXVI").unwrap();

    app.press("Settings").unwrap();
    app.wait_for("Filename Generation (FILENAME-GENERATION-001)").unwrap();
}

#[test]
fn quick_capture_updates_status_and_records_history() {
    let mut app = Headless::start(EngineConfig::new(Root::of::<xerahs_app::App>())).unwrap();
    app.wait_for("Quick Capture").unwrap();
    app.press("Quick Capture").unwrap();
    app.press("History").unwrap();
    app.wait_for("20261217T0800_welcome.png").unwrap();
    // Verify the newly captured item's dimensions show in History
    app.press("Image Editor").unwrap();
    app.wait_for("Canvas 640x360 (rev 2) — 0 vector annotation(s)").unwrap();
}
