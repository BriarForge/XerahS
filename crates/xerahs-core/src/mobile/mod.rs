//! `MOBILE-PLATFORM-001`: Mobile share-intake classification and platform-aware pipeline filtering.

use crate::pipeline::{self, ActionResult, PipelineOutput, RunPipelineInput};
use serde_json::{Value, json};

const DESKTOP_ONLY_ACTIONS: &[&str] = &[
    "pin",
    "print",
    "custom-actions",
    "file-clipboard",
    "path-clipboard",
    "reveal",
];

/// MOB-003: Classifies incoming share-sheet items in received order.
pub fn share_intake(input: &Value) -> Value {
    let mut pipelines = Vec::new();
    let mut errors = Vec::new();

    if let Some(items) = input.get("items").and_then(Value::as_array) {
        for (idx, item) in items.iter().enumerate() {
            let readable = item.get("readable").and_then(Value::as_bool).unwrap_or(false);
            let mime = item.get("mime_type").and_then(Value::as_str).unwrap_or("");
            let byte_length = item.get("byte_length").and_then(Value::as_u64);
            let text = item.get("text").and_then(Value::as_str);

            if !readable {
                errors.push(json!({ "item": idx, "diagnostic": "share-item-unsupported" }));
                continue;
            }

            if mime == "text/plain" {
                if let Some(t) = text {
                    let trimmed = t.trim();
                    if trimmed.is_empty() {
                        errors.push(json!({ "item": idx, "diagnostic": "share-item-unsupported" }));
                    } else if is_single_url(trimmed) {
                        pipelines.push(json!({ "item": idx, "kind": "url" }));
                    } else {
                        pipelines.push(json!({ "item": idx, "kind": "text" }));
                    }
                } else {
                    errors.push(json!({ "item": idx, "diagnostic": "share-item-unsupported" }));
                }
                continue;
            }

            if byte_length.unwrap_or(0) == 0 {
                errors.push(json!({ "item": idx, "diagnostic": "share-item-unsupported" }));
                continue;
            }

            let kind = if mime.starts_with("image/") {
                "image"
            } else if mime.starts_with("video/") {
                "video"
            } else {
                "file"
            };
            pipelines.push(json!({ "item": idx, "kind": kind }));
        }
    }

    json!({
        "pipelines": pipelines,
        "errors": errors,
    })
}

fn is_single_url(s: &str) -> bool {
    !s.chars().any(char::is_whitespace)
        && (s.starts_with("http://") || s.starts_with("https://"))
}

/// MOB-002: Runs post-capture pipeline on mobile platforms, honestly skipping desktop-only actions.
pub fn run_mobile_pipeline(input: &RunPipelineInput) -> PipelineOutput {
    let is_mobile = matches!(input.platform.as_deref(), Some("android" | "ios"));
    if !is_mobile {
        return pipeline::run_pipeline(input);
    }

    let mut filtered_input = input.clone();
    filtered_input
        .selected
        .retain(|a| !DESKTOP_ONLY_ACTIONS.contains(&a.as_str()));

    let mut base = pipeline::run_pipeline(&filtered_input);
    let mut skipped_results: Vec<ActionResult> = Vec::new();
    for spec in pipeline::CATALOGUE {
        if input.selected.iter().any(|s| s == spec.id)
            && DESKTOP_ONLY_ACTIONS.contains(&spec.id)
        {
            skipped_results.push(ActionResult {
                action: spec.id.to_owned(),
                state: "skipped".to_owned(),
                diagnostic: Some("platform-not-applicable".to_owned()),
                missing_artifact: None,
                input_artifact: None,
                cancellation_arrived_during: None,
            });
        }
    }

    // Merge back in normative catalogue order
    let mut all = base.ordered_results;
    all.extend(skipped_results);
    all.sort_by_key(|r| {
        pipeline::CATALOGUE
            .iter()
            .position(|s| s.id == r.action)
            .unwrap_or(usize::MAX)
    });
    base.ordered_results = all;
    base
}
