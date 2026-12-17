//! Thin conformance adapter speaking the `xerahs_conformance.py` JSON stdin/stdout protocol.

use serde_json::{Value, json};
use std::io::{self, Read};
use xerahs_core::{capture, editor, filename, mobile, pipeline, settings, workflows};

fn main() {
    let mut buf = String::new();
    if let Err(err) = io::stdin().read_to_string(&mut buf) {
        eprintln!("failed to read stdin: {err}");
        std::process::exit(1);
    }
    let req: Value = match serde_json::from_str(&buf) {
        Ok(v) => v,
        Err(err) => {
            println!(
                "{}",
                json!({ "adapter_error": format!("invalid JSON request: {err}") })
            );
            return;
        }
    };
    let capability = req.get("capability").and_then(Value::as_str).unwrap_or("");
    let operation = req.get("operation").and_then(Value::as_str).unwrap_or("");
    let input = req.get("input").cloned().unwrap_or(Value::Null);

    let out = dispatch(capability, operation, input);
    println!(
        "{}",
        serde_json::to_string(&out).unwrap_or_else(|e| {
            json!({ "adapter_error": format!("serialization error: {e}") }).to_string()
        })
    );
}

fn dispatch(capability: &str, operation: &str, input: Value) -> Value {
    match (capability, operation) {
        // FILENAME-GENERATION-001 & MOBILE-PLATFORM-001 expand
        ("FILENAME-GENERATION-001" | "MOBILE-PLATFORM-001", "expand") => {
            match serde_json::from_value(input) {
                Ok(req) => serde_json::to_value(filename::expand(&req)).unwrap(),
                Err(e) => json!({ "adapter_error": format!("bad filename expand input: {e}") }),
            }
        }
        ("FILENAME-GENERATION-001", "preview") => match serde_json::from_value(input) {
            Ok(req) => serde_json::to_value(filename::preview(&req)).unwrap(),
            Err(e) => json!({ "adapter_error": format!("bad filename preview input: {e}") }),
        },

        // POST-CAPTURE-ACTIONS-001
        ("POST-CAPTURE-ACTIONS-001", "run-pipeline") => match serde_json::from_value(input) {
            Ok(req) => serde_json::to_value(pipeline::run_pipeline(&req)).unwrap(),
            Err(e) => json!({ "adapter_error": format!("bad pipeline input: {e}") }),
        },
        ("POST-CAPTURE-ACTIONS-001", "map-legacy-flags") => {
            let flags: Vec<String> = input
                .get("legacy_flags")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            json!({ "selected": pipeline::map_legacy_flags(&flags) })
        }

        // REGION-CAPTURE-001
        ("REGION-CAPTURE-001", "map-selection") => match serde_json::from_value(input) {
            Ok(req) => match capture::map_selection(&req) {
                Ok(out) => serde_json::to_value(out).unwrap(),
                Err(e) => json!({ "adapter_error": e }),
            },
            Err(e) => json!({ "adapter_error": format!("bad map-selection input: {e}") }),
        },
        ("REGION-CAPTURE-001", "keyboard-adjust") => match serde_json::from_value(input) {
            Ok(req) => serde_json::to_value(capture::keyboard_adjust(&req)).unwrap(),
            Err(e) => json!({ "adapter_error": format!("bad keyboard-adjust input: {e}") }),
        },
        ("REGION-CAPTURE-001", "composite-coverage") => match serde_json::from_value(input) {
            Ok(req) => serde_json::to_value(capture::composite_coverage(&req)).unwrap(),
            Err(e) => json!({ "adapter_error": format!("bad composite-coverage input: {e}") }),
        },
        ("REGION-CAPTURE-001", "last-region") => match serde_json::from_value(input) {
            Ok(req) => capture::validate_last_region(&req),
            Err(e) => json!({ "adapter_error": format!("bad last-region input: {e}") }),
        },
        ("REGION-CAPTURE-001", "state-events") => match serde_json::from_value(input) {
            Ok(req) => capture::run_state_events(&req),
            Err(e) => json!({ "adapter_error": format!("bad state-events input: {e}") }),
        },

        // EDITOR-SESSION-001
        ("EDITOR-SESSION-001", "history") => editor::run_history_op(&input),
        ("EDITOR-SESSION-001", "render") => editor::run_render_op(&input),
        ("EDITOR-SESSION-001", "parse-document") => {
            let doc = input.get("document").unwrap_or(&Value::Null);
            editor::parse_document(doc)
        }
        ("EDITOR-SESSION-001", "round-trip") => {
            let doc = input.get("document").unwrap_or(&Value::Null);
            editor::round_trip_document(doc)
        }
        ("EDITOR-SESSION-001", "sidecar-path") => {
            let raster = input.get("raster_path").and_then(Value::as_str).unwrap_or("");
            let existing: Vec<String> = input
                .get("existing_files")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            editor::resolve_sidecar_path(raster, &existing)
        }
        ("EDITOR-SESSION-001", "save-sidecar") => editor::save_sidecar_policy(&input),

        // EDITOR-ANNOTATIONS-001
        ("EDITOR-ANNOTATIONS-001", "step-format") => {
            let val = input.get("value").and_then(Value::as_i64).unwrap_or(0);
            let style = input.get("style").and_then(Value::as_str).unwrap_or("numeric");
            json!({ "label": editor::step_format(val, style) })
        }
        ("EDITOR-ANNOTATIONS-001", "step-allocation") => {
            let highest = input.get("highest").and_then(Value::as_i64).unwrap_or(0);
            let start = input.get("start").and_then(Value::as_i64).unwrap_or(1);
            let reset = input.get("reset").and_then(Value::as_bool).unwrap_or(false);
            editor::step_allocation(highest, start, reset)
        }

        // EDITOR-CANVAS-001
        ("EDITOR-CANVAS-001", "apply-operations") => editor::apply_canvas_operations(&input),

        // EDITOR-SETTINGS-001
        ("EDITOR-SETTINGS-001", "load-settings") => {
            let stored = input.get("stored").unwrap_or(&Value::Null);
            settings::load_editor_settings(stored)
        }
        ("EDITOR-SETTINGS-001", "recent-files-add") => settings::recent_files_add(&input),
        ("EDITOR-SETTINGS-001", "settings-round-trip") => settings::settings_round_trip(&input),

        // CORE-PLATFORM-001
        ("CORE-PLATFORM-001", "watch-publication-disposition") => {
            workflows::watch_publication_disposition(&input)
        }
        ("CORE-PLATFORM-001", "watch-retain") => match serde_json::from_value(input) {
            Ok(req) => workflows::watch_retain(&req),
            Err(e) => json!({ "adapter_error": format!("bad watch-retain input: {e}") }),
        },
        ("CORE-PLATFORM-001", "scroll-join-disposition") => {
            workflows::scroll_join_disposition(&input)
        }

        // MOBILE-PLATFORM-001
        ("MOBILE-PLATFORM-001", "share-intake") => mobile::share_intake(&input),
        ("MOBILE-PLATFORM-001", "run-pipeline") => match serde_json::from_value(input) {
            Ok(req) => serde_json::to_value(mobile::run_mobile_pipeline(&req)).unwrap(),
            Err(e) => json!({ "adapter_error": format!("bad mobile pipeline input: {e}") }),
        },

        _ => json!({ "adapter_error": format!("unimplemented operation {capability}/{operation}") }),
    }
}
