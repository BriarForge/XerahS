//! `CORE-PLATFORM-001` & `WORKFLOW-CATALOG-001`: Watch publication disposition,
//! watch-folder retention (P5 R0-R5), scroll-join confidence disposition, and workflows.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// A user-configured capture/upload workflow (WORKFLOW-CATALOG-001).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workflow {
    pub id: String,
    pub name: String,
    pub hotkey: String,
    pub job: String,
    pub after_capture: Vec<String>,
    pub enabled: bool,
}

impl Workflow {
    pub fn default_presets() -> Vec<Self> {
        vec![
            Self {
                id: "capture-region".to_owned(),
                name: "Capture Region".to_owned(),
                hotkey: "Print".to_owned(),
                job: "RectangleRegion".to_owned(),
                after_capture: vec!["save".to_owned(), "image-clipboard".to_owned()],
                enabled: true,
            },
            Self {
                id: "capture-screen".to_owned(),
                name: "Capture Full Screen".to_owned(),
                hotkey: "Ctrl+Print".to_owned(),
                job: "PrintScreen".to_owned(),
                after_capture: vec!["save".to_owned(), "image-clipboard".to_owned()],
                enabled: true,
            },
            Self {
                id: "capture-edit".to_owned(),
                name: "Capture Region & Annotate".to_owned(),
                hotkey: "Shift+Print".to_owned(),
                job: "RectangleRegion".to_owned(),
                after_capture: vec!["annotation".to_owned(), "save".to_owned(), "image-clipboard".to_owned()],
                enabled: true,
            },
            Self {
                id: "capture-upload".to_owned(),
                name: "Capture & Upload".to_owned(),
                hotkey: "Alt+Print".to_owned(),
                job: "RectangleRegion".to_owned(),
                after_capture: vec!["save".to_owned(), "upload".to_owned(), "url-clipboard".to_owned()],
                enabled: true,
            },
        ]
    }
}

/// CORE-025 P1: Watch publication disposition.
pub fn watch_publication_disposition(input: &Value) -> Value {
    let restart_with_sending = input
        .get("restart_with_sending")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let succeeded = input
        .get("succeeded")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let request_started = input
        .get("request_started")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let http_response_on_every_attempt = input
        .get("http_response_on_every_attempt")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let http_2xx_on_any_attempt = input
        .get("http_2xx_on_any_attempt")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let disposition = if restart_with_sending {
        "unconfirmed"
    } else if succeeded {
        "processed"
    } else if request_started && http_2xx_on_any_attempt {
        "unconfirmed"
    } else if request_started && http_response_on_every_attempt && !http_2xx_on_any_attempt {
        "released"
    } else if request_started {
        "unconfirmed"
    } else {
        "released"
    };

    json!({ "disposition": disposition })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParentIdentity {
    pub device: String,
    pub inode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchFileObs {
    pub key: String,
    pub parent: String,
    #[serde(default)]
    pub before: Option<ParentIdentity>,
    #[serde(default)]
    pub fingerprint: Option<String>,
    #[serde(default)]
    pub after: Option<ParentIdentity>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchRetainInput {
    pub keys: Vec<String>,
    #[serde(default)]
    pub sending_keys: Vec<String>,
    #[serde(default)]
    pub recorded_parents: BTreeMap<String, ParentIdentity>,
    #[serde(default)]
    pub files: Vec<WatchFileObs>,
}

/// CORE-025 P5 R0-R5: Watch checkpoint retention & parent identity adoption.
pub fn watch_retain(input: &WatchRetainInput) -> Value {
    let sending: BTreeSet<&str> = input.sending_keys.iter().map(String::as_str).collect();
    let obs_by_key: BTreeMap<&str, &WatchFileObs> =
        input.files.iter().map(|f| (f.key.as_str(), f)).collect();

    let mut kept: Vec<String> = Vec::new();
    let mut kept_parents_referenced: BTreeSet<String> = BTreeSet::new();
    // Nominations for unrecorded parents: parent -> Vec<ParentIdentity>
    let mut nominations: BTreeMap<String, Vec<ParentIdentity>> = BTreeMap::new();

    for key in &input.keys {
        // R1: sending key must be kept
        if sending.contains(key.as_str()) {
            kept.push(key.clone());
            if let Some(obs) = obs_by_key.get(key.as_str()) {
                kept_parents_referenced.insert(obs.parent.clone());
            }
            continue;
        }
        // R0: key with no observation facts must be kept
        let Some(obs) = obs_by_key.get(key.as_str()) else {
            kept.push(key.clone());
            continue;
        };
        // R2: missing or differing parent observations -> keep
        let (Some(before), Some(after)) = (&obs.before, &obs.after) else {
            kept.push(key.clone());
            kept_parents_referenced.insert(obs.parent.clone());
            continue;
        };
        if before != after {
            kept.push(key.clone());
            kept_parents_referenced.insert(obs.parent.clone());
            continue;
        }
        let stable_obs = before;

        // R3: no recorded identity for parent -> keep; unchanged fingerprint nominates stable parent
        let Some(recorded) = input.recorded_parents.get(&obs.parent) else {
            kept.push(key.clone());
            kept_parents_referenced.insert(obs.parent.clone());
            if obs.fingerprint.as_deref() == Some(key.as_str()) {
                nominations
                    .entry(obs.parent.clone())
                    .or_default()
                    .push(stable_obs.clone());
            }
            continue;
        };

        // R4: recorded identity differs from observed -> keep, never refresh
        if recorded != stable_obs {
            kept.push(key.clone());
            kept_parents_referenced.insert(obs.parent.clone());
            continue;
        }

        // R5: otherwise keep iff fingerprint matches, prune if differs or absent
        if obs.fingerprint.as_deref() == Some(key.as_str()) {
            kept.push(key.clone());
            kept_parents_referenced.insert(obs.parent.clone());
        }
    }

    let mut out_parents: BTreeMap<String, ParentIdentity> = BTreeMap::new();
    for (parent, id) in &input.recorded_parents {
        if kept_parents_referenced.contains(parent) {
            out_parents.insert(parent.clone(), id.clone());
        }
    }
    for (parent, noms) in nominations {
        if !out_parents.contains_key(&parent) && kept_parents_referenced.contains(&parent) {
            if let Some(first) = noms.first() {
                if noms.iter().all(|n| n == first) {
                    out_parents.insert(parent, first.clone());
                }
            }
        }
    }

    json!({
        "kept": kept,
        "parents": out_parents,
    })
}

/// CORE-015: Scroll-join confidence disposition.
pub fn scroll_join_disposition(input: &Value) -> Value {
    let informative_rows = input
        .get("informative_rows")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let agreeing_rows = input
        .get("agreeing_rows")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let best_offset = input
        .get("best_offset")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let runner_up = input
        .get("runner_up_agreement")
        .and_then(Value::as_f64)
        .unwrap_or(1.0);
    let threshold = input
        .get("confidence_threshold")
        .and_then(Value::as_f64)
        .unwrap_or(0.95);

    let accepted = informative_rows >= 8
        && best_offset > 0
        && agreeing_rows >= 0
        && agreeing_rows <= informative_rows
        && {
            let agreement = agreeing_rows as f64 / informative_rows as f64;
            agreement >= threshold && (agreement - runner_up) >= 0.15 - 1e-12
        };

    json!({
        "disposition": if accepted { "accepted" } else { "refused" }
    })
}
