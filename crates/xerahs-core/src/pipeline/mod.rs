//! `POST-CAPTURE-ACTIONS-001`: Ordered post-capture action pipeline and legacy flag mapping.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Normative action metadata (PCA-017).
#[derive(Debug, Clone, Copy)]
pub struct ActionSpec {
    pub id: &'static str,
    pub legacy_flags: &'static [&'static str],
    pub kind: &'static str,
    pub requires: &'static [&'static str],
    pub produces: &'static [&'static str],
    pub interruptible: bool,
}

/// Normative action catalogue in execution order (`actions.json`).
pub const CATALOGUE: &[ActionSpec] = &[
    ActionSpec { id: "quick-task-menu", legacy_flags: &["ShowQuickTaskMenu"], kind: "selection", requires: &["working-media"], produces: &[], interruptible: true },
    ActionSpec { id: "after-capture-window", legacy_flags: &["ShowAfterCaptureWindow"], kind: "selection", requires: &["working-media"], produces: &[], interruptible: true },
    ActionSpec { id: "image-effects", legacy_flags: &["AddImageEffects"], kind: "transformation", requires: &["working-media"], produces: &["working-media"], interruptible: true },
    ActionSpec { id: "annotation", legacy_flags: &["AnnotateMedia", "AnnotateImage"], kind: "transformation", requires: &["working-media"], produces: &["working-media", "annotation.document"], interruptible: true },
    ActionSpec { id: "save", legacy_flags: &["SaveImageToFile"], kind: "output", requires: &["working-media"], produces: &["save.file"], interruptible: false },
    ActionSpec { id: "save-as", legacy_flags: &["SaveImageToFileWithDialog"], kind: "output", requires: &["working-media"], produces: &["save-as.file"], interruptible: true },
    ActionSpec { id: "save-thumbnail", legacy_flags: &["SaveThumbnailImageToFile"], kind: "output", requires: &["working-media"], produces: &["thumbnail.file"], interruptible: false },
    ActionSpec { id: "image-clipboard", legacy_flags: &["CopyImageToClipboard"], kind: "output", requires: &["working-media"], produces: &[], interruptible: false },
    ActionSpec { id: "before-upload-window", legacy_flags: &["ShowBeforeUploadWindow"], kind: "confirmation", requires: &["working-media"], produces: &[], interruptible: true },
    ActionSpec { id: "upload", legacy_flags: &["UploadImageToHost"], kind: "network", requires: &["saved-file|temporary.file"], produces: &["upload.result"], interruptible: false },
    ActionSpec { id: "url-clipboard", legacy_flags: &["CopyURLToClipboard"], kind: "output", requires: &["upload.result"], produces: &[], interruptible: false },
    ActionSpec { id: "ocr", legacy_flags: &["DoOCR"], kind: "analysis", requires: &["working-media"], produces: &["ocr.text"], interruptible: true },
    ActionSpec { id: "ocr-clipboard", legacy_flags: &["CopyOcrTextToClipboard"], kind: "output", requires: &["ocr.text"], produces: &[], interruptible: false },
    ActionSpec { id: "qr-scan", legacy_flags: &["ScanQRCode"], kind: "analysis", requires: &["working-media"], produces: &["qr.text"], interruptible: true },
    ActionSpec { id: "pin", legacy_flags: &["PinToScreen"], kind: "presentation", requires: &["working-media"], produces: &[], interruptible: false },
    ActionSpec { id: "print", legacy_flags: &["SendImageToPrinter"], kind: "output", requires: &["working-media"], produces: &[], interruptible: true },
    ActionSpec { id: "custom-actions", legacy_flags: &["PerformActions"], kind: "external", requires: &["saved-file"], produces: &[], interruptible: false },
    ActionSpec { id: "file-clipboard", legacy_flags: &["CopyFileToClipboard"], kind: "output", requires: &["saved-file"], produces: &[], interruptible: false },
    ActionSpec { id: "path-clipboard", legacy_flags: &["CopyFilePathToClipboard"], kind: "output", requires: &["saved-file"], produces: &[], interruptible: false },
    ActionSpec { id: "reveal", legacy_flags: &["ShowInExplorer"], kind: "presentation", requires: &["saved-file"], produces: &[], interruptible: false },
    ActionSpec { id: "analyze", legacy_flags: &["AnalyzeImage"], kind: "analysis", requires: &["working-media"], produces: &[], interruptible: true },
    ActionSpec { id: "delete", legacy_flags: &["DeleteFile"], kind: "destructive", requires: &["saved-file"], produces: &[], interruptible: false },
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PipelineOptions {
    #[serde(default = "default_true")]
    pub upload_temporary_allowed: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunPipelineInput {
    pub selected: Vec<String>,
    #[serde(default)]
    pub injected_outcomes: BTreeMap<String, Value>,
    #[serde(default)]
    pub options: PipelineOptions,
    #[serde(default)]
    pub cancel_after: Option<String>,
    #[serde(default)]
    pub cancel_during: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionResult {
    pub action: String,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_artifact: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_artifact: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancellation_arrived_during: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineOutput {
    pub pipeline_state: String,
    pub final_working_media: String,
    pub ordered_results: Vec<ActionResult>,
    pub working_media_retained: bool,
}

/// Maps legacy ShareX/XerahS `AfterCaptureTasks` / `AfterUploadTasks` flag names to canonical action IDs in catalogue order (PCA-023, PCA-024).
pub fn map_legacy_flags(legacy_flags: &[String]) -> Vec<String> {
    let flag_set: BTreeSet<&str> = legacy_flags.iter().map(String::as_str).collect();
    CATALOGUE
        .iter()
        .filter(|spec| spec.legacy_flags.iter().any(|f| flag_set.contains(f)))
        .map(|spec| spec.id.to_owned())
        .collect()
}

fn parse_injected(v: Option<&Value>) -> (&str, Option<Vec<String>>) {
    match v {
        None => ("succeeded", None),
        Some(Value::String(s)) => (s.as_str(), None),
        Some(Value::Object(map)) => {
            let st = map.get("state").and_then(Value::as_str).unwrap_or("succeeded");
            let repl = map.get("selected").and_then(Value::as_array).map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            });
            (st, repl)
        }
        _ => ("succeeded", None),
    }
}

/// Runs the normative post-capture pipeline (PCA-001..PCA-024).
pub fn run_pipeline(input: &RunPipelineInput) -> PipelineOutput {
    let mut selected_set: BTreeSet<String> = input.selected.iter().cloned().collect();
    let mut artifacts: BTreeSet<&'static str> = BTreeSet::new();
    artifacts.insert("working-media");

    let mut results = Vec::new();
    let mut final_working_media = "capture".to_owned();
    let mut cancelled = false;
    let mut prevented_any_action = false;
    let mut upload_declined = false;
    let mut saved_file_consumer_failed = false;

    let mut idx = 0usize;
    while idx < CATALOGUE.len() {
        let spec = &CATALOGUE[idx];
        if !selected_set.contains(spec.id) {
            idx += 1;
            continue;
        }

        if cancelled {
            prevented_any_action = true;
            results.push(ActionResult {
                action: spec.id.to_owned(),
                state: "cancelled".to_owned(),
                diagnostic: None,
                missing_artifact: None,
                input_artifact: None,
                cancellation_arrived_during: None,
            });
            idx += 1;
            continue;
        }

        // Before-upload decline skips upload (PCA-020)
        if spec.id == "upload" && upload_declined {
            results.push(ActionResult {
                action: spec.id.to_owned(),
                state: "skipped".to_owned(),
                diagnostic: Some("upload-declined".to_owned()),
                missing_artifact: None,
                input_artifact: None,
                cancellation_arrived_during: None,
            });
            idx += 1;
            continue;
        }

        // Delete guard (PCA-021)
        if spec.id == "delete" && saved_file_consumer_failed {
            results.push(ActionResult {
                action: spec.id.to_owned(),
                state: "skipped".to_owned(),
                diagnostic: Some("delete-guard".to_owned()),
                missing_artifact: None,
                input_artifact: None,
                cancellation_arrived_during: None,
            });
            idx += 1;
            continue;
        }

        // Check artifact dependencies (PCA-018, PCA-019)
        let mut resolved_input_artifact: Option<String> = None;
        let mut missing_artifact: Option<&'static str> = None;

        for &req in spec.requires {
            if req == "saved-file" {
                if artifacts.contains("save.file") {
                    resolved_input_artifact = Some("save.file".to_owned());
                } else if artifacts.contains("save-as.file") {
                    resolved_input_artifact = Some("save-as.file".to_owned());
                } else {
                    missing_artifact = Some("save.file");
                    break;
                }
            } else if req == "saved-file|temporary.file" {
                if artifacts.contains("save.file") {
                    resolved_input_artifact = Some("save.file".to_owned());
                } else if artifacts.contains("save-as.file") {
                    resolved_input_artifact = Some("save-as.file".to_owned());
                } else if input.options.upload_temporary_allowed {
                    artifacts.insert("temporary.file");
                    resolved_input_artifact = Some("temporary.file".to_owned());
                } else {
                    missing_artifact = Some("save.file");
                    break;
                }
            } else if !artifacts.contains(req) {
                missing_artifact = Some(req);
                break;
            }
        }

        if let Some(missing) = missing_artifact {
            results.push(ActionResult {
                action: spec.id.to_owned(),
                state: "skipped".to_owned(),
                diagnostic: Some("dependency-unavailable".to_owned()),
                missing_artifact: Some(missing.to_owned()),
                input_artifact: None,
                cancellation_arrived_during: None,
            });
            idx += 1;
            continue;
        }

        let (outcome_state, replacement_selected) =
            parse_injected(input.injected_outcomes.get(spec.id));
        let cancel_during_this = input.cancel_during.as_deref() == Some(spec.id);
        let cancel_after_this = input.cancel_after.as_deref() == Some(spec.id);

        let actual_state = if cancel_during_this && spec.interruptible {
            cancelled = true;
            "cancelled"
        } else {
            outcome_state
        };

        if actual_state == "succeeded" {
            for &prod in spec.produces {
                artifacts.insert(prod);
            }
            if spec.kind == "transformation" {
                final_working_media = spec.id.to_owned();
            }
            if spec.kind == "selection" {
                if let Some(repl) = replacement_selected {
                    // PCA-023: ignore entries at or before current catalogue position
                    let allowed_after: BTreeSet<&str> = CATALOGUE[idx + 1..]
                        .iter()
                        .map(|s| s.id)
                        .collect();
                    selected_set = repl
                        .into_iter()
                        .filter(|id| allowed_after.contains(id.as_str()))
                        .collect();
                }
            }
        } else if actual_state == "cancelled" {
            if spec.kind == "selection" {
                // PCA-009: cancelling selection window cancels pipeline before mutations
                cancelled = true;
            } else if spec.id == "before-upload-window" {
                // PCA-020: declining upload is not pipeline cancellation
                upload_declined = true;
            }
        } else if actual_state == "failed" {
            if spec.requires.iter().any(|r| r.contains("saved-file")) {
                saved_file_consumer_failed = true;
            }
        }

        let mut cancel_arrived_flag = None;
        if cancel_during_this && !spec.interruptible {
            cancel_arrived_flag = Some(true);
            cancelled = true;
        }
        if cancel_after_this {
            cancelled = true;
        }

        results.push(ActionResult {
            action: spec.id.to_owned(),
            state: actual_state.to_owned(),
            diagnostic: None,
            missing_artifact: None,
            input_artifact: resolved_input_artifact,
            cancellation_arrived_during: cancel_arrived_flag,
        });

        idx += 1;
    }

    let pipeline_state = if prevented_any_action {
        "cancelled".to_owned()
    } else {
        "completed".to_owned()
    };

    PipelineOutput {
        pipeline_state,
        final_working_media,
        ordered_results: results,
        working_media_retained: true,
    }
}
