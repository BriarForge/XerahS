//! Upload destinations, bounded history store, and secret-free credential references.

use serde::{Deserialize, Serialize};

/// Configured upload destination (secrets live only in OS keychain / credential store).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadDestination {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub endpoint: String,
    pub enabled: bool,
    pub is_default: bool,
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
            },
            Self {
                id: "custom-http".to_owned(),
                name: "Custom HTTP Uploader (.sxcu)".to_owned(),
                kind: "http".to_owned(),
                endpoint: "https://example.invalid/upload".to_owned(),
                enabled: false,
                is_default: false,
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
