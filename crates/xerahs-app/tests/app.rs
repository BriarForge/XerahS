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
    // Consolidated Home + History view opens immediately on launch
    app.wait_for("20261217T0800_welcome.png").unwrap();

    // Consolidated History on main view: optimistic delete -> empty state -> undo restore -> Grid+Preview & List+Preview
    app.press("id:delete-seed-1").unwrap();
    app.wait_for("No captures yet").unwrap();
    app.wait_for("Deleted 20261217T0800_welcome.png").unwrap();
    app.press("id:cmd-undo-history-delete").unwrap();
    app.wait_for("20261217T0800_welcome.png").unwrap();
    app.press("id:history-view-grid-preview").unwrap();
    app.wait_for("Open in Editor").unwrap();
    app.press("id:history-view-list-preview").unwrap();
    app.wait_for("Open in Editor").unwrap();
    app.press("id:history-view-grid").unwrap();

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

    // Workflows, Destinations, Tools
    app.press("id:nav-workflows").unwrap();
    app.wait_for("Global Hotkeys").unwrap();

    app.press("id:nav-destinations").unwrap();
    app.wait_for("Configured Destinations").unwrap();

    app.press("id:nav-tools").unwrap();
    app.wait_for("SHA-256 & SHA-512 Hash Calculator").unwrap();
    app.wait_for("Color Converter (Hex · RGB · HSL)").unwrap();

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

#[test]
fn workflow_hotkey_configuration_validates_and_runs_region_capture() {
    let mut app = Headless::start(desktop_config()).unwrap();
    app.wait_for("XerahS").unwrap();

    // Open Workflows and click the Capture Region shortcut button to enter press-to-record mode
    app.press("id:nav-workflows").unwrap();
    app.wait_for("Global Hotkeys").unwrap();
    app.press("id:record-wf-capture-region").unwrap();
    app.wait_for("Press a hotkey…").unwrap();

    // Manual override input is also available while recording
    app.clear("id:hotkey-input-capture-region").unwrap();
    app.type_text("id:hotkey-input-capture-region", "Ctrl+Shift+X")
        .unwrap();
    app.wait_for("Hotkey for 'Capture Region' set to Ctrl+Shift+X")
        .unwrap();
    app.press("id:done-rec-capture-region").unwrap();
    app.wait_for("Ctrl+Shift+X").unwrap();

    // Run workflow and confirm region capture updated canvas
    app.press("id:run-wf-capture-region").unwrap();
    app.press("id:nav-editor").unwrap();
    app.wait_for("Canvas 640x360 (rev 2) — 0 vector annotation(s)")
        .unwrap();

    // Toggle per-workflow Annotate pill on and verify feedback
    app.press("id:nav-workflows").unwrap();
    app.press("id:wf-act-capture-region-annotation").unwrap();
    app.wait_for("Workflow 'Capture Region': annotation on").unwrap();

    // Clear and disable workflow
    app.press("id:clear-wf-capture-region").unwrap();
    app.wait_for("Cleared hotkey for 'Capture Region'").unwrap();
    app.press("id:toggle-wf-capture-region").unwrap();
    app.wait_for("Workflow 'Capture Region' disabled").unwrap();
}

#[test]
fn editor_tools_effects_sxcu_import_and_recording_flow() {
    let mut app = Headless::start(desktop_config()).unwrap();
    app.wait_for("XerahS").unwrap();

    // Screen recording start/stop lifecycle
    app.press("id:cmd-record-screen").unwrap();
    app.wait_for("Stop Recording").unwrap();
    app.press("id:cmd-record-screen").unwrap();
    app.wait_for("Record (MP4)").unwrap();

    // Editor: new tools, effects, canvas transforms, stroke/step/format controls
    app.press("id:nav-editor").unwrap();
    app.press("id:tool-ellipse").unwrap();
    app.press("id:tool-spotlight").unwrap();
    app.press("id:fx-contrast").unwrap();
    app.wait_for("Applied effect: Contrast +32").unwrap();
    app.press("id:fx-border").unwrap();
    app.wait_for("Applied effect: Border 4px").unwrap();
    app.press("id:canvas-rotate").unwrap();
    app.wait_for("Rotated canvas 90° CW (200x320)").unwrap();
    app.press("id:canvas-fliph").unwrap();
    app.wait_for("Flipped canvas horizontally").unwrap();
    app.press("id:fmt-webp").unwrap();
    app.wait_for("Export format set to WEBP").unwrap();

    // Destinations: import valid .sxcu JSON
    app.press("id:nav-destinations").unwrap();
    app.type_text(
        "id:sxcu-import-input",
        r#"{"Name":"ImgFish","RequestURL":"https://img.fish/api/upload","URL":"$json:data.url$"}"#,
    )
    .unwrap();
    app.press("id:sxcu-import-btn").unwrap();
    app.wait_for("Imported .sxcu uploader 'ImgFish'").unwrap();
    app.wait_for("ImgFish").unwrap();
}

#[test]
fn mobile_viewport_and_ocr_tools_work_cleanly() {
    let mut cfg = EngineConfig::new(Root::of::<xerahs_app::App>());
    cfg.viewport = Size::new(Points(420.0), Points(844.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("XerahS").unwrap();

    // Tools: OCR dependency gate + QR preview + Color converter
    app.press("id:nav-tools").unwrap();
    app.wait_for("OCR Text Extractor (EU-004)").unwrap();
    app.press("id:tools-run-ocr").unwrap();
    app.wait_for("XerahS OCR headless text").unwrap();
}

#[test]
fn multi_instance_destinations_and_file_routing_flow() {
    let mut app = Headless::start(desktop_config()).unwrap();
    app.wait_for("XerahS").unwrap();

    app.press("id:nav-destinations").unwrap();
    app.wait_for("Built-In Uploaders (Zero Plugin DLLs)").unwrap();

    // Create a second built-in Amazon S3 instance (no DLL plugins needed)
    app.press("id:add-s3-instance").unwrap();
    app.wait_for("Created built-in S3 instance 'Amazon S3 #2'").unwrap();

    // Rename the second S3 instance and customize its prefix for Text uploads
    app.clear("id:dest-name-amazon-s3-2").unwrap();
    app.type_text("id:dest-name-amazon-s3-2", "S3 Text").unwrap();
    app.clear("id:dest-prefix-amazon-s3-2").unwrap();
    app.type_text("id:dest-prefix-amazon-s3-2", "ShareX/text/%y-%mo")
        .unwrap();

    // Route Text category to "S3 Text" by cycling: Default -> img.fish -> Amazon S3 -> S3 Text
    app.press("id:route-cat-text").unwrap();
    app.press("id:route-cat-text").unwrap();
    app.press("id:route-cat-text").unwrap();
    app.wait_for("Route Text → S3 Text").unwrap();

    // Verify live route tester resolves notes.md -> Category Text -> S3 Text
    app.clear("id:route-preview-input").unwrap();
    app.type_text("id:route-preview-input", "notes.md").unwrap();
    app.wait_for("Category Text → S3 Text  (s3.amazonaws.com [ShareX/text/%y-%mo])")
        .unwrap();

    // Add a direct extension override for .md -> img.fish and verify it beats the category route
    app.type_text("id:route-ext-input", "md").unwrap();
    app.press("id:route-ext-add").unwrap();
    app.wait_for("Added extension route .md → img.fish").unwrap();
    app.wait_for("Extension .md → img.fish  (https://img.fish/up)")
        .unwrap();

    // About page: two-column layout, Copy System Info, and A/B updater + Restart effect -> Home sweep
    app.press("id:nav-about").unwrap();
    app.wait_for("Updates (A/B Slots)").unwrap();
    app.wait_for("Dependencies & Runtime").unwrap();
    app.wait_for("Copy System Info").unwrap();
    app.press("id:about-copy-sysinfo").unwrap();
    app.wait_for("Copied!").unwrap();
    app.press("id:about-preview-restart-fx").unwrap();
    app.wait_for("Restart").unwrap();
    app.press("id:sidebar-update-action").unwrap();
    app.wait_for("Grid + Preview").unwrap();
    app.wait_for("A/B slot switch preview complete (now on Slot B)").unwrap();
}
