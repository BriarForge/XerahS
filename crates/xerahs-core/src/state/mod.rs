//! Explicit, pure state machines and typed command registry for XerahS.
//!
//! Eliminates implicit stringly-typed state across Capture, Editor, History Undo,
//! Settings validation, and keyboard/button command dispatch.

use crate::uploads::HistoryEntry;
use serde::{Deserialize, Serialize};

/// Supported capture modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureKind {
    Region,
    FullScreen,
    ActiveWindow,
}

impl CaptureKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Region => "Region",
            Self::FullScreen => "Full Screen",
            Self::ActiveWindow => "Active Window",
        }
    }
}

/// Explicit capture lifecycle state machine (replaces implicit `last_status: String`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureLifecycle {
    Idle,
    Capturing {
        kind: CaptureKind,
    },
    Completed {
        kind: CaptureKind,
        filename: String,
        width: u32,
        height: u32,
        actions_ok: usize,
    },
    Cancelled {
        kind: CaptureKind,
    },
    Failed {
        kind: CaptureKind,
        code: String,
        message: String,
    },
}

/// Events driving [`CaptureLifecycle`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureEvent {
    Begin(CaptureKind),
    Complete {
        filename: String,
        width: u32,
        height: u32,
        actions_ok: usize,
    },
    Cancel,
    Fail {
        code: String,
        message: String,
    },
    Reset,
}

impl CaptureLifecycle {
    /// Pure, total state transition function.
    pub fn transition(self, event: CaptureEvent) -> Self {
        match (self, event) {
            (_, CaptureEvent::Begin(kind)) => Self::Capturing { kind },
            (
                Self::Capturing { kind },
                CaptureEvent::Complete {
                    filename,
                    width,
                    height,
                    actions_ok,
                },
            ) => Self::Completed {
                kind,
                filename,
                width,
                height,
                actions_ok,
            },
            (Self::Capturing { kind }, CaptureEvent::Cancel) => Self::Cancelled { kind },
            (Self::Capturing { kind }, CaptureEvent::Fail { code, message }) => Self::Failed {
                kind,
                code,
                message,
            },
            (_, CaptureEvent::Reset) => Self::Idle,
            (state, _) => state,
        }
    }

    pub fn summary(&self) -> String {
        match self {
            Self::Idle => "Ready".to_owned(),
            Self::Capturing { kind } => format!("Capturing {}…", kind.label()),
            Self::Completed {
                kind,
                filename,
                width,
                height,
                actions_ok,
            } => format!(
                "{} captured ({width}x{height}) → {filename} ({actions_ok} actions ok)",
                kind.label()
            ),
            Self::Cancelled { kind } => format!("{} capture cancelled", kind.label()),
            Self::Failed {
                kind,
                code,
                message,
            } => format!("{} capture failed [{code}]: {message}", kind.label()),
        }
    }
}

/// Typed annotation tool enum (replaces raw `String` tool names).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnnotationTool {
    Select,
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Highlighter,
    Text,
    Step,
    Spotlight,
    Blur,
    Pixelate,
    Crop,
}

impl AnnotationTool {
    pub const ALL: &'static [Self] = &[
        Self::Select,
        Self::Rectangle,
        Self::Ellipse,
        Self::Line,
        Self::Arrow,
        Self::Highlighter,
        Self::Text,
        Self::Step,
        Self::Spotlight,
        Self::Blur,
        Self::Pixelate,
        Self::Crop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Line => "Line",
            Self::Arrow => "Arrow",
            Self::Highlighter => "Highlighter",
            Self::Text => "Text",
            Self::Step => "Step",
            Self::Spotlight => "Spotlight",
            Self::Blur => "Blur",
            Self::Pixelate => "Pixelate",
            Self::Crop => "Crop",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Select => "tool-select",
            Self::Rectangle => "tool-rectangle",
            Self::Ellipse => "tool-ellipse",
            Self::Line => "tool-line",
            Self::Arrow => "tool-arrow",
            Self::Highlighter => "tool-highlighter",
            Self::Text => "tool-text",
            Self::Step => "tool-step",
            Self::Spotlight => "tool-spotlight",
            Self::Blur => "tool-blur",
            Self::Pixelate => "tool-pixelate",
            Self::Crop => "tool-crop",
        }
    }
}

/// Explicit editor persistence state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorSaveState {
    Clean,
    Dirty,
}

impl EditorSaveState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "Saved",
            Self::Dirty => "Unsaved changes",
        }
    }
}

/// Optimistic Undo banner state machine for destructive History deletions (`desktop-native-ui` §5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UndoBannerState {
    #[default]
    Hidden,
    PendingHistoryRestore {
        entry: HistoryEntry,
        index: usize,
    },
}

impl UndoBannerState {
    pub fn record_delete(entry: HistoryEntry, index: usize) -> Self {
        Self::PendingHistoryRestore { entry, index }
    }

    pub fn dismiss(&mut self) {
        *self = Self::Hidden;
    }

    pub fn take_restore(&mut self) -> Option<(HistoryEntry, usize)> {
        match std::mem::take(self) {
            Self::Hidden => None,
            Self::PendingHistoryRestore { entry, index } => Some((entry, index)),
        }
    }
}

/// Settings tab state machine (`desktop-native-ui` §3: grouped form per tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Capture,
    Editor,
}

impl SettingsTab {
    pub const ALL: &'static [Self] = &[Self::General, Self::Capture, Self::Editor];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Capture => "Capture",
            Self::Editor => "Editor",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::General => "settings-tab-general",
            Self::Capture => "settings-tab-capture",
            Self::Editor => "settings-tab-editor",
        }
    }
}

/// Live validation state for `FILENAME-GENERATION-001` pattern input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternValidation {
    Valid { preview: String },
    Invalid { code: String, offset: usize },
}

/// Strongly-typed setting toggle keys (eliminates raw string keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureSettingKey {
    SaveImage,
    CopyImage,
    OpenEditor,
    Upload,
    CopyUrl,
    QuickConfirm,
    WindowSnapping,
}

/// Central command registry (`desktop-native-ui` §2.3 Command map).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommand {
    CaptureRegion,
    CaptureScreen,
    CaptureWindow,
    OpenEditor,
    EditorAddRect,
    EditorUndo,
    EditorRedo,
    EditorSave,
    UndoHistoryDelete,
    OpenSettings,
}

impl AppCommand {
    pub fn id(self) -> &'static str {
        match self {
            Self::CaptureRegion => "cmd-capture-region",
            Self::CaptureScreen => "cmd-capture-screen",
            Self::CaptureWindow => "cmd-capture-window",
            Self::OpenEditor => "cmd-open-editor",
            Self::EditorAddRect => "cmd-editor-add-rect",
            Self::EditorUndo => "cmd-editor-undo",
            Self::EditorRedo => "cmd-editor-redo",
            Self::EditorSave => "cmd-editor-save",
            Self::UndoHistoryDelete => "cmd-undo-history-delete",
            Self::OpenSettings => "cmd-open-settings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::CaptureRegion => "Capture Region",
            Self::CaptureScreen => "Full Screen",
            Self::CaptureWindow => "Active Window",
            Self::OpenEditor => "Open Editor",
            Self::EditorAddRect => "Add Rectangle",
            Self::EditorUndo => "Undo",
            Self::EditorRedo => "Redo",
            Self::EditorSave => "Save + .xann",
            Self::UndoHistoryDelete => "Undo Delete",
            Self::OpenSettings => "Settings",
        }
    }

    pub fn shortcut_hint(self) -> &'static str {
        match self {
            Self::CaptureRegion => "Print",
            Self::CaptureScreen => "Ctrl+Print",
            Self::CaptureWindow => "Alt+Print",
            Self::OpenEditor => "Ctrl+2",
            Self::EditorAddRect => "R",
            Self::EditorUndo => "Ctrl+Z",
            Self::EditorRedo => "Ctrl+Shift+Z",
            Self::EditorSave => "Ctrl+S",
            Self::UndoHistoryDelete => "Ctrl+Z",
            Self::OpenSettings => "Ctrl+,",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_lifecycle_transitions_cleanly() {
        let s = CaptureLifecycle::Idle;
        let s = s.transition(CaptureEvent::Begin(CaptureKind::Region));
        assert_eq!(s, CaptureLifecycle::Capturing { kind: CaptureKind::Region });
        let s = s.transition(CaptureEvent::Complete {
            filename: "shot.png".to_owned(),
            width: 800,
            height: 600,
            actions_ok: 2,
        });
        assert!(s.summary().contains("shot.png"));
        let s = s.transition(CaptureEvent::Begin(CaptureKind::FullScreen));
        let s = s.transition(CaptureEvent::Cancel);
        assert_eq!(s, CaptureLifecycle::Cancelled { kind: CaptureKind::FullScreen });
    }

    #[test]
    fn undo_banner_restores_deleted_history_once() {
        let entry = HistoryEntry {
            id: "h1".to_owned(),
            timestamp: "2026-12-17".to_owned(),
            filename: "shot.png".to_owned(),
            file_path: None,
            url: None,
            destination: None,
            width: 100,
            height: 100,
            kind: "Region".to_owned(),
        };
        let mut banner = UndoBannerState::record_delete(entry.clone(), 0);
        assert_eq!(banner.take_restore(), Some((entry, 0)));
        assert_eq!(banner, UndoBannerState::Hidden);
        assert_eq!(banner.take_restore(), None);
    }
}
