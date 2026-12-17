//! Upload destinations, bounded history store, and secret-free credential references.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// ShareX `.sxcu` custom uploader definition (`COMPATIBILITY-CATALOG-001`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomUploaderConfig {
    #[serde(rename = "Version", default)]
    pub version: String,
    #[serde(rename = "Name", default)]
    pub name: String,
    #[serde(rename = "DestinationType", default)]
    pub destination_type: String,
    #[serde(rename = "RequestMethod", default = "default_post")]
    pub request_method: String,
    #[serde(rename = "RequestURL", default)]
    pub request_url: String,
    #[serde(rename = "Headers", default)]
    pub headers: BTreeMap<String, String>,
    #[serde(rename = "Body", default = "default_multipart")]
    pub body: String,
    #[serde(rename = "Arguments", default)]
    pub arguments: BTreeMap<String, String>,
    #[serde(rename = "FileFormName", default = "default_file_form")]
    pub file_form_name: String,
    #[serde(rename = "URL", default)]
    pub url_template: String,
    #[serde(rename = "DeletionURL", default)]
    pub deletion_url_template: String,
}

fn default_post() -> String {
    "POST".to_owned()
}
fn default_multipart() -> String {
    "MultipartFormData".to_owned()
}
fn default_file_form() -> String {
    "file".to_owned()
}

/// Parses and validates a ShareX `.sxcu` JSON document.
/// Rejects non-HTTP(S) endpoints to uphold `ROOT-SECURITY-001`.
pub fn parse_sxcu(raw: &str) -> Result<CustomUploaderConfig, String> {
    let mut cfg: CustomUploaderConfig =
        serde_json::from_str(raw).map_err(|e| format!("Invalid .sxcu JSON: {e}"))?;
    let url = cfg.request_url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("RequestURL must use http:// or https://".to_owned());
    }
    if cfg.name.trim().is_empty() {
        cfg.name = url
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("Custom Uploader")
            .to_owned();
    }
    Ok(cfg)
}

/// Evaluates a ShareX `.sxcu` URL template such as `$json:data.url$` or `$response$`.
pub fn extract_sxcu_url(template: &str, response_body: &str) -> Option<String> {
    let trimmed = template.trim();
    if trimmed.is_empty() || trimmed == "$response$" {
        let out = response_body.trim();
        return (!out.is_empty()).then(|| out.to_owned());
    }
    if let Some(rest) = trimmed.strip_prefix("$json:") {
        if let Some(path) = rest.strip_suffix('$') {
            let val: serde_json::Value = serde_json::from_str(response_body).ok()?;
            let mut cur = &val;
            for seg in path.split('.') {
                if let Ok(idx) = seg.parse::<usize>() {
                    cur = cur.get(idx)?;
                } else {
                    cur = cur.get(seg)?;
                }
            }
            return cur.as_str().map(ToOwned::to_owned);
        }
    }
    Some(trimmed.to_owned())
}

/// Configured upload destination (secrets live only in OS keychain / credential store).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadDestination {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub endpoint: String,
    pub enabled: bool,
    pub is_default: bool,
    #[serde(default)]
    pub sxcu: Option<CustomUploaderConfig>,
}

impl UploadDestination {
    pub fn defaults() -> Vec<Self> {
        vec![
            Self {
                id: "local-folder".to_owned(),
                name: "Local Pictures Folder".to_owned(),
                kind: "filesystem".to_owned(),
                endpoint: "~/Pictures/XerahS".to_owned(),
                enabled: true,
                is_default: true,
                sxcu: None,
            },
            Self {
                id: "custom-http".to_owned(),
                name: "Custom HTTP Uploader (.sxcu)".to_owned(),
                kind: "http".to_owned(),
                endpoint: "https://example.invalid/upload".to_owned(),
                enabled: false,
                is_default: false,
                sxcu: None,
            },
        ]
    }
}

/// One capture or upload history item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub filename: String,
    pub file_path: Option<String>,
    pub url: Option<String>,
    pub width: u32,
    pub height: u32,
    pub kind: String,
}

/// Bounded history store respecting CORE-027 retention limits.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
    pub max_entries: usize,
}

impl HistoryStore {
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        self.entries.insert(0, entry);
        if self.entries.len() > self.max_entries {
            self.entries.truncate(self.max_entries);
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.entries.retain(|e| e.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_sxcu_validates_scheme_and_extracts_json_url() {
        let raw = r#"{
            "Version": "15.0.0",
            "Name": "ImgFish",
            "RequestMethod": "POST",
            "RequestURL": "https://img.fish/api/upload",
            "Body": "MultipartFormData",
            "FileFormName": "file",
            "URL": "$json:data.url$"
        }"#;
        let cfg = parse_sxcu(raw).unwrap();
        assert_eq!(cfg.name, "ImgFish");
        assert_eq!(cfg.file_form_name, "file");
        let extracted = extract_sxcu_url(&cfg.url_template, r#"{"data":{"url":"https://img.fish/abc.png"}}"#);
        assert_eq!(extracted.as_deref(), Some("https://img.fish/abc.png"));

        let bad = r#"{"Name":"Bad","RequestURL":"file:///etc/passwd"}"#;
        assert!(parse_sxcu(bad).is_err());
    }
}
