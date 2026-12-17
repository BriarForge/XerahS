//! App-wide reactive store backed by explicit state machines (`xerahs_core::state`).

use chrono::Local;
use nsh_core::{desktop::Shortcut, element::ImageSrc, prelude::*};
use std::collections::BTreeMap;
use std::path::PathBuf;
use xerahs_core::{
    editor::{
        EditorSession, ImageEffectKind, RectAnnotation, apply_effect_region_rgba,
        apply_effect_rgba, crop_rgba, flatten_annotations_rgba, flip_horizontal_rgba,
        flip_vertical_rgba, rotate_90_cw_rgba,
    },
    filename::{self, ExpandInput, ExpansionContext, ParseMode, PreviewOutput},
    pipeline::{self, PipelineOptions, PipelineOutput, RunPipelineInput},
    settings::{ApplicationSettings, write_private_json_atomic},
    state::{
        AnnotationTool, AppCommand, CaptureEvent, CaptureKind, CaptureLifecycle,
        CaptureSettingKey, EditorSaveState, PatternValidation, SettingsTab, UndoBannerState,
    },
    updater::{SlotState, SlotStore, UpdatePhase, is_newer_version, parse_github_release},
    uploads::{ExtensionRoute, FileCategory, HistoryEntry, HistoryStore, RoutingTable, UploadDestination},
    workflows::Workflow,
};

use crate::nav::{self, Route};

/// Live OS global-shortcut registration status for a workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyRegistrationState {
    Disabled,
    Pending,
    Registered,
    Invalid(String),
    Conflict(String),
}

impl HotkeyRegistrationState {
    pub fn badge_label(&self) -> &'static str {
        match self {
            Self::Disabled => "Disabled",
            Self::Pending => "Binding…",
            Self::Registered => "Active",
            Self::Invalid(_) => "Invalid",
            Self::Conflict(_) => "Unavailable",
        }
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Self::Invalid(_) | Self::Conflict(_))
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Self::Registered)
    }
}

/// Validates a user-entered shortcut string (e.g. `"Ctrl+Shift+X"`, `"Print"`)
/// using NSH's canonical `Shortcut::parse` and returns its normalized label.
pub fn validate_hotkey(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty shortcut".to_owned());
    }
    Shortcut::parse(trimmed, cfg!(target_os = "macos"))
        .map(|s| s.label())
        .map_err(|e| e.to_string())
}

fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn config_dir() -> Option<PathBuf> {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return None;
    }
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .or_else(|| user_home_dir().map(|h| h.join(".config")))?;
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| user_home_dir().map(|h| h.join(".config")))?;
    Some(base.join("xerahs"))
}

fn workflows_config_path() -> Option<PathBuf> {
    Some(config_dir()?.join("workflows.json"))
}

fn settings_config_path() -> Option<PathBuf> {
    Some(config_dir()?.join("settings.json"))
}

fn destinations_config_path() -> Option<PathBuf> {
    Some(config_dir()?.join("destinations.json"))
}

fn routing_config_path() -> Option<PathBuf> {
    Some(config_dir()?.join("routing.json"))
}

fn load_persisted_routing() -> RoutingTable {
    let Some(path) = routing_config_path() else {
        return RoutingTable::default();
    };
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(table) = serde_json::from_str::<RoutingTable>(&raw) {
            return table;
        }
    }
    RoutingTable::default()
}

fn persist_routing(table: &RoutingTable) {
    let Some(path) = routing_config_path() else {
        return;
    };
    if let Err(err) = write_private_json_atomic(&path, table) {
        log::warn!("failed to persist routing to {}: {err}", path.display());
    }
}

fn history_config_path() -> Option<PathBuf> {
    Some(config_dir()?.join("history.json"))
}

fn load_persisted_destinations() -> Vec<UploadDestination> {
    let Some(path) = destinations_config_path() else {
        return UploadDestination::defaults();
    };
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(list) = serde_json::from_str::<Vec<UploadDestination>>(&raw) {
            if !list.is_empty() {
                return list;
            }
        }
    }
    UploadDestination::defaults()
}

fn persist_destinations(list: &[UploadDestination]) {
    let Some(path) = destinations_config_path() else {
        return;
    };
    if let Err(err) = write_private_json_atomic(&path, &list) {
        log::warn!("failed to persist destinations to {}: {err}", path.display());
    }
}

fn deduplicate_history_ids(history: &mut HistoryStore) -> bool {
    let mut changed = false;
    // Remove the synthetic welcome placeholder once real captures exist.
    if history.entries.len() > 1 {
        let before = history.entries.len();
        history.entries.retain(|e| e.id != "seed-1");
        if history.entries.len() != before {
            changed = true;
        }
    }
    let mut seen = std::collections::HashSet::with_capacity(history.entries.len());
    for (idx, entry) in history.entries.iter_mut().enumerate() {
        if entry.id.trim().is_empty() || !seen.insert(entry.id.clone()) {
            let mut candidate = format!("{}-{}", entry.id, idx);
            let mut salt = 1usize;
            while !seen.insert(candidate.clone()) {
                candidate = format!("{}-{}-{}", entry.id, idx, salt);
                salt += 1;
            }
            entry.id = candidate;
            changed = true;
        }
    }
    changed
}

fn load_persisted_history() -> HistoryStore {
    let Some(path) = history_config_path() else {
        return seed_history();
    };
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(mut store) = serde_json::from_str::<HistoryStore>(&raw) {
            if deduplicate_history_ids(&mut store) {
                persist_history(&store);
            }
            return store;
        }
    }
    seed_history()
}

fn persist_history(history: &HistoryStore) {
    let Some(path) = history_config_path() else {
        return;
    };
    if let Err(err) = write_private_json_atomic(&path, history) {
        log::warn!("failed to persist history to {}: {err}", path.display());
    }
}

fn seed_history() -> HistoryStore {
    let mut history = HistoryStore::new(500);
    history.push(HistoryEntry {
        id: "seed-1".to_owned(),
        timestamp: "2026-12-17 08:00:00".to_owned(),
        filename: "20261217T0800_welcome.png".to_owned(),
        file_path: Some("~/Pictures/XerahS/20261217T0800_welcome.png".to_owned()),
        url: None,
        destination: None,
        width: 1920,
        height: 1080,
        kind: "Region".to_owned(),
    });
    history
}

fn load_persisted_settings() -> ApplicationSettings {
    let Some(path) = settings_config_path() else {
        return ApplicationSettings::default();
    };
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<ApplicationSettings>(&raw) {
            return cfg;
        }
    }
    ApplicationSettings::default()
}

fn persist_settings(settings: &ApplicationSettings) {
    let Some(path) = settings_config_path() else {
        return;
    };
    if let Err(err) = write_private_json_atomic(&path, settings) {
        log::warn!("failed to persist settings to {}: {err}", path.display());
    }
}

fn load_persisted_workflows() -> Vec<Workflow> {
    let Some(path) = workflows_config_path() else {
        return Workflow::default_presets();
    };
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(list) = serde_json::from_str::<Vec<Workflow>>(&raw) {
            if !list.is_empty() {
                return list;
            }
        }
    }
    Workflow::default_presets()
}

fn persist_workflows(workflows: &[Workflow]) {
    let Some(path) = workflows_config_path() else {
        return;
    };
    if let Err(err) = write_private_json_atomic(&path, &workflows) {
        log::warn!("failed to persist workflows to {}: {err}", path.display());
    }
}

fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
        if let Some(home) = user_home_dir() {
            return home.join(rest);
        }
    }
    let p = PathBuf::from(path);
    if !p.is_absolute() {
        if let Some(home) = user_home_dir() {
            return home.join(p);
        }
    }
    p
}

#[derive(Clone)]
struct WorkflowsState {
    items: Vec<Workflow>,
}

impl Default for WorkflowsState {
    fn default() -> Self {
        Self {
            items: load_persisted_workflows(),
        }
    }
}

fn workflows_signal() -> Signal<WorkflowsState> {
    global::<WorkflowsState>()
}

#[derive(Clone, Default)]
struct HotkeyRegistryState {
    statuses: BTreeMap<String, HotkeyRegistrationState>,
}

/// Separate signal for press-to-record UI state so updating `HotkeyRegistryState`
/// (`set_hotkey_registration`) NEVER invalidates the global-shortcut `effect`!
#[derive(Clone, Default)]
struct HotkeyRecorderState {
    recording_id: Option<String>,
    recording_preview: Option<String>,
}

fn hotkey_registry() -> Signal<HotkeyRegistryState> {
    global::<HotkeyRegistryState>()
}

fn hotkey_recorder() -> Signal<HotkeyRecorderState> {
    global::<HotkeyRecorderState>()
}

/// Live state for the native NSH fullscreen Region Capture Overlay (`REGION-CAPTURE-001`).
#[derive(Clone)]
pub struct RegionOverlayRender {
    pub backdrop: ImageSrc,
    pub image_width: u32,
    pub image_height: u32,
    pub viewport: (f32, f32),
    pub pointer: (f32, f32),
    pub drag_start: Option<(f32, f32)>,
    pub drag_end: Option<(f32, f32)>,
}

impl RegionOverlayRender {
    pub fn selection_logical(&self) -> Option<(f32, f32, f32, f32)> {
        let (s, e) = (self.drag_start?, self.drag_end?);
        let x0 = s.0.min(e.0);
        let y0 = s.1.min(e.1);
        let x1 = s.0.max(e.0);
        let y1 = s.1.max(e.1);
        if (x1 - x0) >= 2.0 && (y1 - y0) >= 2.0 {
            Some((x0, y0, x1, y1))
        } else {
            None
        }
    }

    pub fn selection_pixel_rect(&self) -> Option<[u32; 4]> {
        let (x0, y0, x1, y1) = self.selection_logical()?;
        let vw = self.viewport.0.max(1.0);
        let vh = self.viewport.1.max(1.0);
        let sx = self.image_width as f32 / vw;
        let sy = self.image_height as f32 / vh;
        let px0 = (x0 * sx).round().clamp(0.0, self.image_width as f32) as u32;
        let py0 = (y0 * sy).round().clamp(0.0, self.image_height as f32) as u32;
        let px1 = (x1 * sx).round().clamp(0.0, self.image_width as f32) as u32;
        let py1 = (y1 * sy).round().clamp(0.0, self.image_height as f32) as u32;
        if px1 > px0 + 2 && py1 > py0 + 2 {
            Some([px0, py0, px1, py1])
        } else {
            None
        }
    }

    pub fn selection_pixel_size(&self) -> (u32, u32) {
        self.selection_pixel_rect()
            .map(|r| (r[2].saturating_sub(r[0]), r[3].saturating_sub(r[1])))
            .unwrap_or((0, 0))
    }
}

#[derive(Clone)]
struct RegionOverlaySlot {
    rgba: Vec<u8>,
    render: RegionOverlayRender,
}

#[derive(Clone, Default)]
struct RegionOverlayState {
    open: bool,
    monitors: Vec<RegionOverlaySlot>,
    active_monitor: Option<usize>,
    hovered_monitor: Option<usize>,
    dragging: bool,
    after_capture: Option<Vec<String>>,
}

fn region_overlay() -> Signal<RegionOverlayState> {
    global::<RegionOverlayState>()
}

pub fn region_overlay_render_data(monitor_idx: usize) -> Option<(RegionOverlayRender, bool)> {
    region_overlay().with(|o| {
        let slot = o.monitors.get(monitor_idx)?;
        let is_hovered = o.hovered_monitor.unwrap_or(0) == monitor_idx;
        Some((slot.render.clone(), is_hovered))
    })
}

pub fn set_region_overlay_viewport(monitor_idx: usize, width: f32, height: f32) {
    if width < 10.0 || height < 10.0 {
        return;
    }
    region_overlay().update(|o| {
        if let Some(slot) = o.monitors.get_mut(monitor_idx) {
            slot.render.viewport = (width, height);
        }
    });
}

pub fn region_overlay_pointer_down(monitor_idx: usize, x: f32, y: f32) {
    region_overlay().update(|o| {
        o.dragging = true;
        o.active_monitor = Some(monitor_idx);
        o.hovered_monitor = Some(monitor_idx);
        for (idx, slot) in o.monitors.iter_mut().enumerate() {
            if idx == monitor_idx {
                slot.render.pointer = (x, y);
                slot.render.drag_start = Some((x, y));
                slot.render.drag_end = Some((x, y));
            } else {
                slot.render.drag_start = None;
                slot.render.drag_end = None;
            }
        }
    });
}

pub fn region_overlay_pointer_move(monitor_idx: usize, x: f32, y: f32) {
    region_overlay().update(|o| {
        o.hovered_monitor = Some(monitor_idx);
        if let Some(slot) = o.monitors.get_mut(monitor_idx) {
            slot.render.pointer = (x, y);
            if o.dragging && o.active_monitor == Some(monitor_idx) {
                slot.render.drag_end = Some((x, y));
            }
        }
    });
}

pub fn region_overlay_pointer_up(monitor_idx: usize, x: f32, y: f32) {
    let quick_confirm = state().with_untracked(|s| s.settings.quick_confirm_region);
    let mut should_confirm = false;
    region_overlay().update(|o| {
        if o.dragging && o.active_monitor == Some(monitor_idx) {
            o.dragging = false;
            if let Some(slot) = o.monitors.get_mut(monitor_idx) {
                slot.render.pointer = (x, y);
                slot.render.drag_end = Some((x, y));
                if quick_confirm && slot.render.selection_pixel_rect().is_some() {
                    should_confirm = true;
                }
            }
        }
    });
    if should_confirm {
        confirm_region_overlay();
    }
}

pub fn nudge_region_overlay(dx: f32, dy: f32) {
    region_overlay().update(|o| {
        let Some(idx) = o.active_monitor else {
            return;
        };
        if let Some(slot) = o.monitors.get_mut(idx) {
            let r = &mut slot.render;
            if let (Some(mut s), Some(mut e)) = (r.drag_start, r.drag_end) {
                s.0 = (s.0 + dx).clamp(0.0, r.viewport.0);
                s.1 = (s.1 + dy).clamp(0.0, r.viewport.1);
                e.0 = (e.0 + dx).clamp(0.0, r.viewport.0);
                e.1 = (e.1 + dy).clamp(0.0, r.viewport.1);
                r.drag_start = Some(s);
                r.drag_end = Some(e);
            }
        }
    });
}

pub fn cancel_region_overlay() {
    let was_open = region_overlay().with_untracked(|o| o.open);
    if !was_open {
        return;
    }
    region_overlay().update(|o| {
        o.open = false;
        o.dragging = false;
        o.active_monitor = None;
        o.hovered_monitor = None;
        o.monitors.clear();
        o.after_capture = None;
    });
    crate::pages::close_region_overlay_windows();
    state().update(|s| {
        s.capture_lifecycle = s.capture_lifecycle.clone().transition(CaptureEvent::Cancel);
    });
}

pub fn confirm_region_overlay() {
    let was_open = region_overlay().with_untracked(|o| o.open);
    if !was_open {
        return;
    }
    let mut taken: Option<(u32, u32, Vec<u8>, Option<Vec<String>>)> = None;
    region_overlay().update(|o| {
        if let Some(idx) = o.active_monitor {
            if let Some(slot) = o.monitors.get(idx) {
                if let Some(rect) = slot.render.selection_pixel_rect() {
                    if let Some((cw, ch, cropped)) = crop_rgba(
                        &slot.rgba,
                        slot.render.image_width,
                        slot.render.image_height,
                        rect,
                    ) {
                        taken = Some((cw, ch, cropped, o.after_capture.take()));
                    }
                }
            }
        }
        o.open = false;
        o.dragging = false;
        o.active_monitor = None;
        o.hovered_monitor = None;
        o.monitors.clear();
        o.after_capture = None;
    });
    crate::pages::close_region_overlay_windows();
    if let Some((w, h, rgba, actions)) = taken {
        finalize_captured_frame(CaptureKind::Region, w, h, rgba, actions);
    } else {
        state().update(|s| {
            s.capture_lifecycle = s.capture_lifecycle.clone().transition(CaptureEvent::Cancel);
        });
    }
}

/// Checks if a `KeyEvent` is strictly a modifier key press (`Ctrl`, `Shift`, `Alt`, `Meta`/`Super`).
pub fn is_modifier_key(key: &str, code: &str) -> bool {
    matches!(
        code,
        "ControlLeft"
            | "ControlRight"
            | "ShiftLeft"
            | "ShiftRight"
            | "AltLeft"
            | "AltRight"
            | "MetaLeft"
            | "MetaRight"
    ) || matches!(key, "Control" | "Shift" | "Alt" | "Meta" | "AltGraph")
}

fn key_name_from_event(key: &str, code: &str) -> Option<String> {
    if is_modifier_key(key, code) {
        return None;
    }
    if let Some(rest) = code.strip_prefix("Key") {
        if rest.len() == 1 && rest.chars().all(|c| c.is_ascii_alphabetic()) {
            return Some(rest.to_ascii_uppercase());
        }
    }
    if let Some(rest) = code.strip_prefix("Digit") {
        if rest.len() == 1 && rest.chars().all(|c| c.is_ascii_digit()) {
            return Some(rest.to_owned());
        }
    }
    if let Some(rest) = code.strip_prefix('F') {
        if let Ok(n) = rest.parse::<u8>() {
            if (1..=24).contains(&n) {
                return Some(format!("F{n}"));
            }
        }
    }
    let mapped = match code {
        "PrintScreen" => Some("Print"),
        "Space" => Some("Space"),
        "Enter" => Some("Enter"),
        "Tab" => Some("Tab"),
        "Insert" => Some("Insert"),
        "Delete" => Some("Delete"),
        "Backspace" => Some("Backspace"),
        "Home" => Some("Home"),
        "End" => Some("End"),
        "PageUp" => Some("PageUp"),
        "PageDown" => Some("PageDown"),
        "ArrowLeft" => Some("Left"),
        "ArrowUp" => Some("Up"),
        "ArrowRight" => Some("Right"),
        "ArrowDown" => Some("Down"),
        "Semicolon" => Some(";"),
        "Equal" => Some("plus"),
        "Comma" => Some(","),
        "Minus" => Some("-"),
        "Period" => Some("."),
        "Slash" => Some("/"),
        "Backquote" => Some("`"),
        "BracketLeft" => Some("["),
        "Backslash" => Some("\\"),
        "BracketRight" => Some("]"),
        "Quote" => Some("'"),
        _ => None,
    };
    if let Some(name) = mapped {
        return Some(name.to_owned());
    }
    match key {
        "PrintScreen" | "Print" => Some("Print".to_owned()),
        " " | "Space" => Some("Space".to_owned()),
        "Enter" | "Tab" | "Insert" | "Delete" | "Backspace" | "Home" | "End" | "PageUp"
        | "PageDown" => Some(key.to_owned()),
        "ArrowLeft" => Some("Left".to_owned()),
        "ArrowUp" => Some("Up".to_owned()),
        "ArrowRight" => Some("Right".to_owned()),
        "ArrowDown" => Some("Down".to_owned()),
        s if s.starts_with('F') && s[1..].parse::<u8>().is_ok_and(|n| (1..=24).contains(&n)) => {
            Some(s.to_owned())
        }
        s if s.len() == 1 => {
            let ch = s.chars().next()?;
            if ch.is_ascii_alphanumeric() {
                Some(ch.to_ascii_uppercase().to_string())
            } else {
                Some(ch.to_string())
            }
        }
        _ => None,
    }
}

/// Converts a live NSH [`KeyEvent`] into `(display_or_chord, completed)`.
/// Modifier-only presses return `(Some("Ctrl+Shift+…"), false)` for live preview;
/// full keystrokes return `(Some("Ctrl+Shift+X"), true)`.
pub fn hotkey_from_key_event(ev: &KeyEvent) -> (Option<String>, bool) {
    let mut mods = String::new();
    if ev.modifiers.ctrl {
        mods.push_str("Ctrl+");
    }
    if ev.modifiers.alt {
        mods.push_str("Alt+");
    }
    if ev.modifiers.shift {
        mods.push_str("Shift+");
    }
    if ev.modifiers.cmd {
        mods.push_str(if cfg!(target_os = "macos") {
            "Cmd+"
        } else {
            "Super+"
        });
    }

    if let Some(key_name) = key_name_from_event(ev.key.as_str(), ev.code.as_str()) {
        let raw = format!("{mods}{key_name}");
        if let Ok(canonical) = validate_hotkey(&raw) {
            return (Some(canonical), true);
        }
        return (Some(raw), false);
    }

    if mods.is_empty() {
        (None, false)
    } else {
        (Some(format!("{mods}…")), false)
    }
}

/// View layout for the consolidated History timeline (ShareX-Lite style).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HistoryViewMode {
    #[default]
    Grid,
    GridPreview,
    ListPreview,
}

/// Media filter pill for the consolidated History timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HistoryFilter {
    #[default]
    All,
    Images,
    Videos,
    Uploaded,
}

/// Deferred post-capture actions waiting for the user to finish annotating in the Image Editor.
#[derive(Debug, Clone)]
pub struct PendingEditorPipeline {
    pub filename: String,
    pub want_save: bool,
    pub want_copy: bool,
    pub want_upload: bool,
    pub want_copy_url: bool,
}

#[derive(Clone)]
pub struct AppStoreState {
    pub settings: ApplicationSettings,
    pub settings_tab: SettingsTab,
    pub capture_lifecycle: CaptureLifecycle,
    pub editor: EditorSession,
    pub pending_editor_pipeline: Option<PendingEditorPipeline>,
    pub active_tool: AnnotationTool,
    pub canvas_rgba: Vec<u8>,
    pub canvas_image_src: ImageSrc,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub canvas_revision: u64,
    pub editor_zoom: f32,
    pub editor_viewport: (f32, f32),
    pub editor_step_style: String,
    pub editor_export_format: String,
    pub editor_text_draft: String,
    pub drag_preview: Option<([f64; 2], [f64; 2])>,
    pub history: HistoryStore,
    pub history_view_mode: HistoryViewMode,
    pub history_filter: HistoryFilter,
    pub history_limit: usize,
    pub selected_history_id: Option<String>,
    pub undo_banner: UndoBannerState,
    pub destinations: Vec<UploadDestination>,
    pub routing: RoutingTable,
    pub route_ext_draft: String,
    pub route_ext_target: String,
    pub route_preview_input: String,
    pub last_pipeline: Option<PipelineOutput>,
    pub status_override: Option<String>,
    pub search_query: String,
    pub tool_hash_input: String,
    pub tool_color_hex: String,
    pub sxcu_draft: String,
    pub is_recording_screen: bool,
    pub recording_output_path: Option<String>,
    pub pin_window_open: bool,
    pub ocr_result: String,
    pub update_phase: UpdatePhase,
    pub slot_state: SlotState,
    pub update_is_preview: bool,
}

impl Default for AppStoreState {
    fn default() -> Self {
        let (w, h, rgba) = make_sample_canvas(320, 200);
        let history = load_persisted_history();
        let canvas_image_src = ImageSrc::rgba(w, h, rgba.clone());
        Self {
            settings: load_persisted_settings(),
            settings_tab: SettingsTab::General,
            capture_lifecycle: CaptureLifecycle::Idle,
            editor: EditorSession::new(w, h),
            pending_editor_pipeline: None,
            active_tool: AnnotationTool::Rectangle,
            canvas_rgba: rgba,
            canvas_image_src,
            canvas_width: w,
            canvas_height: h,
            canvas_revision: 1,
            editor_zoom: 1.0,
            editor_viewport: (920.0, 600.0),
            editor_step_style: "numeric".to_owned(),
            editor_export_format: "png".to_owned(),
            editor_text_draft: "Note".to_owned(),
            drag_preview: None,
            history,
            history_view_mode: HistoryViewMode::Grid,
            history_filter: HistoryFilter::All,
            history_limit: HISTORY_PAGE_SIZE,
            selected_history_id: None,
            undo_banner: UndoBannerState::Hidden,
            destinations: load_persisted_destinations(),
            routing: load_persisted_routing(),
            route_ext_draft: String::new(),
            route_ext_target: String::new(),
            route_preview_input: "capture.png".to_owned(),
            last_pipeline: None,
            status_override: None,
            search_query: String::new(),
            tool_hash_input: "XerahS".to_owned(),
            tool_color_hex: "#3b82f6".to_owned(),
            sxcu_draft: String::new(),
            is_recording_screen: false,
            recording_output_path: None,
            pin_window_open: false,
            ocr_result: String::new(),
            update_phase: UpdatePhase::Idle,
            slot_state: load_and_confirm_ab_slots(),
            update_is_preview: false,
        }
    }
}

fn make_sample_canvas(w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let gx = (x * 255 / w.max(1)) as u8;
            let gy = (y * 255 / h.max(1)) as u8;
            buf[idx] = 28u8.saturating_add(gx / 4);
            buf[idx + 1] = 44u8.saturating_add(gy / 3);
            buf[idx + 2] = 92u8.saturating_add(gx / 3);
            buf[idx + 3] = 255;
        }
    }
    (w, h, buf)
}

fn state() -> Signal<AppStoreState> {
    global::<AppStoreState>()
}

/// Centralized command dispatcher (`desktop-native-ui` §2.3 Command map).
pub fn dispatch(cmd: AppCommand) {
    match cmd {
        AppCommand::CaptureRegion => trigger_capture(CaptureKind::Region),
        AppCommand::CaptureScreen => trigger_capture(CaptureKind::FullScreen),
        AppCommand::CaptureWindow => trigger_capture(CaptureKind::ActiveWindow),
        AppCommand::OpenEditor => nav::go(Route::Editor),
        AppCommand::EditorAddRect => editor_add_sample_rect(),
        AppCommand::EditorUndo => editor_undo(),
        AppCommand::EditorRedo => editor_redo(),
        AppCommand::EditorSave => editor_mark_saved(),
        AppCommand::UndoHistoryDelete => undo_history_delete(),
        AppCommand::OpenSettings => nav::go(Route::Settings),
    }
}

pub fn last_status() -> SharedString {
    state().with(|s| {
        s.status_override
            .clone()
            .unwrap_or_else(|| s.capture_lifecycle.summary())
            .into()
    })
}

pub fn settings() -> ApplicationSettings {
    state().with(|s| s.settings.clone())
}

pub fn settings_tab() -> SettingsTab {
    state().with(|s| s.settings_tab)
}

pub fn set_settings_tab(tab: SettingsTab) {
    state().update(|s| s.settings_tab = tab);
}

pub fn pattern_validation() -> PatternValidation {
    state().with(|s| {
        let now = Local::now();
        let input = ExpandInput {
            mode: ParseMode::Filename,
            pattern: s.settings.filename_pattern.clone(),
            extension: Some("png".to_owned()),
            max_length: Some(128),
            context: ExpansionContext {
                local_time: now.to_rfc3339(),
                unix_time: now.timestamp(),
                locale: "en-US".to_owned(),
                counter: s.settings.auto_increment_counter,
                width: Some(1920),
                height: Some(1080),
                window_title: Some("XerahS".to_owned()),
                process_name: Some("xerahs".to_owned()),
                user_name: Some("user".to_owned()),
                login_domain: None,
                computer_name: Some("desktop".to_owned()),
                random_bytes: None,
                random_files: BTreeMap::new(),
            },
        };
        match filename::preview(&input) {
            PreviewOutput::Ok { value, .. } => PatternValidation::Valid { preview: value },
            PreviewOutput::Err { error, .. } => PatternValidation::Invalid {
                code: error.code,
                offset: error.offset,
            },
        }
    })
}

pub fn filename_preview() -> SharedString {
    match pattern_validation() {
        PatternValidation::Valid { preview } => preview.into(),
        PatternValidation::Invalid { code, offset } => {
            format!("Invalid pattern ({code} at offset {offset})").into()
        }
    }
}

pub fn set_filename_pattern(pattern: String) {
    let mut snapshot = None;
    state().update(|s| {
        s.settings.filename_pattern = pattern;
        snapshot = Some(s.settings.clone());
    });
    if let Some(cfg) = snapshot {
        persist_settings(&cfg);
    }
}

pub fn set_save_folder(folder: String) {
    let mut snapshot = None;
    state().update(|s| {
        s.settings.save_folder = folder;
        snapshot = Some(s.settings.clone());
    });
    if let Some(cfg) = snapshot {
        persist_settings(&cfg);
    }
}

/// Explicit user-triggered migration from Avalonia XerahS (`~/.config/XerahS/`)
/// with automatic pre-migration backup (`ROOT-IDENTITY-001`, `COMPATIBILITY-CATALOG-001`).
pub fn migrate_legacy_avalonia_settings() {
    let Some(cfg_dir) = config_dir() else {
        state().update(|s| {
            s.status_override = Some("Migration skipped in headless test mode".to_owned());
        });
        return;
    };
    let backup_path = cfg_dir.join("settings.pre-migration.bak.json");
    let current = state().with_untracked(|s| s.settings.clone());
    if let Err(err) = write_private_json_atomic(&backup_path, &current) {
        state().update(|s| {
            s.status_override = Some(format!("Migration aborted (backup failed): {err}"));
        });
        return;
    }

    let legacy_dir = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".config").join("XerahS"))
        .unwrap_or_else(|| PathBuf::from("/nonexistent"));
    let legacy_cfg = legacy_dir.join("ApplicationConfig.json");
    if let Ok(raw) = std::fs::read_to_string(&legacy_cfg) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            let mut updated = current.clone();
            if let Some(pat) = val
                .get("NameFormatPattern")
                .or_else(|| val.get("FilenamePattern"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
            {
                updated.filename_pattern = pat.to_owned();
            }
            if let Some(folder) = val
                .get("CustomScreenshotsPath")
                .or_else(|| val.get("SaveFolder"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
            {
                updated.save_folder = folder.to_owned();
            }
            persist_settings(&updated);
            state().update(|s| {
                s.settings = updated;
                s.status_override = Some(format!(
                    "Migrated Avalonia settings from {} (backup saved for rollback)",
                    legacy_cfg.display()
                ));
            });
            return;
        }
    }
    state().update(|s| {
        s.status_override = Some(format!(
            "No legacy Avalonia config found at {} (current settings backed up)",
            legacy_cfg.display()
        ));
    });
}

/// Restores pre-migration settings snapshot (`ROOT-IDENTITY-001` rollback guarantee).
pub fn rollback_migrated_settings() {
    let Some(cfg_dir) = config_dir() else {
        return;
    };
    let backup_path = cfg_dir.join("settings.pre-migration.bak.json");
    match std::fs::read_to_string(&backup_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<ApplicationSettings>(&raw).ok())
    {
        Some(restored) => {
            persist_settings(&restored);
            state().update(|s| {
                s.settings = restored;
                s.status_override = Some("Rolled back settings to pre-migration snapshot".to_owned());
            });
        }
        None => {
            state().update(|s| {
                s.status_override = Some("No pre-migration backup snapshot found".to_owned());
            });
        }
    }
}

pub fn set_capture_setting(key: CaptureSettingKey, value: bool) {
    let mut snapshot = None;
    state().update(|s| {
        match key {
            CaptureSettingKey::CopyImage => s.settings.copy_image_after_capture = value,
            CaptureSettingKey::SaveImage => s.settings.save_image_after_capture = value,
            CaptureSettingKey::OpenEditor => s.settings.open_editor_after_capture = value,
            CaptureSettingKey::Upload => s.settings.upload_after_capture = value,
            CaptureSettingKey::CopyUrl => s.settings.copy_url_after_upload = value,
            CaptureSettingKey::QuickConfirm => s.settings.quick_confirm_region = value,
            CaptureSettingKey::WindowSnapping => s.settings.window_snapping = value,
        }
        snapshot = Some(s.settings.clone());
    });
    if let Some(cfg) = snapshot {
        persist_settings(&cfg);
    }
}

pub fn is_recording_screen() -> bool {
    state().with(|s| s.is_recording_screen)
}

pub fn toggle_screen_recording() {
    let currently_recording = state().with_untracked(|s| s.is_recording_screen);
    if currently_recording {
        let saved = xerahs_platform::stop_screen_recording().ok().flatten();
        let mut hist_snap = None;
        state().update(|s| {
            s.is_recording_screen = false;
            let path_str = saved
                .map(|p| p.display().to_string())
                .or_else(|| s.recording_output_path.take())
                .unwrap_or_else(|| "recording.mp4".to_owned());
            let fname = std::path::Path::new(&path_str)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("recording.mp4")
                .to_owned();
            s.history.push(HistoryEntry {
                id: format!("rec-{}", Local::now().timestamp_millis()),
                timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                filename: fname,
                file_path: Some(path_str.clone()),
                url: None,
                destination: None,
                width: 1920,
                height: 1080,
                kind: "Recording (MP4)".to_owned(),
            });
            hist_snap = Some(s.history.clone());
            s.status_override = Some(format!("Saved screen recording → {path_str}"));
        });
        if let Some(h) = hist_snap {
            persist_history(&h);
        }
    } else {
        let out_path = state().with_untracked(|s| {
            let folder = expand_tilde(&s.settings.save_folder);
            folder.join(format!("xerahs-{}.mp4", Local::now().format("%Y%m%dT%H%M%S")))
        });
        match xerahs_platform::start_screen_recording(&out_path) {
            Ok(()) => {
                state().update(|s| {
                    s.is_recording_screen = true;
                    s.recording_output_path = Some(out_path.display().to_string());
                    s.status_override = Some(format!("Recording screen → {}", out_path.display()));
                });
            }
            Err(err) => {
                state().update(|s| {
                    s.status_override = Some(format!("Screen recording unavailable: {err}"));
                });
            }
        }
    }
}

/// Runs a capture workflow through the explicit [`CaptureLifecycle`] state machine,
/// `FILENAME-GENERATION-001`, and `POST-CAPTURE-ACTIONS-001`.
pub fn trigger_capture(kind: CaptureKind) {
    trigger_capture_with_actions(kind, None);
}

/// Executes a configured workflow by ID (used by both global hotkeys and the Workflows UI).
pub fn run_workflow(id: &str) {
    let wf = workflows_signal().with_untracked(|w| w.items.iter().find(|x| x.id == id).cloned());
    let Some(wf) = wf else {
        return;
    };
    let kind = match wf.job.as_str() {
        "PrintScreen" => CaptureKind::FullScreen,
        "ActiveWindow" => CaptureKind::ActiveWindow,
        _ => CaptureKind::Region,
    };
    trigger_capture_with_actions(kind, Some(wf.after_capture));
}

fn match_display_to_monitor(
    disp: &nsh_core::desktop::Display,
    os_monitors: &[xerahs_platform::MonitorInfo],
    used: &mut [bool],
) -> Option<xerahs_platform::MonitorInfo> {
    if disp.primary {
        if let Some((i, m)) = os_monitors
            .iter()
            .enumerate()
            .find(|(i, m)| !used[*i] && m.primary)
        {
            used[i] = true;
            return Some(m.clone());
        }
    }
    if !disp.name.is_empty() {
        if let Some((i, m)) = os_monitors
            .iter()
            .enumerate()
            .find(|(i, m)| !used[*i] && (m.name == disp.name || m.id == disp.name))
        {
            used[i] = true;
            return Some(m.clone());
        }
    }
    let scale = disp.scale_factor.max(0.5);
    let exp_w = disp.bounds.size.width.0 * scale;
    let exp_h = disp.bounds.size.height.0 * scale;
    let best = os_monitors
        .iter()
        .enumerate()
        .filter(|(i, _)| !used[*i])
        .min_by(|(_, a), (_, b)| {
            let da = (a.width as f32 - exp_w).abs() + (a.height as f32 - exp_h).abs();
            let db = (b.width as f32 - exp_w).abs() + (b.height as f32 - exp_h).abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(i, m)| (i, m.clone()));
    if let Some((i, m)) = best {
        used[i] = true;
        return Some(m);
    }
    None
}

fn trigger_capture_with_actions(kind: CaptureKind, after_capture_override: Option<Vec<String>>) {
    state().update(|s| {
        s.status_override = None;
        s.capture_lifecycle = s.capture_lifecycle.clone().transition(CaptureEvent::Begin(kind));
    });

    let backend = xerahs_platform::default_capture_backend();
    // On live desktop sessions, Region capture opens one native NSH AboveDock fullscreen
    // overlay per connected display so every monitor renders its own exact 1:1 frozen pixels.
    if kind == CaptureKind::Region && std::env::var_os("XERAHS_HEADLESS").is_none() {
        let t0 = std::time::Instant::now();
        let seed = backend.focused_overlay_seed();
        crate::pages::close_region_overlay_windows();
        let os_monitors = backend.list_monitors().unwrap_or_default();
        let nsh_displays = nsh_core::element::desktop::displays();

        let mut display_ids: Vec<Option<nsh_core::desktop::DisplayId>> = Vec::new();
        let mut slots: Vec<RegionOverlaySlot> = Vec::new();
        let mut primary_idx: usize = 0;

        if !nsh_displays.is_empty() {
            let mut used = vec![false; os_monitors.len()];
            for (i, disp) in nsh_displays.iter().enumerate() {
                if disp.primary {
                    primary_idx = i;
                }
                let matched = match_display_to_monitor(disp, &os_monitors, &mut used);
                let frame = match matched {
                    Some(m) => backend
                        .capture_region(m.x, m.y, m.width, m.height)
                        .or_else(|_| backend.capture_screen())
                        .ok(),
                    None => backend.capture_screen().ok(),
                };
                let (w, h, rgba) = match frame {
                    Some(f) => (f.width, f.height, f.rgba),
                    None => make_sample_canvas(1280, 720),
                };
                let vw = disp.bounds.size.width.0.max(1.0);
                let vh = disp.bounds.size.height.0.max(1.0);
                let (px, py) = match seed {
                    Some(s) => (s.pointer_x.clamp(0.0, vw), s.pointer_y.clamp(0.0, vh)),
                    None => (vw * 0.5, vh * 0.5),
                };
                let backdrop = ImageSrc::rgba(w, h, rgba.clone());
                slots.push(RegionOverlaySlot {
                    rgba,
                    render: RegionOverlayRender {
                        backdrop,
                        image_width: w,
                        image_height: h,
                        viewport: (vw, vh),
                        pointer: (px, py),
                        drag_start: None,
                        drag_end: None,
                    },
                });
                display_ids.push(Some(disp.id));
            }
        } else {
            let primary = os_monitors
                .iter()
                .find(|m| m.primary)
                .cloned()
                .or_else(|| os_monitors.into_iter().next());
            let frame = match primary {
                Some(m) => backend
                    .capture_region(m.x, m.y, m.width, m.height)
                    .or_else(|_| backend.capture_screen())
                    .ok(),
                None => backend.capture_screen().ok(),
            };
            let (w, h, rgba) = match frame {
                Some(f) => (f.width, f.height, f.rgba),
                None => make_sample_canvas(1280, 720),
            };
            let (vw, vh, px, py) = match seed {
                Some(s) => (s.monitor_width, s.monitor_height, s.pointer_x, s.pointer_y),
                None => (w as f32, h as f32, w as f32 * 0.5, h as f32 * 0.5),
            };
            let backdrop = ImageSrc::rgba(w, h, rgba.clone());
            slots.push(RegionOverlaySlot {
                rgba,
                render: RegionOverlayRender {
                    backdrop,
                    image_width: w,
                    image_height: h,
                    viewport: (vw, vh),
                    pointer: (px, py),
                    drag_start: None,
                    drag_end: None,
                },
            });
            display_ids.push(None);
        }

        let num_displays = slots.len();
        region_overlay().update(|o| {
            o.open = true;
            o.dragging = false;
            o.active_monitor = None;
            o.hovered_monitor = Some(primary_idx);
            o.monitors = slots;
            o.after_capture = after_capture_override;
        });
        crate::pages::open_region_overlay_windows(&display_ids);
        log::info!(
            "region overlay opened in {:.1} ms ({num_displays} display(s))",
            t0.elapsed().as_secs_f64() * 1000.0
        );
        return;
    }

    let frame = match kind {
        CaptureKind::Region => match backend.capture_interactive_region() {
            Ok(Some(f)) => Some(f),
            Ok(None) => {
                state().update(|s| {
                    s.capture_lifecycle =
                        s.capture_lifecycle.clone().transition(CaptureEvent::Cancel);
                });
                return;
            }
            Err(_) => None,
        },
        CaptureKind::ActiveWindow => backend.capture_active_window().ok(),
        CaptureKind::FullScreen => backend.capture_screen().ok(),
    };

    let (w, h, rgba) = match frame {
        Some(f) => (f.width, f.height, f.rgba),
        None => make_sample_canvas(640, 360),
    };
    finalize_captured_frame(kind, w, h, rgba, after_capture_override);
}

fn finalize_captured_frame(
    kind: CaptureKind,
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    after_capture_override: Option<Vec<String>>,
) {
    let mut open_editor = false;
    let mut save_to_disk: Option<(PathBuf, u32, u32, Vec<u8>)> = None;
    let mut copy_to_clipboard: Option<(u32, u32, Vec<u8>)> = None;
    let mut upload_job: Option<(UploadDestination, String, u32, u32, Vec<u8>, bool)> = None;
    let mut hist_snap: Option<HistoryStore> = None;

    state().update(|s| {

        let now = Local::now();
        let expand_in = ExpandInput {
            mode: ParseMode::Filename,
            pattern: s.settings.filename_pattern.clone(),
            extension: Some("png".to_owned()),
            max_length: Some(128),
            context: ExpansionContext {
                local_time: now.to_rfc3339(),
                unix_time: now.timestamp(),
                locale: "en-US".to_owned(),
                counter: s.settings.auto_increment_counter,
                width: Some(w as u64),
                height: Some(h as u64),
                window_title: Some(kind.label().to_owned()),
                process_name: Some("xerahs".to_owned()),
                user_name: None,
                login_domain: None,
                computer_name: None,
                random_bytes: None,
                random_files: BTreeMap::new(),
            },
        };
        let fname = match filename::expand(&expand_in) {
            filename::ExpandOutput::Ok {
                value,
                next_counter,
            } => {
                s.settings.auto_increment_counter = next_counter;
                value
            }
            filename::ExpandOutput::Err { .. } => "capture.png".to_owned(),
        };

        let selected = match after_capture_override {
            Some(actions) => actions,
            None => {
                let mut actions = Vec::new();
                if s.settings.open_editor_after_capture {
                    actions.push("annotation".to_owned());
                }
                if s.settings.save_image_after_capture {
                    actions.push("save".to_owned());
                }
                if s.settings.copy_image_after_capture {
                    actions.push("image-clipboard".to_owned());
                }
                if s.settings.upload_after_capture {
                    actions.push("upload".to_owned());
                    if s.settings.copy_url_after_upload {
                        actions.push("url-clipboard".to_owned());
                    }
                }
                actions
            }
        };

        open_editor = selected.iter().any(|a| a == "annotation");
        let want_save = selected.iter().any(|a| a == "save");
        let want_copy = selected.iter().any(|a| a == "image-clipboard");
        let want_upload = selected.iter().any(|a| a == "upload");
        let want_copy_url =
            selected.iter().any(|a| a == "url-clipboard") || s.settings.copy_url_after_upload;

        let pipe_out = pipeline::run_pipeline(&RunPipelineInput {
            selected,
            injected_outcomes: BTreeMap::new(),
            options: PipelineOptions {
                upload_temporary_allowed: true,
            },
            cancel_after: None,
            cancel_during: None,
            platform: Some(std::env::consts::OS.to_owned()),
        });

        let saved_path_str = format!("{}/{}", s.settings.save_folder, fname);
        if open_editor {
            // Defer save/copy/upload until the user finishes annotating in the Image Editor,
            // so the exported & uploaded image contains all drawn annotations.
            s.pending_editor_pipeline = Some(PendingEditorPipeline {
                filename: fname.clone(),
                want_save,
                want_copy,
                want_upload,
                want_copy_url,
            });
            s.status_override = Some(
                "Annotate your capture, then click Done & Upload in the toolbar".to_owned(),
            );
        } else {
            s.pending_editor_pipeline = None;
            if std::env::var_os("XERAHS_HEADLESS").is_none() {
                if want_save {
                    let full_path = expand_tilde(&s.settings.save_folder).join(&fname);
                    save_to_disk = Some((full_path, w, h, rgba.clone()));
                }
                if want_copy {
                    copy_to_clipboard = Some((w, h, rgba.clone()));
                }
            }
            if want_upload {
                match s.routing.resolve(&fname, &s.destinations) {
                    Ok(res) => {
                        upload_job = Some((
                            res.destination.clone(),
                            fname.clone(),
                            w,
                            h,
                            rgba.clone(),
                            want_copy_url,
                        ));
                    }
                    Err(err) => {
                        s.status_override = Some(format!("Upload routing blocked: {err}"));
                    }
                }
            }
        }

        s.canvas_width = w;
        s.canvas_height = h;
        s.canvas_image_src = ImageSrc::rgba(w, h, rgba.clone());
        s.canvas_rgba = rgba;
        s.canvas_revision += 1;
        s.editor = EditorSession::new(w, h);

        s.history.push(HistoryEntry {
            id: format!("cap-{}-{}", now.timestamp_millis(), s.canvas_revision),
            timestamp: now.format("%Y-%m-%d %H:%M:%S").to_string(),
            filename: fname.clone(),
            file_path: Some(saved_path_str),
            url: None,
            destination: None,
            width: w,
            height: h,
            kind: kind.label().to_owned(),
        });

        let ok_count = pipe_out
            .ordered_results
            .iter()
            .filter(|r| r.state == "succeeded")
            .count();
        s.capture_lifecycle = s.capture_lifecycle.clone().transition(CaptureEvent::Complete {
            filename: fname,
            width: w,
            height: h,
            actions_ok: ok_count,
        });
        s.last_pipeline = Some(pipe_out);
        hist_snap = Some(s.history.clone());
    });

    if let Some(h) = hist_snap {
        persist_history(&h);
    }

    let mut encoded_png: Option<Vec<u8>> = None;
    if let Some((path, w, h, rgba)) = save_to_disk {
        if let Ok(png) = xerahs_platform::encode_png_rgba(w, h, &rgba) {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(err) = std::fs::write(&path, &png) {
                log::warn!("failed to write capture {}: {err}", path.display());
            }
            if copy_to_clipboard.take().is_some() {
                let _ = xerahs_platform::default_clipboard_backend().set_image_png(&png);
            }
            encoded_png = Some(png);
        }
    } else if let Some((w, h, rgba)) = copy_to_clipboard {
        if let Ok(png) = xerahs_platform::encode_png_rgba(w, h, &rgba) {
            let _ = xerahs_platform::default_clipboard_backend().set_image_png(&png);
            encoded_png = Some(png);
        }
    }

    if let Some((dest, fname, w, h, rgba, copy_url)) = upload_job {
        let png_opt = encoded_png.or_else(|| xerahs_platform::encode_png_rgba(w, h, &rgba).ok());
        if let Some(png) = png_opt {
            if std::env::var_os("XERAHS_HEADLESS").is_some() {
                let result = xerahs_platform::upload_to_destination(&dest, &fname, "image/png", &png);
                apply_upload_result(&dest.name, copy_url, result);
            } else {
                let dest_name = dest.name.clone();
                std::thread::spawn(move || {
                    let res = xerahs_platform::upload_to_destination(&dest, &fname, "image/png", &png);
                    if let Ok(mut q) = PENDING_UPLOAD_RESULTS.lock() {
                        q.push((dest_name, copy_url, res));
                    }
                });
            }
        }
    }

    if open_editor {
        nav::go(Route::Editor);
    }
}

fn apply_upload_result(
    dest_name: &str,
    copy_url: bool,
    result: Result<String, xerahs_platform::PlatformError>,
) {
    match result {
        Ok(url) => {
            if copy_url {
                let _ = xerahs_platform::default_clipboard_backend().set_text(&url);
            }
            let _ = xerahs_platform::default_shell_backend().notify("XerahS Uploaded", &url);
            let mut h_snap = None;
            state().update(|s| {
                if let Some(first) = s.history.entries.first_mut() {
                    first.url = Some(url.clone());
                    first.destination = Some(dest_name.to_owned());
                }
                h_snap = Some(s.history.clone());
                s.status_override = Some(if copy_url {
                    format!("Uploaded to {dest_name} → {url} (URL copied)")
                } else {
                    format!("Uploaded to {dest_name} → {url}")
                });
            });
            if let Some(h) = h_snap {
                persist_history(&h);
            }
        }
        Err(err) => {
            state().update(|s| {
                s.status_override = Some(format!("Upload to {dest_name} failed: {err}"));
            });
        }
    }
}

static PENDING_UPLOAD_RESULTS: std::sync::Mutex<
    Vec<(String, bool, Result<String, xerahs_platform::PlatformError>)>,
> = std::sync::Mutex::new(Vec::new());

/// Drains completed background upload results onto the UI thread (called from `App` root).
pub fn drain_pending_uploads() {
    let items: Vec<_> = match PENDING_UPLOAD_RESULTS.try_lock() {
        Ok(mut q) if !q.is_empty() => q.drain(..).collect(),
        _ => return,
    };
    for (dest_name, copy_url, res) in items {
        apply_upload_result(&dest_name, copy_url, res);
    }
}

// Editor store actions
pub fn editor_summary() -> (usize, usize, usize, EditorSaveState, AnnotationTool, u32, u32) {
    state().with(|s| {
        let save_state = if s.editor.is_dirty() {
            EditorSaveState::Dirty
        } else {
            EditorSaveState::Clean
        };
        (
            s.editor.annotations.len(),
            s.editor.undo_count(),
            s.editor.redo_count(),
            save_state,
            s.active_tool,
            s.canvas_width,
            s.canvas_height,
        )
    })
}

pub fn active_tool() -> AnnotationTool {
    state().with(|s| s.active_tool)
}

pub fn set_active_tool(tool: AnnotationTool) {
    state().update(|s| s.active_tool = tool);
}

pub fn editor_add_sample_rect() {
    state().update(|s| {
        let idx = s.editor.annotations.len() as f64;
        let w = s.canvas_width.max(1) as f64;
        let h = s.canvas_height.max(1) as f64;
        let x0 = (w * 0.12) + ((idx * w * 0.06) % (w * 0.45));
        let y0 = (h * 0.12) + ((idx * h * 0.06) % (h * 0.45));
        s.editor.create_rectangle([x0, y0], [x0 + w * 0.25, y0 + h * 0.22]);
        s.canvas_revision += 1;
        s.status_override = Some(format!("Added rectangle #{} in editor", s.editor.annotations.len()));
    });
}

pub fn set_editor_viewport(width: f32, height: f32) {
    if width < 10.0 || height < 10.0 {
        return;
    }
    state().update(|s| {
        if (s.editor_viewport.0 - width).abs() > 1.0 || (s.editor_viewport.1 - height).abs() > 1.0 {
            s.editor_viewport = (width, height);
        }
    });
}

pub fn editor_zoom() -> f32 {
    state().with(|s| s.editor_zoom)
}

pub fn editor_zoom_by(factor: f32) {
    state().update(|s| {
        s.editor_zoom = (s.editor_zoom * factor).clamp(0.25, 4.0);
    });
}

pub fn editor_zoom_reset() {
    state().update(|s| s.editor_zoom = 1.0);
}

pub fn editor_rotate_90_cw() {
    state().update(|s| {
        let (nw, nh, out) = rotate_90_cw_rgba(&s.canvas_rgba, s.canvas_width, s.canvas_height);
        s.canvas_width = nw;
        s.canvas_height = nh;
        s.canvas_image_src = ImageSrc::rgba(nw, nh, out.clone());
        s.canvas_rgba = out;
        s.editor.source_width = nw;
        s.editor.source_height = nh;
        s.canvas_revision += 1;
        s.status_override = Some(format!("Rotated canvas 90° CW ({nw}x{nh})"));
    });
}

pub fn editor_flip_horizontal() {
    state().update(|s| {
        flip_horizontal_rgba(&mut s.canvas_rgba, s.canvas_width, s.canvas_height);
        s.canvas_image_src =
            ImageSrc::rgba(s.canvas_width, s.canvas_height, s.canvas_rgba.clone());
        s.canvas_revision += 1;
        s.status_override = Some("Flipped canvas horizontally".to_owned());
    });
}

pub fn editor_flip_vertical() {
    state().update(|s| {
        flip_vertical_rgba(&mut s.canvas_rgba, s.canvas_width, s.canvas_height);
        s.canvas_image_src =
            ImageSrc::rgba(s.canvas_width, s.canvas_height, s.canvas_rgba.clone());
        s.canvas_revision += 1;
        s.status_override = Some("Flipped canvas vertically".to_owned());
    });
}

pub fn editor_step_style() -> String {
    state().with(|s| s.editor_step_style.clone())
}

pub fn set_editor_step_style(style: &str) {
    state().update(|s| {
        s.editor_step_style = style.to_owned();
        s.status_override = Some(format!("Step style set to {style}"));
    });
}

pub fn editor_export_format() -> String {
    state().with(|s| s.editor_export_format.clone())
}

pub fn set_editor_export_format(fmt: &str) {
    state().update(|s| {
        s.editor_export_format = fmt.to_owned();
        s.status_override = Some(format!("Export format set to {}", fmt.to_uppercase()));
    });
}

pub fn editor_stroke_width() -> f64 {
    state().with(|s| s.editor.tool_stroke_width)
}

pub fn set_editor_stroke_width(w: f64) {
    state().update(|s| {
        s.editor.set_stroke_width(w);
        s.status_override = Some(format!("Stroke width set to {w:.0}px"));
    });
}

pub fn editor_delete_selected() {
    state().update(|s| {
        if !s.editor.selected.is_empty() {
            s.editor.delete_selection();
            s.canvas_revision += 1;
            s.status_override = Some("Deleted selected annotation".to_owned());
        }
    });
}

pub fn editor_bring_forward() {
    state().update(|s| {
        if s.editor.bring_selected_forward() {
            s.canvas_revision += 1;
            s.status_override = Some("Brought annotation forward".to_owned());
        }
    });
}

pub fn editor_send_backward() {
    state().update(|s| {
        if s.editor.send_selected_backward() {
            s.canvas_revision += 1;
            s.status_override = Some("Sent annotation backward".to_owned());
        }
    });
}

fn flattened_canvas_rgba(s: &AppStoreState) -> Vec<u8> {
    flatten_annotations_rgba(
        &s.canvas_rgba,
        s.canvas_width,
        s.canvas_height,
        &s.editor.annotations,
        &s.editor_step_style,
    )
}

pub fn has_pending_editor_pipeline() -> bool {
    state().with(|s| s.pending_editor_pipeline.is_some())
}

pub fn pending_editor_finish_label() -> SharedString {
    state().with(|s| match &s.pending_editor_pipeline {
        Some(p) if p.want_save && p.want_upload => "Done · Save & Upload".into(),
        Some(p) if p.want_upload => "Done · Upload".into(),
        Some(p) if p.want_save && p.want_copy => "Done · Save & Copy".into(),
        Some(p) if p.want_save => "Done · Save".into(),
        Some(p) if p.want_copy => "Done · Copy".into(),
        Some(_) => "Done".into(),
        None => String::new().into(),
    })
}

/// Flattens all drawn annotations onto the canvas and runs the deferred post-capture
/// actions (`save`, `image-clipboard`, `upload`, `url-clipboard`), then returns Home.
pub fn editor_finish_capture() {
    let mut save_to_disk: Option<(PathBuf, u32, u32, Vec<u8>, String)> = None;
    let mut copy_to_clipboard: Option<(u32, u32, Vec<u8>)> = None;
    let mut upload_job: Option<(UploadDestination, String, u32, u32, Vec<u8>, bool)> = None;

    state().update(|s| {
        let Some(pending) = s.pending_editor_pipeline.take() else {
            return;
        };
        let w = s.canvas_width;
        let h = s.canvas_height;
        let flat = flattened_canvas_rgba(s);
        s.editor.mark_saved();

        if std::env::var_os("XERAHS_HEADLESS").is_none() {
            if pending.want_save {
                let full_path = expand_tilde(&s.settings.save_folder).join(&pending.filename);
                let xann_json =
                    serde_json::to_string_pretty(&s.editor.annotations).unwrap_or_default();
                save_to_disk = Some((full_path, w, h, flat.clone(), xann_json));
            }
            if pending.want_copy {
                copy_to_clipboard = Some((w, h, flat.clone()));
            }
        }
        if pending.want_upload {
            match s.routing.resolve(&pending.filename, &s.destinations) {
                Ok(res) => {
                    upload_job = Some((
                        res.destination.clone(),
                        pending.filename.clone(),
                        w,
                        h,
                        flat,
                        pending.want_copy_url,
                    ));
                    s.status_override = Some(format!(
                        "Uploading annotated capture via {}…",
                        res.matched_rule
                    ));
                }
                Err(err) => {
                    s.status_override = Some(format!("Upload routing blocked: {err}"));
                }
            }
        } else {
            s.status_override = Some("Saved annotated capture".to_owned());
        }
    });

    let mut encoded_png: Option<Vec<u8>> = None;
    if let Some((path, w, h, rgba, xann_json)) = save_to_disk {
        if let Ok(png) = xerahs_platform::encode_png_rgba(w, h, &rgba) {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, &png);
            let _ = std::fs::write(path.with_extension("xann"), xann_json);
            if copy_to_clipboard.take().is_some() {
                let _ = xerahs_platform::default_clipboard_backend().set_image_png(&png);
            }
            encoded_png = Some(png);
        }
    } else if let Some((w, h, rgba)) = copy_to_clipboard {
        if let Ok(png) = xerahs_platform::encode_png_rgba(w, h, &rgba) {
            let _ = xerahs_platform::default_clipboard_backend().set_image_png(&png);
            encoded_png = Some(png);
        }
    }

    if let Some((dest, fname, w, h, rgba, copy_url)) = upload_job {
        let png_opt = encoded_png.or_else(|| xerahs_platform::encode_png_rgba(w, h, &rgba).ok());
        if let Some(png) = png_opt {
            if std::env::var_os("XERAHS_HEADLESS").is_some() {
                let result = xerahs_platform::upload_to_destination(&dest, &fname, "image/png", &png);
                apply_upload_result(&dest.name, copy_url, result);
            } else {
                let dest_name = dest.name.clone();
                std::thread::spawn(move || {
                    let res = xerahs_platform::upload_to_destination(&dest, &fname, "image/png", &png);
                    if let Ok(mut q) = PENDING_UPLOAD_RESULTS.lock() {
                        q.push((dest_name, copy_url, res));
                    }
                });
            }
        }
    }

    nav::go(Route::Capture);
}

pub fn editor_copy_image() {
    let (w, h, rgba) = state().with_untracked(|s| {
        (s.canvas_width, s.canvas_height, flattened_canvas_rgba(s))
    });
    if let Ok(png) = xerahs_platform::encode_png_rgba(w, h, &rgba) {
        let _ = xerahs_platform::default_clipboard_backend().set_image_png(&png);
        state().update(|s| {
            s.status_override = Some(format!("Copied annotated {w}x{h} image to clipboard"));
        });
    }
}

pub fn pin_window_open() -> bool {
    state().with(|s| s.pin_window_open)
}

pub fn set_pin_window_open(open: bool) {
    state().update(|s| {
        s.pin_window_open = open;
        if open {
            s.status_override = Some("Pinned active canvas to floating window".to_owned());
        }
    });
}

pub fn ocr_result() -> SharedString {
    state().with(|s| {
        if s.ocr_result.is_empty() {
            "Click 'Run OCR on Canvas' to extract text (tesseract)".into()
        } else {
            s.ocr_result.clone().into()
        }
    })
}

pub fn run_ocr_on_canvas() {
    let (w, h, rgba) = state().with_untracked(|s| {
        (s.canvas_width, s.canvas_height, s.canvas_rgba.clone())
    });
    let Ok(png) = xerahs_platform::encode_png_rgba(w, h, &rgba) else {
        return;
    };
    match xerahs_platform::run_ocr_png(&png) {
        Ok(extracted) => {
            let _ = xerahs_platform::default_clipboard_backend().set_text(&extracted);
            state().update(|s| {
                s.ocr_result = extracted.clone();
                s.status_override = Some(format!("OCR extracted {} chars (copied)", extracted.len()));
            });
        }
        Err(err) => {
            state().update(|s| {
                s.ocr_result = err.to_string();
                s.status_override = Some(format!("OCR gate: {err}"));
            });
        }
    }
}

pub fn editor_upload_image() {
    let mut fname = format!("xerahs-{}.png", Local::now().format("%Y%m%dT%H%M%S"));
    let mut save_to_disk: Option<(PathBuf, u32, u32, Vec<u8>)> = None;
    let mut resolved = Err("No uploader".to_owned());
    let mut w = 0;
    let mut h = 0;
    let mut rgba = Vec::new();
    let mut copy_url = true;

    state().update(|s| {
        if let Some(pending) = s.pending_editor_pipeline.take() {
            fname = pending.filename;
            copy_url = pending.want_copy_url;
            if pending.want_save && std::env::var_os("XERAHS_HEADLESS").is_none() {
                let full_path = expand_tilde(&s.settings.save_folder).join(&fname);
                save_to_disk = Some((full_path, s.canvas_width, s.canvas_height, flattened_canvas_rgba(s)));
            }
        } else {
            copy_url = s.settings.copy_url_after_upload;
        }
        w = s.canvas_width;
        h = s.canvas_height;
        rgba = flattened_canvas_rgba(s);
        resolved = s
            .routing
            .resolve(&fname, &s.destinations)
            .map(|r| (r.destination.clone(), r.matched_rule));
    });

    if let Some((path, sw, sh, srgba)) = save_to_disk {
        if let Ok(png) = xerahs_platform::encode_png_rgba(sw, sh, &srgba) {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, &png);
        }
    }

    let (dest, matched_rule) = match resolved {
        Ok(pair) => pair,
        Err(err) => {
            state().update(|s| {
                s.status_override = Some(err);
            });
            return;
        }
    };
    let Ok(png) = xerahs_platform::encode_png_rgba(w, h, &rgba) else {
        return;
    };
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        let result = xerahs_platform::upload_to_destination(&dest, &fname, "image/png", &png);
        apply_upload_result(&matched_rule, copy_url, result);
    } else {
        state().update(|s| {
            s.status_override = Some(format!("Uploading annotated image via {matched_rule}…"));
        });
        std::thread::spawn(move || {
            let res = xerahs_platform::upload_to_destination(&dest, &fname, "image/png", &png);
            if let Ok(mut q) = PENDING_UPLOAD_RESULTS.lock() {
                q.push((matched_rule, copy_url, res));
            }
        });
    }
}

/// Computes `(ox, oy, draw_w, draw_h, scale)` for aspect-fit + zoom inside the live viewport.
pub fn compute_canvas_layout(vw: f32, vh: f32, iw: u32, ih: u32, zoom: f32) -> (f32, f32, f32, f32, f32) {
    let pad = 16.0_f32;
    let avail_w = (vw - pad * 2.0).max(64.0);
    let avail_h = (vh - pad * 2.0).max(64.0);
    let iw_f = iw.max(1) as f32;
    let ih_f = ih.max(1) as f32;
    let fit = (avail_w / iw_f).min(avail_h / ih_f).max(0.02);
    let scale = fit * zoom;
    let draw_w = iw_f * scale;
    let draw_h = ih_f * scale;
    let ox = ((vw - draw_w) * 0.5).max(pad);
    let oy = ((vh - draw_h) * 0.5).max(pad);
    (ox, oy, draw_w, draw_h, scale)
}

pub fn editor_pointer_down(local_x: f32, local_y: f32) {
    state().update(|s| {
        let (ox, oy, _, _, scale) = compute_canvas_layout(
            s.editor_viewport.0,
            s.editor_viewport.1,
            s.canvas_width,
            s.canvas_height,
            s.editor_zoom,
        );
        let ix = ((local_x - ox) / scale).clamp(0.0, s.canvas_width as f32) as f64;
        let iy = ((local_y - oy) / scale).clamp(0.0, s.canvas_height as f32) as f64;
        if s.active_tool == AnnotationTool::Step {
            let n = s.editor.create_step(ix, iy);
            s.canvas_revision += 1;
            s.status_override = Some(format!("Placed Step #{n}"));
            s.drag_preview = None;
            return;
        }
        if s.active_tool == AnnotationTool::Text {
            let label = s.editor_text_draft.clone();
            if s.editor.create_text(ix, iy, label.clone()) {
                s.canvas_revision += 1;
                s.status_override = Some(format!("Placed Text '{label}'"));
            }
            s.drag_preview = None;
            return;
        }
        if s.active_tool == AnnotationTool::Select {
            if let Some(hit) = s.editor.hit_test(ix, iy) {
                s.editor.select(vec![hit]);
                s.drag_preview = Some(([ix, iy], [ix, iy]));
                s.status_override = Some(format!("Selected annotation #{hit}"));
            } else {
                s.editor.select(vec![]);
                s.drag_preview = None;
            }
            return;
        }
        s.drag_preview = Some(([ix, iy], [ix, iy]));
    });
}

pub fn editor_pointer_move(local_x: f32, local_y: f32) {
    // Fast untracked check: do NOT mutate reactive state on plain hover!
    if state().with_untracked(|s| s.drag_preview.is_none()) {
        return;
    }
    state().update(|s| {
        let Some((start, _)) = s.drag_preview else {
            return;
        };
        let (ox, oy, _, _, scale) = compute_canvas_layout(
            s.editor_viewport.0,
            s.editor_viewport.1,
            s.canvas_width,
            s.canvas_height,
            s.editor_zoom,
        );
        let ix = ((local_x - ox) / scale).clamp(0.0, s.canvas_width as f32) as f64;
        let iy = ((local_y - oy) / scale).clamp(0.0, s.canvas_height as f32) as f64;
        s.drag_preview = Some((start, [ix, iy]));
    });
}

pub fn editor_pointer_up(local_x: f32, local_y: f32) {
    state().update(|s| {
        let Some((start, _)) = s.drag_preview.take() else {
            return;
        };
        let (ox, oy, _, _, scale) = compute_canvas_layout(
            s.editor_viewport.0,
            s.editor_viewport.1,
            s.canvas_width,
            s.canvas_height,
            s.editor_zoom,
        );
        let ix = ((local_x - ox) / scale).clamp(0.0, s.canvas_width as f32) as f64;
        let iy = ((local_y - oy) / scale).clamp(0.0, s.canvas_height as f32) as f64;
        let end = [ix, iy];

        match s.active_tool {
            AnnotationTool::Select => {
                let dx = end[0] - start[0];
                let dy = end[1] - start[1];
                if dx.abs() > 1.0 || dy.abs() > 1.0 {
                    s.editor.move_selection(dx, dy);
                    s.canvas_revision += 1;
                    s.status_override = Some("Moved selected annotation".to_owned());
                }
            }
            AnnotationTool::Rectangle => {
                if s.editor.create_rectangle(start, end) {
                    s.canvas_revision += 1;
                    s.status_override = Some(format!(
                        "Added Rectangle annotation #{} in editor",
                        s.editor.annotations.len()
                    ));
                }
            }
            AnnotationTool::Ellipse => {
                if s.editor.create_ellipse(start, end) {
                    s.canvas_revision += 1;
                    s.status_override = Some(format!(
                        "Added Ellipse annotation #{} in editor",
                        s.editor.annotations.len()
                    ));
                }
            }
            AnnotationTool::Line => {
                if s.editor.create_line(start, end) {
                    s.canvas_revision += 1;
                    s.status_override = Some(format!(
                        "Added Line annotation #{} in editor",
                        s.editor.annotations.len()
                    ));
                }
            }
            AnnotationTool::Arrow => {
                if s.editor.create_arrow(start, end) {
                    s.canvas_revision += 1;
                    s.status_override = Some(format!(
                        "Added Arrow annotation #{} in editor",
                        s.editor.annotations.len()
                    ));
                }
            }
            AnnotationTool::Highlighter => {
                if s.editor.create_highlighter(start, end) {
                    s.canvas_revision += 1;
                    s.status_override = Some(format!(
                        "Added Highlighter annotation #{} in editor",
                        s.editor.annotations.len()
                    ));
                }
            }
            AnnotationTool::Text => {}
            AnnotationTool::Spotlight => {
                if s.editor.create_spotlight(start, end) {
                    s.canvas_revision += 1;
                    s.status_override = Some(format!(
                        "Added Spotlight annotation #{} in editor",
                        s.editor.annotations.len()
                    ));
                }
            }
            AnnotationTool::Step => {}
            AnnotationTool::Blur => {
                let rect = [
                    start[0].min(end[0]).round().max(0.0) as u32,
                    start[1].min(end[1]).round().max(0.0) as u32,
                    start[0].max(end[0]).round().max(0.0) as u32,
                    start[1].max(end[1]).round().max(0.0) as u32,
                ];
                if rect[2] > rect[0] + 2 && rect[3] > rect[1] + 2 {
                    apply_effect_region_rgba(
                        &mut s.canvas_rgba,
                        s.canvas_width,
                        s.canvas_height,
                        rect,
                        ImageEffectKind::BoxBlur(6),
                    );
                    s.canvas_image_src =
                        ImageSrc::rgba(s.canvas_width, s.canvas_height, s.canvas_rgba.clone());
                    s.canvas_revision += 1;
                    s.status_override = Some("Applied region Blur".to_owned());
                }
            }
            AnnotationTool::Pixelate => {
                let rect = [
                    start[0].min(end[0]).round().max(0.0) as u32,
                    start[1].min(end[1]).round().max(0.0) as u32,
                    start[0].max(end[0]).round().max(0.0) as u32,
                    start[1].max(end[1]).round().max(0.0) as u32,
                ];
                if rect[2] > rect[0] + 2 && rect[3] > rect[1] + 2 {
                    apply_effect_region_rgba(
                        &mut s.canvas_rgba,
                        s.canvas_width,
                        s.canvas_height,
                        rect,
                        ImageEffectKind::Pixelate(12),
                    );
                    s.canvas_image_src =
                        ImageSrc::rgba(s.canvas_width, s.canvas_height, s.canvas_rgba.clone());
                    s.canvas_revision += 1;
                    s.status_override = Some("Applied region Pixelate".to_owned());
                }
            }
            AnnotationTool::Crop => {
                let rect = [
                    start[0].min(end[0]).round().max(0.0) as u32,
                    start[1].min(end[1]).round().max(0.0) as u32,
                    start[0].max(end[0]).round().max(0.0) as u32,
                    start[1].max(end[1]).round().max(0.0) as u32,
                ];
                if let Some((nw, nh, cropped)) =
                    crop_rgba(&s.canvas_rgba, s.canvas_width, s.canvas_height, rect)
                {
                    s.canvas_width = nw;
                    s.canvas_height = nh;
                    s.canvas_image_src = ImageSrc::rgba(nw, nh, cropped.clone());
                    s.canvas_rgba = cropped;
                    s.editor
                        .translate_all_for_crop(rect[0] as f64, rect[1] as f64, nw, nh);
                    s.canvas_revision += 1;
                    s.status_override = Some(format!("Cropped canvas to {nw}x{nh}"));
                }
            }
        }
    });
}

pub fn editor_undo() {
    state().update(|s| {
        if s.editor.undo() {
            s.canvas_revision += 1;
            s.status_override = Some("Undid last editor operation".to_owned());
        }
    });
}

pub fn editor_redo() {
    state().update(|s| {
        if s.editor.redo() {
            s.canvas_revision += 1;
            s.status_override = Some("Redid editor operation".to_owned());
        }
    });
}

pub fn editor_apply_effect(effect: ImageEffectKind, label: &str) {
    state().update(|s| {
        apply_effect_rgba(&mut s.canvas_rgba, s.canvas_width, s.canvas_height, effect);
        s.canvas_image_src = ImageSrc::rgba(s.canvas_width, s.canvas_height, s.canvas_rgba.clone());
        s.canvas_revision += 1;
        s.status_override = Some(format!("Applied effect: {label}"));
    });
}

pub fn editor_mark_saved() {
    let mut save_job: Option<(PathBuf, u32, u32, Vec<u8>, String, String)> = None;
    state().update(|s| {
        s.editor.mark_saved();
        if std::env::var_os("XERAHS_HEADLESS").is_none() {
            let ext = s.editor_export_format.clone();
            let stem = format!("xerahs-edited-{}", Local::now().format("%Y%m%dT%H%M%S"));
            let folder = expand_tilde(&s.settings.save_folder);
            let img_path = folder.join(format!("{stem}.{ext}"));
            let xann_json = serde_json::to_string_pretty(&s.editor.annotations).unwrap_or_default();
            save_job = Some((
                img_path,
                s.canvas_width,
                s.canvas_height,
                flattened_canvas_rgba(s),
                ext,
                xann_json,
            ));
        }
        s.status_override = Some("Saved raster image and .xann annotation sidecar".to_owned());
    });
    if let Some((img_path, w, h, rgba, ext, xann_json)) = save_job {
        if let Ok(encoded) = xerahs_platform::encode_image_rgba(w, h, &rgba, &ext) {
            if let Some(parent) = img_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&img_path, &encoded);
            let sidecar_path = img_path.with_extension("xann");
            let _ = std::fs::write(&sidecar_path, xann_json);
        }
    }
}

/// Cached `ImageSrc` + viewport + zoom + vector annotations + drag preview for O(1) NSH `Canvas` redraws.
pub fn canvas_render_data() -> (
    u32,
    u32,
    u64,
    (f32, f32),
    f32,
    ImageSrc,
    Vec<RectAnnotation>,
    Option<([f64; 2], [f64; 2])>,
) {
    state().with(|s| {
        (
            s.canvas_width,
            s.canvas_height,
            s.canvas_revision,
            s.editor_viewport,
            s.editor_zoom,
            s.canvas_image_src.clone(),
            s.editor.annotations.clone(),
            s.drag_preview,
        )
    })
}

// History with Optimistic Undo (`desktop-native-ui` §5) + ShareX-Lite consolidated view helpers
pub fn history_view_mode() -> HistoryViewMode {
    state().with(|s| s.history_view_mode)
}

pub fn set_history_view_mode(mode: HistoryViewMode) {
    state().update(|s| s.history_view_mode = mode);
}

pub const HISTORY_PAGE_SIZE: usize = 50;

#[derive(Clone, Default)]
struct ThumbRevState(u64);

pub fn thumb_rev() -> u64 {
    global::<ThumbRevState>().with(|s| s.0)
}

pub fn drain_pending_thumbs() {
    if crate::thumbs::take_dirty() {
        global::<ThumbRevState>().update(|s| s.0 = s.0.wrapping_add(1));
    }
}

pub fn history_filter() -> HistoryFilter {
    state().with(|s| s.history_filter)
}

pub fn set_history_filter(filter: HistoryFilter) {
    state().update(|s| {
        s.history_filter = filter;
        s.history_limit = HISTORY_PAGE_SIZE;
    });
}

pub fn load_more_history() {
    let total = history_total_count();
    state().update(|s| {
        if s.history_limit < total {
            s.history_limit = (s.history_limit + HISTORY_PAGE_SIZE).min(total);
        }
    });
}

pub fn history_has_more() -> bool {
    let total = history_total_count();
    state().with(|s| s.history_limit < total)
}

pub fn selected_history_id() -> Option<String> {
    state().with(|s| s.selected_history_id.clone())
}

pub fn select_history_entry(id: String) {
    state().update(|s| s.selected_history_id = Some(id));
}

/// Selects a history entry and ensures the split Preview pane is visible when clicking from Grid.
pub fn select_history_entry_and_preview(id: String) {
    state().update(|s| {
        s.selected_history_id = Some(id);
        if s.history_view_mode == HistoryViewMode::Grid {
            s.history_view_mode = HistoryViewMode::GridPreview;
        }
    });
}

/// Resolves a crisp destination label (`"Amazon S3"`, `"img.fish"`, configured destination name, or `"Local"`).
pub fn history_entry_destination_label(entry: &HistoryEntry) -> String {
    if let Some(ref dest) = entry.destination
        && !dest.trim().is_empty()
    {
        return dest.clone();
    }
    if let Some(ref url) = entry.url
        && !url.trim().is_empty()
    {
        let lower = url.to_ascii_lowercase();
        let matched = state().with(|s| {
            s.destinations.iter().find_map(|d| {
                if let Some(ref s3) = d.amazon_s3 {
                    let cname = s3.custom_domain.trim().to_ascii_lowercase();
                    let cname_host = cname
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .trim_end_matches('/');
                    if !cname_host.is_empty() && lower.contains(cname_host) {
                        return Some(d.name.clone());
                    }
                    if !s3.bucket.trim().is_empty()
                        && lower.contains(&s3.bucket.trim().to_ascii_lowercase())
                    {
                        return Some(d.name.clone());
                    }
                }
                let ep = d.endpoint.trim().to_ascii_lowercase();
                let ep_host = ep
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .split('/')
                    .next()
                    .unwrap_or("");
                if !ep_host.is_empty() && lower.contains(ep_host) {
                    return Some(d.name.clone());
                }
                None
            })
        });
        if let Some(name) = matched {
            return name;
        }
    }
    entry.destination_label()
}

/// Formats the on-disk file size for a saved history entry (e.g. `"412 KB"` or `"1.4 MB"`).
pub fn history_file_size_label(file_path: Option<&str>) -> Option<String> {
    let raw = file_path?;
    let meta = std::fs::metadata(expand_tilde(raw)).ok()?;
    let bytes = meta.len();
    if bytes >= 1024 * 1024 {
        Some(format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0)))
    } else if bytes >= 1024 {
        Some(format!("{} KB", (bytes + 512) / 1024))
    } else {
        Some(format!("{bytes} B"))
    }
}

/// Copies the image of a saved history entry to the OS clipboard as PNG.
pub fn history_copy_image(id: &str) {
    let entry = state().with(|s| s.history.entries.iter().find(|e| e.id == id).cloned());
    let Some(entry) = entry else {
        return;
    };
    let Some(path) = entry.file_path.as_deref() else {
        return;
    };
    let expanded = expand_tilde(path);
    let png_bytes = if expanded
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        std::fs::read(&expanded).map_err(|e| e.to_string())
    } else {
        image::open(&expanded)
            .map_err(|e| e.to_string())
            .and_then(|img| {
                let mut buf = std::io::Cursor::new(Vec::new());
                img.write_to(&mut buf, image::ImageFormat::Png)
                    .map_err(|e| e.to_string())?;
                Ok(buf.into_inner())
            })
    };
    match png_bytes {
        Ok(bytes) => {
            let _ = xerahs_platform::default_clipboard_backend().set_image_png(&bytes);
            state().update(|s| {
                s.status_override = Some(format!("Copied image {}", entry.filename));
            });
        }
        Err(err) => {
            state().update(|s| {
                s.status_override = Some(format!("Could not copy image: {err}"));
            });
        }
    }
}

/// Copies the local file path of a saved history entry to the OS clipboard.
pub fn history_copy_path(id: &str) {
    let entry = state().with(|s| s.history.entries.iter().find(|e| e.id == id).cloned());
    let Some(entry) = entry else {
        return;
    };
    if let Some(ref p) = entry.file_path {
        let expanded = expand_tilde(p).display().to_string();
        let _ = xerahs_platform::default_clipboard_backend().set_text(&expanded);
        state().update(|s| {
            s.status_override = Some(format!("Copied path {expanded}"));
        });
    }
}

pub fn selected_history_entry() -> Option<HistoryEntry> {
    let entries = history_entries();
    let sel = selected_history_id();
    sel.and_then(|id| entries.iter().find(|e| e.id == id).cloned())
        .or_else(|| entries.into_iter().next())
}

/// Decodes and caches a larger preview (`<= 1200x800`) for the split-pane Preview inspector.
pub fn history_full_preview(file_path: Option<&str>) -> Option<ImageSrc> {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return None;
    }
    let raw_path = file_path?;
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, Option<ImageSrc>>>,
    > = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(raw_path) {
            return hit.clone();
        }
    }
    let expanded = expand_tilde(raw_path);
    let loaded = image::open(&expanded).ok().map(|img| {
        let resized = img.thumbnail(1200, 800).to_rgba8();
        let (w, h) = resized.dimensions();
        ImageSrc::rgba(w, h, resized.into_raw())
    });
    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 40 {
            guard.clear();
        }
        guard.insert(raw_path.to_owned(), loaded.clone());
    }
    loaded
}

pub fn search_query() -> String {
    state().with(|s| s.search_query.clone())
}

fn history_matches(e: &HistoryEntry, filter: HistoryFilter, q: &str) -> bool {
    let matches_filter = match filter {
        HistoryFilter::All => true,
        HistoryFilter::Images => {
            let lower = e.filename.to_ascii_lowercase();
            lower.ends_with(".png")
                || lower.ends_with(".jpg")
                || lower.ends_with(".jpeg")
                || lower.ends_with(".webp")
                || lower.ends_with(".gif")
                || lower.ends_with(".bmp")
        }
        HistoryFilter::Videos => {
            let lower = e.filename.to_ascii_lowercase();
            lower.ends_with(".mp4")
                || lower.ends_with(".mkv")
                || lower.ends_with(".webm")
                || lower.ends_with(".mov")
        }
        HistoryFilter::Uploaded => e.url.as_deref().is_some_and(|u| !u.is_empty()),
    };
    if !matches_filter {
        return false;
    }
    if q.is_empty() {
        return true;
    }
    e.filename.to_ascii_lowercase().contains(q)
        || e.kind.to_ascii_lowercase().contains(q)
        || e.url
            .as_deref()
            .is_some_and(|u| u.to_ascii_lowercase().contains(q))
}

pub fn history_total_count() -> usize {
    state().with(|s| {
        let q = s.search_query.trim().to_ascii_lowercase();
        let filter = s.history_filter;
        s.history
            .entries
            .iter()
            .filter(|e| history_matches(e, filter, &q))
            .count()
    })
}

pub fn history_loaded_count() -> usize {
    let total = history_total_count();
    state().with(|s| total.min(s.history_limit.max(HISTORY_PAGE_SIZE)))
}

/// Returns the currently loaded page slice of matching history entries (`<= history_limit`,
/// starting at 50 and growing in 50-item pages on infinite scroll).
pub fn history_entries() -> Vec<HistoryEntry> {
    state().with(|s| {
        let q = s.search_query.trim().to_ascii_lowercase();
        let filter = s.history_filter;
        let limit = s.history_limit.max(HISTORY_PAGE_SIZE);
        s.history
            .entries
            .iter()
            .filter(|e| history_matches(e, filter, &q))
            .take(limit)
            .cloned()
            .collect()
    })
}

/// Returns the `index`-th entry in the currently loaded history page.
pub fn history_entry_at(index: usize) -> Option<HistoryEntry> {
    state().with(|s| {
        let q = s.search_query.trim().to_ascii_lowercase();
        let filter = s.history_filter;
        let limit = s.history_limit.max(HISTORY_PAGE_SIZE);
        if index >= limit {
            return None;
        }
        s.history
            .entries
            .iter()
            .filter(|e| history_matches(e, filter, &q))
            .nth(index)
            .cloned()
    })
}

pub fn history_count_label() -> SharedString {
    let total = history_total_count();
    let loaded = history_loaded_count();
    if loaded < total {
        format!("{loaded} of {total} items").into()
    } else if total == 1 {
        "1 item".into()
    } else {
        format!("{total} items").into()
    }
}

/// Returns a cached downscaled thumbnail (`<= 320px`) or queues an off-thread LRU decode.
pub fn history_thumbnail(file_path: Option<&str>) -> Option<ImageSrc> {
    let raw_path = file_path?;
    crate::thumbs::get_or_request(raw_path, expand_tilde(raw_path))
}

pub fn set_search_query(q: String) {
    state().update(|s| {
        s.search_query = q;
        s.history_limit = HISTORY_PAGE_SIZE;
    });
}

pub fn remove_history_entry(id: &str) {
    state().update(|s| {
        if let Some(pos) = s.history.entries.iter().position(|e| e.id == id) {
            let removed = s.history.entries.remove(pos);
            let name = removed.filename.clone();
            s.undo_banner = UndoBannerState::record_delete(removed, pos);
            s.status_override = Some(format!("Deleted {name} (Undo available)"));
        }
    });
}

pub fn undo_history_delete() {
    state().update(|s| {
        if let Some((entry, idx)) = s.undo_banner.take_restore() {
            let name = entry.filename.clone();
            let pos = idx.min(s.history.entries.len());
            s.history.entries.insert(pos, entry);
            s.status_override = Some(format!("Restored {name}"));
        }
    });
}

pub fn dismiss_undo_banner() {
    state().update(|s| s.undo_banner.dismiss());
}

pub fn undo_banner() -> UndoBannerState {
    state().with(|s| s.undo_banner.clone())
}

// Workflows / Destinations / Tools
pub fn workflows() -> Vec<Workflow> {
    workflows_signal().with(|w| w.items.clone())
}

pub fn workflow_hotkey(id: &str) -> String {
    workflows_signal().with(|w| {
        w.items
            .iter()
            .find(|wf| wf.id == id)
            .map(|wf| wf.hotkey.clone())
            .unwrap_or_default()
    })
}

pub fn region_capture_hotkey() -> SharedString {
    workflows_signal().with(|w| {
        w.items
            .iter()
            .find(|wf| wf.id == "capture-region" && wf.enabled)
            .map(|wf| wf.hotkey.clone())
            .unwrap_or_else(|| "Print".to_owned())
            .into()
    })
}

pub fn toggle_workflow(id: &str) {
    let mut snapshot = Vec::new();
    let mut msg = None;
    workflows_signal().update(|w| {
        if let Some(wf) = w.items.iter_mut().find(|x| x.id == id) {
            wf.enabled = !wf.enabled;
            let state_label = if wf.enabled { "enabled" } else { "disabled" };
            msg = Some(format!("Workflow '{}' {state_label}", wf.name));
        }
        snapshot = w.items.clone();
    });
    if let Some(m) = msg {
        state().update(|s| s.status_override = Some(m));
    }
    persist_workflows(&snapshot);
}

pub fn workflow_has_action(id: &str, action: &str) -> bool {
    workflows_signal().with(|w| {
        w.items.iter().find(|x| x.id == id).is_some_and(|wf| {
            wf.after_capture.iter().any(|a| {
                a == action || (action == "image-clipboard" && a == "copy")
            })
        })
    })
}

pub fn toggle_workflow_action(id: &str, action: &str) {
    const ORDER: [&str; 5] = [
        "annotation",
        "save",
        "image-clipboard",
        "upload",
        "url-clipboard",
    ];
    let mut snapshot = Vec::new();
    let mut msg = None;
    workflows_signal().update(|w| {
        if let Some(wf) = w.items.iter_mut().find(|x| x.id == id) {
            let had = wf.after_capture.iter().any(|a| {
                a == action || (action == "image-clipboard" && a == "copy")
            });
            if had {
                wf.after_capture.retain(|a| {
                    !(a == action || (action == "image-clipboard" && a == "copy"))
                });
                if action == "upload" {
                    wf.after_capture.retain(|a| a != "url-clipboard");
                }
            } else {
                wf.after_capture.push(action.to_owned());
                if action == "url-clipboard" && !wf.after_capture.iter().any(|a| a == "upload") {
                    wf.after_capture.push("upload".to_owned());
                }
            }
            // Keep canonical pipeline order
            wf.after_capture.sort_by_key(|a| {
                ORDER
                    .iter()
                    .position(|&k| k == a || (k == "image-clipboard" && a == "copy"))
                    .unwrap_or(99)
            });
            let state_label = if had { "off" } else { "on" };
            msg = Some(format!("Workflow '{}': {action} {state_label}", wf.name));
        }
        snapshot = w.items.clone();
    });
    if let Some(m) = msg {
        state().update(|s| s.status_override = Some(m));
    }
    persist_workflows(&snapshot);
}

pub fn set_workflow_hotkey(id: &str, hotkey: String) {
    let mut snapshot = Vec::new();
    let mut msg = None;
    workflows_signal().update(|w| {
        if let Some(wf) = w.items.iter_mut().find(|x| x.id == id) {
            wf.hotkey = hotkey.clone();
            msg = Some(match validate_hotkey(&hotkey) {
                Ok(canonical) => format!("Hotkey for '{}' set to {canonical}", wf.name),
                Err(err) => format!("Invalid hotkey for '{}': {err}", wf.name),
            });
        }
        snapshot = w.items.clone();
    });
    if let Some(m) = msg {
        state().update(|s| s.status_override = Some(m));
    }
    if validate_hotkey(&hotkey).is_ok() {
        persist_workflows(&snapshot);
    }
}

pub fn set_hotkey_registration(id: &str, status: HotkeyRegistrationState) {
    hotkey_registry().update(|r| {
        r.statuses.insert(id.to_owned(), status);
    });
}

pub fn hotkey_registration(id: &str) -> HotkeyRegistrationState {
    hotkey_registry().with(|r| {
        r.statuses
            .get(id)
            .cloned()
            .unwrap_or(HotkeyRegistrationState::Disabled)
    })
}

pub fn is_recording_hotkeys() -> bool {
    hotkey_recorder().with(|r| r.recording_id.is_some())
}

pub fn recording_workflow_id() -> Option<String> {
    hotkey_recorder().with(|r| r.recording_id.clone())
}

pub fn recording_workflow_id_untracked() -> Option<String> {
    hotkey_recorder().with_untracked(|r| r.recording_id.clone())
}

pub fn recording_preview() -> Option<String> {
    hotkey_recorder().with(|r| r.recording_preview.clone())
}

pub fn start_recording_hotkey(id: &str) {
    hotkey_recorder().update(|r| {
        if r.recording_id.as_deref() == Some(id) {
            r.recording_id = None;
            r.recording_preview = None;
        } else {
            r.recording_id = Some(id.to_owned());
            r.recording_preview = None;
        }
    });
}

pub fn set_recording_preview(preview: Option<String>) {
    hotkey_recorder().update(|r| {
        r.recording_preview = preview;
    });
}

pub fn stop_recording_hotkey() {
    hotkey_recorder().update(|r| {
        r.recording_id = None;
        r.recording_preview = None;
    });
}

pub fn clear_workflow_hotkey(id: &str) {
    stop_recording_hotkey();
    let mut snapshot = Vec::new();
    let mut msg = None;
    workflows_signal().update(|w| {
        if let Some(wf) = w.items.iter_mut().find(|x| x.id == id) {
            wf.hotkey.clear();
            msg = Some(format!("Cleared hotkey for '{}'", wf.name));
        }
        snapshot = w.items.clone();
    });
    if let Some(m) = msg {
        state().update(|s| s.status_override = Some(m));
    }
    persist_workflows(&snapshot);
}

pub fn reset_default_workflows() {
    stop_recording_hotkey();
    let defaults = Workflow::default_presets();
    workflows_signal().update(|w| {
        w.items = defaults.clone();
    });
    state().update(|s| {
        s.status_override = Some("Reset workflow hotkeys to defaults".to_owned());
    });
    persist_workflows(&defaults);
}

pub fn add_custom_workflow(name: &str, job: &str, after_capture: Vec<String>) {
    let mut snapshot = Vec::new();
    let mut msg = None;
    workflows_signal().update(|w| {
        let idx = w.items.len() + 1;
        let id = format!("custom-{idx}-{}", job.to_ascii_lowercase());
        w.items.push(Workflow {
            id,
            name: format!("{name} #{idx}"),
            hotkey: String::new(),
            job: job.to_owned(),
            after_capture,
            enabled: true,
        });
        msg = Some(format!("Added workflow '{name} #{idx}'"));
        snapshot = w.items.clone();
    });
    if let Some(m) = msg {
        state().update(|s| s.status_override = Some(m));
    }
    persist_workflows(&snapshot);
}

pub fn remove_workflow(id: &str) {
    stop_recording_hotkey();
    let mut snapshot = Vec::new();
    let mut removed = false;
    workflows_signal().update(|w| {
        let before = w.items.len();
        w.items.retain(|x| x.id != id);
        removed = w.items.len() < before;
        snapshot = w.items.clone();
    });
    if removed {
        state().update(|s| s.status_override = Some(format!("Removed workflow {id}")));
    }
    persist_workflows(&snapshot);
}

pub fn destinations() -> Vec<UploadDestination> {
    state().with(|s| s.destinations.clone())
}

pub fn set_default_destination(id: &str) {
    let mut snap = Vec::new();
    state().update(|s| {
        for d in &mut s.destinations {
            d.is_default = d.id == id;
            if d.is_default {
                d.enabled = true;
            }
        }
        s.status_override = Some(format!("Default upload destination set to {id}"));
        snap = s.destinations.clone();
    });
    persist_destinations(&snap);
}

fn next_unique_dest_id(destinations: &[UploadDestination], base: &str) -> String {
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}-{n}");
        if !destinations.iter().any(|d| d.id == candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Adds a new independent built-in Amazon S3 instance (cloning credentials/bucket if one already exists).
pub fn add_s3_instance() {
    let mut snap = Vec::new();
    state().update(|s| {
        let s3_count = s.destinations.iter().filter(|d| d.kind == "s3").count() + 1;
        let new_id = next_unique_dest_id(&s.destinations, "amazon-s3");
        let new_name = format!("Amazon S3 #{s3_count}");
        let prefix = format!("ShareX/instance-{s3_count}/%y-%mo");
        let inst = if let Some(existing) = s.destinations.iter().find(|d| d.kind == "s3") {
            existing.duplicate_instance(new_id.clone(), new_name.clone(), Some(prefix))
        } else {
            UploadDestination::new_s3_instance(new_id.clone(), new_name.clone(), prefix)
        };
        s.destinations.push(inst);
        s.status_override = Some(format!("Created built-in S3 instance '{new_name}'"));
        snap = s.destinations.clone();
    });
    persist_destinations(&snap);
}

/// Adds a new independent built-in img.fish instance (cloning API key if one already exists).
pub fn add_imgfish_instance() {
    let mut snap = Vec::new();
    state().update(|s| {
        let count = s.destinations.iter().filter(|d| d.kind == "imgfish").count() + 1;
        let new_id = next_unique_dest_id(&s.destinations, "imgfish");
        let new_name = format!("img.fish #{count}");
        let inst = if let Some(existing) = s.destinations.iter().find(|d| d.kind == "imgfish") {
            existing.duplicate_instance(new_id.clone(), new_name.clone(), None)
        } else {
            UploadDestination::new_imgfish_instance(new_id.clone(), new_name.clone())
        };
        s.destinations.push(inst);
        s.status_override = Some(format!("Created built-in img.fish instance '{new_name}'"));
        snap = s.destinations.clone();
    });
    persist_destinations(&snap);
}

/// Duplicates any existing destination instance with its settings/credentials intact.
pub fn duplicate_destination(id: &str) {
    let mut snap = Vec::new();
    state().update(|s| {
        let Some(orig) = s.destinations.iter().find(|d| d.id == id).cloned() else {
            return;
        };
        let new_id = next_unique_dest_id(&s.destinations, &orig.id);
        let new_name = format!("{} (Copy)", orig.name);
        let copy = orig.duplicate_instance(new_id.clone(), new_name.clone(), None);
        s.destinations.push(copy);
        s.status_override = Some(format!("Duplicated '{}' → '{new_name}'", orig.name));
        snap = s.destinations.clone();
    });
    if !snap.is_empty() {
        persist_destinations(&snap);
    }
}

pub fn toggle_destination_enabled(id: &str) {
    let mut snap = Vec::new();
    state().update(|s| {
        if let Some(d) = s.destinations.iter_mut().find(|d| d.id == id) {
            d.enabled = !d.enabled;
            let state_str = if d.enabled { "enabled" } else { "disabled" };
            s.status_override = Some(format!("Destination '{}' {state_str}", d.name));
        }
        snap = s.destinations.clone();
    });
    persist_destinations(&snap);
}

pub fn rename_destination(id: &str, name: String) {
    let mut snap = Vec::new();
    state().update(|s| {
        if let Some(d) = s.destinations.iter_mut().find(|d| d.id == id) {
            d.name = name;
        }
        snap = s.destinations.clone();
    });
    persist_destinations(&snap);
}

pub fn destination_name(id: &str) -> String {
    state().with(|s| {
        s.destinations
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| id.to_owned())
    })
}

pub fn destination_s3_prefix(id: &str) -> String {
    state().with(|s| {
        s.destinations
            .iter()
            .find(|d| d.id == id)
            .and_then(|d| d.amazon_s3.as_ref())
            .map(|cfg| cfg.object_prefix.clone())
            .unwrap_or_default()
    })
}

pub fn set_destination_s3_prefix(id: &str, prefix: String) {
    let mut snap = Vec::new();
    state().update(|s| {
        if let Some(d) = s.destinations.iter_mut().find(|d| d.id == id) {
            if let Some(ref mut cfg) = d.amazon_s3 {
                cfg.object_prefix = prefix;
                d.refresh_endpoint_summary();
            }
        }
        snap = s.destinations.clone();
    });
    persist_destinations(&snap);
}

pub fn remove_destination(id: &str) {
    let mut snap = None;
    state().update(|s| {
        if s.destinations.len() <= 1 {
            s.status_override = Some("Cannot remove the last remaining destination".to_owned());
            return;
        }
        let refs = s.routing.references_destination(id);
        if !refs.is_empty() {
            s.status_override = Some(format!(
                "Cannot remove '{id}': still referenced by routing rules ({})",
                refs.join(", ")
            ));
            return;
        }
        let before = s.destinations.len();
        s.destinations.retain(|d| d.id != id);
        if s.destinations.len() < before {
            s.status_override = Some(format!("Removed destination instance '{id}'"));
            snap = Some(s.destinations.clone());
        }
    });
    if let Some(list) = snap {
        persist_destinations(&list);
    }
}

// File Routing Rules
pub fn category_route_label(cat: FileCategory) -> SharedString {
    state().with(|s| match s.routing.category_routes.get(&cat) {
        None => "Default".into(),
        Some(target_id) => s
            .destinations
            .iter()
            .find(|d| d.id == *target_id)
            .map(|d| d.name.clone().into())
            .unwrap_or_else(|| format!("Missing ({target_id})").into()),
    })
}

pub fn cycle_category_route(cat: FileCategory) {
    let mut snap = RoutingTable::default();
    state().update(|s| {
        let remotes: Vec<(String, String)> = s
            .destinations
            .iter()
            .filter(|d| d.kind != "filesystem")
            .map(|d| (d.id.clone(), d.name.clone()))
            .collect();
        let current = s.routing.category_routes.get(&cat).cloned();
        let next = match current {
            None => remotes.first().cloned(),
            Some(ref cur_id) => {
                if let Some(pos) = remotes.iter().position(|(id, _)| id == cur_id) {
                    remotes.get(pos + 1).cloned()
                } else {
                    remotes.first().cloned()
                }
            }
        };
        let label = next
            .as_ref()
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| "Default".to_owned());
        s.routing
            .set_category_route(cat, next.map(|(id, _)| id));
        s.status_override = Some(format!("Route {} → {label}", cat.label()));
        snap = s.routing.clone();
    });
    persist_routing(&snap);
}

pub fn extension_overrides() -> Vec<ExtensionRoute> {
    state().with(|s| s.routing.extension_overrides.clone())
}

pub fn route_ext_draft() -> String {
    state().with(|s| s.route_ext_draft.clone())
}

pub fn set_route_ext_draft(v: String) {
    state().update(|s| s.route_ext_draft = v);
}

pub fn route_ext_target_label() -> SharedString {
    state().with(|s| {
        let target_id = if s.route_ext_target.is_empty() {
            s.destinations
                .iter()
                .find(|d| d.kind != "filesystem")
                .map(|d| d.id.as_str())
        } else {
            Some(s.route_ext_target.as_str())
        };
        target_id
            .and_then(|id| s.destinations.iter().find(|d| d.id == id))
            .map(|d| d.name.clone().into())
            .unwrap_or_else(|| "Select Instance".into())
    })
}

pub fn cycle_route_ext_target() {
    state().update(|s| {
        let remotes: Vec<String> = s
            .destinations
            .iter()
            .filter(|d| d.kind != "filesystem")
            .map(|d| d.id.clone())
            .collect();
        if remotes.is_empty() {
            return;
        }
        let next = if let Some(pos) = remotes.iter().position(|id| id == &s.route_ext_target) {
            remotes[(pos + 1) % remotes.len()].clone()
        } else if remotes.len() > 1 {
            remotes[1].clone()
        } else {
            remotes[0].clone()
        };
        s.route_ext_target = next;
    });
}

pub fn add_extension_override_draft() {
    let mut snap = None;
    state().update(|s| {
        let ext_raw = s.route_ext_draft.clone();
        let target_id = if s.route_ext_target.is_empty() {
            s.destinations
                .iter()
                .find(|d| d.kind != "filesystem")
                .map(|d| d.id.clone())
                .unwrap_or_default()
        } else {
            s.route_ext_target.clone()
        };
        match s.routing.set_extension_override(&ext_raw, target_id.clone()) {
            Ok(ext) => {
                let target_name = s
                    .destinations
                    .iter()
                    .find(|d| d.id == target_id)
                    .map(|d| d.name.clone())
                    .unwrap_or(target_id);
                s.route_ext_draft.clear();
                s.status_override = Some(format!("Added extension route .{ext} → {target_name}"));
                snap = Some(s.routing.clone());
            }
            Err(err) => {
                s.status_override = Some(err);
            }
        }
    });
    if let Some(table) = snap {
        persist_routing(&table);
    }
}

pub fn remove_extension_override(ext: &str) {
    let mut snap = None;
    state().update(|s| {
        if s.routing.remove_extension_override(ext) {
            s.status_override = Some(format!("Removed extension route .{ext}"));
            snap = Some(s.routing.clone());
        }
    });
    if let Some(table) = snap {
        persist_routing(&table);
    }
}

pub fn route_preview_input() -> String {
    state().with(|s| s.route_preview_input.clone())
}

pub fn set_route_preview_input(v: String) {
    state().update(|s| s.route_preview_input = v);
}

pub fn route_preview_summary() -> SharedString {
    state().with(|s| {
        let name = s.route_preview_input.trim();
        if name.is_empty() {
            return "Type a filename (e.g. shot.png, notes.md, backup.tar.gz)".into();
        }
        match s.routing.resolve(name, &s.destinations) {
            Ok(res) => format!("{}  ({})", res.matched_rule, res.destination.endpoint).into(),
            Err(err) => format!("Blocked: {err}").into(),
        }
    })
}

pub fn sxcu_draft() -> String {
    state().with(|s| s.sxcu_draft.clone())
}

pub fn set_sxcu_draft(raw: String) {
    state().update(|s| s.sxcu_draft = raw);
}

pub fn import_sxcu_draft() {
    let raw = state().with_untracked(|s| s.sxcu_draft.clone());
    match xerahs_core::uploads::parse_sxcu(&raw) {
        Ok(cfg) => {
            let mut snap = Vec::new();
            state().update(|s| {
                let slug = cfg
                    .name
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect::<String>();
                let id = format!("sxcu-{slug}");
                s.destinations.retain(|d| d.id != id);
                s.destinations.push(UploadDestination {
                    id: id.clone(),
                    name: cfg.name.clone(),
                    kind: "sxcu".to_owned(),
                    endpoint: cfg.request_url.clone(),
                    enabled: true,
                    is_default: false,
                    sxcu: Some(cfg.clone()),
                    amazon_s3: None,
                    img_fish: None,
                });
                s.sxcu_draft.clear();
                s.status_override = Some(format!("Imported .sxcu uploader '{}'", cfg.name));
                snap = s.destinations.clone();
            });
            persist_destinations(&snap);
        }
        Err(err) => {
            state().update(|s| {
                s.status_override = Some(err);
            });
        }
    }
}

/// Imports `AmazonS3Settings` and `ImgFishSettings` from ShareX / ShareX-Lite's
/// `UploadersConfig.json` (`~/Documents/ShareX/UploadersConfig.json`).
pub fn import_sharex_uploaders() {
    let candidates = [
        expand_tilde("~/Documents/ShareX/UploadersConfig.json"),
        expand_tilde("~/.config/ShareX/UploadersConfig.json"),
        expand_tilde("~/.config/ShareX-Lite/UploadersConfig.json"),
    ];
    let Some(found) = candidates.into_iter().find(|p| p.exists()) else {
        state().update(|s| {
            s.status_override =
                Some("No ShareX UploadersConfig.json found in ~/Documents/ShareX/".to_owned());
        });
        return;
    };
    let Ok(raw) = std::fs::read_to_string(&found) else {
        state().update(|s| {
            s.status_override = Some(format!("Failed to read {}", found.display()));
        });
        return;
    };
    match xerahs_core::uploads::parse_sharex_uploaders_config(&raw) {
        Ok(imported) => {
            let mut snap = Vec::new();
            let mut summary = Vec::new();
            state().update(|s| {
                if let Some(s3) = imported.amazon_s3 {
                    let ep_desc = UploadDestination::s3_endpoint_summary(&s3);
                    if let Some(d) = s.destinations.iter_mut().find(|d| d.id == "amazon-s3") {
                        d.endpoint = ep_desc;
                        d.enabled = true;
                        d.amazon_s3 = Some(s3);
                    } else {
                        s.destinations.push(UploadDestination {
                            id: "amazon-s3".to_owned(),
                            name: "Amazon S3".to_owned(),
                            kind: "s3".to_owned(),
                            endpoint: ep_desc,
                            enabled: true,
                            is_default: false,
                            sxcu: None,
                            amazon_s3: Some(s3),
                            img_fish: None,
                        });
                    }
                    summary.push("Amazon S3");
                }
                if let Some(imf) = imported.img_fish {
                    let desc = UploadDestination::imgfish_endpoint_summary(&imf);
                    if let Some(d) = s.destinations.iter_mut().find(|d| d.id == "imgfish") {
                        d.endpoint = desc;
                        d.enabled = true;
                        d.img_fish = Some(imf);
                    } else {
                        s.destinations.push(UploadDestination {
                            id: "imgfish".to_owned(),
                            name: "img.fish".to_owned(),
                            kind: "imgfish".to_owned(),
                            endpoint: desc,
                            enabled: true,
                            is_default: true,
                            sxcu: None,
                            amazon_s3: None,
                            img_fish: Some(imf),
                        });
                    }
                    summary.push("img.fish");
                }
                s.status_override = Some(format!(
                    "Imported {} from {}",
                    summary.join(" + "),
                    found.display()
                ));
                snap = s.destinations.clone();
            });
            persist_destinations(&snap);
        }
        Err(err) => {
            state().update(|s| {
                s.status_override = Some(err);
            });
        }
    }
}

pub fn history_copy_target(id: &str) {
    let target = state().with_untracked(|s| {
        s.history.entries.iter().find(|e| e.id == id).and_then(|e| {
            e.url
                .clone()
                .or_else(|| e.file_path.clone())
                .or_else(|| Some(e.filename.clone()))
        })
    });
    if let Some(text) = target {
        let _ = xerahs_platform::default_clipboard_backend().set_text(&text);
        state().update(|s| {
            s.status_override = Some(format!("Copied to clipboard: {text}"));
        });
    }
}

pub fn history_reveal(id: &str) {
    let path = state().with_untracked(|s| {
        s.history
            .entries
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.file_path.clone())
    });
    if let Some(p) = path {
        let expanded = expand_tilde(&p);
        let _ = xerahs_platform::default_shell_backend().reveal_in_file_manager(&expanded);
        state().update(|s| {
            s.status_override = Some(format!("Revealed {}", expanded.display()));
        });
    }
}

pub fn history_open_in_editor(id: &str) {
    let filename = state().with_untracked(|s| {
        s.history
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.filename.clone())
    });
    if let Some(name) = filename {
        state().update(|s| {
            s.status_override = Some(format!("Opened {name} in Image Editor"));
        });
        nav::go(Route::Editor);
    }
}

pub fn tool_hash_input() -> String {
    state().with(|s| s.tool_hash_input.clone())
}

pub fn set_tool_hash_input(v: String) {
    state().update(|s| s.tool_hash_input = v);
}

pub fn tool_sha256_hex() -> SharedString {
    use sha2::{Digest, Sha256};
    state().with(|s| {
        let mut hasher = Sha256::new();
        hasher.update(s.tool_hash_input.as_bytes());
        let digest = hasher.finalize();
        digest.iter().map(|b| format!("{b:02x}")).collect::<String>().into()
    })
}

pub fn tool_sha512_hex() -> SharedString {
    use sha2::{Digest, Sha512};
    state().with(|s| {
        let mut hasher = Sha512::new();
        hasher.update(s.tool_hash_input.as_bytes());
        let digest = hasher.finalize();
        digest.iter().map(|b| format!("{b:02x}")).collect::<String>().into()
    })
}

pub fn tool_color_hex() -> String {
    state().with(|s| s.tool_color_hex.clone())
}

pub fn set_tool_color_hex(v: String) {
    state().update(|s| s.tool_color_hex = v);
}

pub fn tool_color_summary() -> SharedString {
    state().with(|s| {
        let raw = s.tool_color_hex.trim().trim_start_matches('#');
        if raw.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&raw[0..2], 16),
                u8::from_str_radix(&raw[2..4], 16),
                u8::from_str_radix(&raw[4..6], 16),
            ) {
                let rf = r as f32 / 255.0;
                let gf = g as f32 / 255.0;
                let bf = b as f32 / 255.0;
                let max = rf.max(gf).max(bf);
                let min = rf.min(gf).min(bf);
                let l = (max + min) * 0.5;
                let d = max - min;
                let (h, sat) = if d.abs() < 1e-6 {
                    (0.0, 0.0)
                } else {
                    let sat = d / (1.0 - (2.0 * l - 1.0).abs());
                    let h = if (max - rf).abs() < 1e-6 {
                        60.0 * (((gf - bf) / d) % 6.0)
                    } else if (max - gf).abs() < 1e-6 {
                        60.0 * (((bf - rf) / d) + 2.0)
                    } else {
                        60.0 * (((rf - gf) / d) + 4.0)
                    };
                    (if h < 0.0 { h + 360.0 } else { h }, sat)
                };
                return format!(
                    "RGB({r}, {g}, {b}) · HSL({:.0}°, {:.0}%, {:.0}%)",
                    h,
                    sat * 100.0,
                    l * 100.0
                )
                .into();
            }
        }
        "Enter a 6-digit hex color (e.g. #3b82f6)".into()
    })
}

pub fn copy_text_with_status(label: &str, text: String) {
    let _ = xerahs_platform::default_clipboard_backend().set_text(&text);
    state().update(|s| {
        s.status_override = Some(format!("Copied {label} to clipboard"));
    });
}

pub fn tool_base64_encoded() -> SharedString {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    state().with(|s| {
        let bytes = s.tool_hash_input.as_bytes();
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
            let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
            let triple = (b0 << 16) | (b1 << 8) | b2;
            out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
            if chunk.len() > 1 {
                out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(TABLE[(triple & 0x3F) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out.into()
    })
}

pub fn tool_url_encoded() -> SharedString {
    state().with(|s| {
        let mut out = String::new();
        for &b in s.tool_hash_input.as_bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                out.push(b as char);
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out.into()
    })
}

// ---------------------------------------------------------------------------
// A/B Slot Self-Updater (ShareX-Rust slots) + OpenBot Radial Beam UI Effect
// ---------------------------------------------------------------------------

static PENDING_UPDATE_EVENTS: std::sync::Mutex<Vec<UpdatePhase>> = std::sync::Mutex::new(Vec::new());

fn slot_store() -> Option<SlotStore> {
    Some(SlotStore::new(config_dir()?.join("slots")))
}

fn load_and_confirm_ab_slots() -> SlotState {
    let Some(store) = slot_store() else {
        return SlotState {
            active_version: env!("CARGO_PKG_VERSION").to_owned(),
            ..SlotState::default()
        };
    };
    let mut st = store
        .confirm_pending_boot(env!("CARGO_PKG_VERSION"))
        .unwrap_or_else(|_| store.load());
    if st.active_version == "0.0.0" {
        st.active_version = env!("CARGO_PKG_VERSION").to_owned();
    }
    st
}

pub fn update_phase() -> UpdatePhase {
    state().with(|s| s.update_phase.clone())
}

pub fn update_island_visible() -> bool {
    state().with(|s| s.update_phase.is_island_visible())
}

pub fn active_slot_summary() -> SharedString {
    state().with(|s| {
        let active = format!("{} · v{}", s.slot_state.active.label(), s.slot_state.active_version);
        if let Some(ref pending) = s.slot_state.pending {
            format!("{active}  (staged {} v{} in {})", pending.exe_name, pending.version, pending.slot.label()).into()
        } else {
            active.into()
        }
    })
}

pub fn update_status_summary() -> SharedString {
    state().with(|s| match &s.update_phase {
        UpdatePhase::Idle => "Ready to check BriarForge/XerahS releases".into(),
        UpdatePhase::Checking => "Checking GitHub Releases…".into(),
        UpdatePhase::UpToDate => format!("Up to date (v{})", env!("CARGO_PKG_VERSION")).into(),
        UpdatePhase::Available { version, .. } => format!("Update v{version} available").into(),
        UpdatePhase::Downloading { version, progress } => {
            format!("Downloading v{version} ({progress}%)…").into()
        }
        UpdatePhase::Ready { version, slot, .. } => {
            format!("v{version} staged in {} — Ready to restart", slot.label()).into()
        }
        UpdatePhase::Restarting { version } => format!("Restarting into v{version}…").into(),
        UpdatePhase::Error(err) => format!("Update failed: {err}").into(),
    })
}

pub fn drain_pending_updates() {
    let items: Vec<UpdatePhase> = {
        let Ok(mut q) = PENDING_UPDATE_EVENTS.lock() else {
            return;
        };
        if q.is_empty() {
            return;
        }
        q.drain(..).collect()
    };
    state().update(|s| {
        for next in items {
            if let UpdatePhase::Ready { ref version, slot, .. } = next {
                s.status_override = Some(format!(
                    "Update v{version} staged in {} — click Restart in sidebar",
                    slot.label()
                ));
                if let Some(st) = slot_store() {
                    s.slot_state = st.load();
                }
            } else if let UpdatePhase::UpToDate = next {
                s.status_override = Some(format!(
                    "XerahS v{} is already up to date",
                    env!("CARGO_PKG_VERSION")
                ));
            } else if let UpdatePhase::Available { ref version, .. } = next {
                s.status_override = Some(format!(
                    "Update v{version} available — click Download in sidebar"
                ));
            }
            s.update_phase = next;
        }
    });
}

/// Checks `BriarForge/XerahS` GitHub Releases in a background thread.
pub fn check_for_updates() {
    state().update(|s| {
        s.update_is_preview = false;
        s.update_phase = UpdatePhase::Checking;
        s.status_override = Some("Checking GitHub Releases for updates…".to_owned());
    });
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        state().update(|s| s.update_phase = UpdatePhase::UpToDate);
        return;
    }
    let current = env!("CARGO_PKG_VERSION").to_owned();
    let failed_versions = state().with_untracked(|s| s.slot_state.failed_versions.clone());
    std::thread::spawn(move || {
        let out = std::process::Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "12",
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                "User-Agent: XerahS-Updater",
                "https://api.github.com/repos/BriarForge/XerahS/releases/latest",
            ])
            .output();
        let next = match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                match parse_github_release(&raw, std::env::consts::OS, std::env::consts::ARCH) {
                    Ok(rel) => {
                        if failed_versions.iter().any(|v| v == &rel.version) {
                            UpdatePhase::UpToDate
                        } else if is_newer_version(&rel.version, &current) {
                            UpdatePhase::Available {
                                version: rel.version,
                                download_url: rel.download_url,
                                asset_name: rel.asset_name,
                            }
                        } else {
                            UpdatePhase::UpToDate
                        }
                    }
                    Err(e) => UpdatePhase::Error(e),
                }
            }
            Ok(o) => UpdatePhase::Error(format!(
                "GitHub Releases HTTP error: {}",
                String::from_utf8_lossy(&o.stderr).trim()
            )),
            Err(e) => UpdatePhase::Error(format!("Failed to run curl: {e}")),
        };
        if let Ok(mut q) = PENDING_UPDATE_EVENTS.lock() {
            q.push(next);
        }
    });
}

/// Stages an A/B preview update into the Sidebar Update Island so the user can test
/// the OpenBot Restart radial beam effect & A/B slot transition at any time.
pub fn stage_preview_update() {
    let target_slot = state().with_untracked(|s| s.slot_state.active.other());
    let cur_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("XerahS"));
    let next_ver = format!("{}-preview", env!("CARGO_PKG_VERSION"));
    state().update(|s| {
        s.update_is_preview = true;
        s.update_phase = UpdatePhase::Ready {
            version: next_ver.clone(),
            slot: target_slot,
            exe_path: cur_exe,
        };
        s.status_override = Some(format!(
            "Staged preview v{next_ver} in {} — press Restart in the sidebar to see the beam effect",
            target_slot.label()
        ));
    });
}

/// Runs the primary action of the Sidebar Update Island (`Download` → inward beam,
/// `Restart` → 1400 ms outward beam + 600 ms hold + A/B slot relaunch).
pub fn run_update_island_action() {
    let (phase, is_preview) =
        state().with_untracked(|s| (s.update_phase.clone(), s.update_is_preview));
    match phase {
        UpdatePhase::Available {
            version,
            download_url,
            asset_name,
        } => {
            // Inward OpenBot beam on Download start
            crate::update_fx::start_beam(false, format!("Downloading v{version}…"), || {});
            state().update(|s| {
                s.update_phase = UpdatePhase::Downloading {
                    version: version.clone(),
                    progress: 15,
                };
            });
            std::thread::spawn(move || {
                let tmp_archive = std::env::temp_dir().join(&asset_name);
                let dl = std::process::Command::new("curl")
                    .args(["-fsSL", "--max-time", "120", "-o"])
                    .arg(&tmp_archive)
                    .arg(&download_url)
                    .status();
                let next = match dl {
                    Ok(st) if st.success() => {
                        if let Ok(mut q) = PENDING_UPDATE_EVENTS.lock() {
                            q.push(UpdatePhase::Downloading {
                                version: version.clone(),
                                progress: 80,
                            });
                        }
                        match extract_and_stage_ab(&tmp_archive, &version) {
                            Ok((slot, exe_path)) => UpdatePhase::Ready {
                                version,
                                slot,
                                exe_path,
                            },
                            Err(e) => UpdatePhase::Error(e),
                        }
                    }
                    _ => UpdatePhase::Error("Failed to download release archive".to_owned()),
                };
                let _ = std::fs::remove_file(&tmp_archive);
                if let Ok(mut q) = PENDING_UPDATE_EVENTS.lock() {
                    q.push(next);
                }
            });
        }
        UpdatePhase::Ready {
            version,
            slot,
            exe_path,
        } => {
            // Switch to Home (consolidated capture/history grid) so the Optical Aperture
            // & Prism Shutter wave sweeps across live capture thumbnails and cards.
            nav::go(Route::Capture);
            state().update(|s| {
                s.update_phase = UpdatePhase::Restarting {
                    version: version.clone(),
                };
                s.status_override = Some(format!(
                    "Restarting into {} (v{version})…",
                    slot.label()
                ));
            });
            let banner_label = format!("Restarting into {} · v{version}…", slot.label());
            crate::update_fx::start_beam(true, banner_label, move || {
                if is_preview || std::env::var_os("XERAHS_HEADLESS").is_some() {
                    state().update(|s| {
                        s.slot_state.active = slot;
                        s.update_phase = UpdatePhase::UpToDate;
                        s.update_is_preview = false;
                        s.status_override = Some(format!(
                            "A/B slot switch preview complete (now on {})",
                            slot.label()
                        ));
                    });
                    return;
                }
                if let Some(st) = slot_store() {
                    let _ = st.record_pending_attempt_or_rollback();
                }
                if std::process::Command::new(&exe_path).spawn().is_ok() {
                    std::process::exit(0);
                } else {
                    state().update(|s| {
                        s.update_phase =
                            UpdatePhase::Error(format!("Could not launch {}", exe_path.display()));
                    });
                }
            });
        }
        UpdatePhase::Error(_) => check_for_updates(),
        _ => {}
    }
}

fn extract_and_stage_ab(archive_path: &PathBuf, version: &str) -> Result<(xerahs_core::updater::Slot, PathBuf), String> {
    let store = slot_store().ok_or_else(|| "No writable config directory for A/B slots".to_owned())?;
    let unpack_dir = std::env::temp_dir().join(format!("xerahs-unpack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&unpack_dir);
    std::fs::create_dir_all(&unpack_dir).map_err(|e| e.to_string())?;

    let is_zip = archive_path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    let ok = if is_zip {
        std::process::Command::new("unzip")
            .args(["-oq"])
            .arg(archive_path)
            .arg("-d")
            .arg(&unpack_dir)
            .status()
            .is_ok_and(|s| s.success())
    } else {
        std::process::Command::new("tar")
            .args(["-xzf"])
            .arg(archive_path)
            .arg("-C")
            .arg(&unpack_dir)
            .status()
            .is_ok_and(|s| s.success())
    };
    if !ok {
        let _ = std::fs::remove_dir_all(&unpack_dir);
        return Err("Failed to extract release archive".to_owned());
    }

    let exe_candidates = if cfg!(target_os = "windows") {
        ["xerahs-app.exe", "XerahS.exe"]
    } else {
        ["xerahs-app", "XerahS"]
    };
    let found = find_file_recursive(&unpack_dir, &exe_candidates)
        .ok_or_else(|| "Extracted archive did not contain XerahS executable".to_owned())?;
    let bytes = std::fs::read(&found).map_err(|e| e.to_string())?;
    let exe_name = if cfg!(target_os = "windows") {
        "XerahS.exe"
    } else {
        "XerahS"
    };
    let pending = store.stage_binary_into_inactive_slot(version, exe_name, &bytes, None)?;
    let exe_path = store.slot_dir(pending.slot).join(&pending.exe_name);
    let _ = std::fs::remove_dir_all(&unpack_dir);
    Ok((pending.slot, exe_path))
}

fn find_file_recursive(dir: &std::path::Path, names: &[&str]) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(hit) = find_file_recursive(&path, names) {
                return Some(hit);
            }
        } else if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
            if names.iter().any(|&n| n.eq_ignore_ascii_case(fname)) {
                return Some(path);
            }
        }
    }
    None
}

#[cfg(test)]
mod history_id_tests {
    use super::*;

    #[test]
    fn deduplicate_history_ids_repairs_duplicate_cap_ids_and_drops_seed() {
        let mut h = HistoryStore::new(50);
        for name in ["a.png", "b.png", "c.png"] {
            h.entries.push(HistoryEntry {
                id: "cap-2".to_owned(),
                timestamp: "2026-12-18 03:00:00".to_owned(),
                filename: name.to_owned(),
                file_path: None,
                url: None,
                destination: None,
                width: 100,
                height: 100,
                kind: "Region".to_owned(),
            });
        }
        h.entries.push(HistoryEntry {
            id: "seed-1".to_owned(),
            timestamp: "2026-12-17 08:00:00".to_owned(),
            filename: "welcome.png".to_owned(),
            file_path: None,
            url: None,
            destination: None,
            width: 1920,
            height: 1080,
            kind: "Region".to_owned(),
        });
        assert!(deduplicate_history_ids(&mut h));
        assert_eq!(h.entries.len(), 3);
        let unique: std::collections::HashSet<_> = h.entries.iter().map(|e| &e.id).collect();
        assert_eq!(unique.len(), 3);
    }
}
