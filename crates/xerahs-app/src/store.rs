//! App-wide reactive store backed by explicit state machines (`xerahs_core::state`).

use chrono::Local;
use nsh_core::{element::ImageSrc, prelude::*};
use std::collections::BTreeMap;
use xerahs_core::{
    editor::{
        EditorSession, ImageEffectKind, RectAnnotation, apply_effect_region_rgba,
        apply_effect_rgba, crop_rgba,
    },
    filename::{self, ExpandInput, ExpansionContext, ParseMode, PreviewOutput},
    pipeline::{self, PipelineOptions, PipelineOutput, RunPipelineInput},
    settings::ApplicationSettings,
    state::{
        AnnotationTool, AppCommand, CaptureEvent, CaptureKind, CaptureLifecycle,
        CaptureSettingKey, EditorSaveState, PatternValidation, SettingsTab, UndoBannerState,
    },
    uploads::{HistoryEntry, HistoryStore, UploadDestination},
    workflows::Workflow,
};

use crate::nav::{self, Route};

#[derive(Clone)]
pub struct AppStoreState {
    pub settings: ApplicationSettings,
    pub settings_tab: SettingsTab,
    pub capture_lifecycle: CaptureLifecycle,
    pub editor: EditorSession,
    pub active_tool: AnnotationTool,
    pub canvas_rgba: Vec<u8>,
    pub canvas_image_src: ImageSrc,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub canvas_revision: u64,
    pub editor_zoom: f32,
    pub editor_viewport: (f32, f32),
    pub drag_preview: Option<([f64; 2], [f64; 2])>,
    pub history: HistoryStore,
    pub undo_banner: UndoBannerState,
    pub workflows: Vec<Workflow>,
    pub destinations: Vec<UploadDestination>,
    pub last_pipeline: Option<PipelineOutput>,
    pub status_override: Option<String>,
    pub search_query: String,
    pub tool_hash_input: String,
}

impl Default for AppStoreState {
    fn default() -> Self {
        let (w, h, rgba) = make_sample_canvas(320, 200);
        let mut history = HistoryStore::new(500);
        history.push(HistoryEntry {
            id: "seed-1".to_owned(),
            timestamp: "2026-12-17 08:00:00".to_owned(),
            filename: "20261217T0800_welcome.png".to_owned(),
            file_path: Some("~/Pictures/XerahS/20261217T0800_welcome.png".to_owned()),
            url: None,
            width: 1920,
            height: 1080,
            kind: "Region".to_owned(),
        });
        let canvas_image_src = ImageSrc::rgba(w, h, rgba.clone());
        Self {
            settings: ApplicationSettings::default(),
            settings_tab: SettingsTab::General,
            capture_lifecycle: CaptureLifecycle::Idle,
            editor: EditorSession::new(w, h),
            active_tool: AnnotationTool::Rectangle,
            canvas_rgba: rgba,
            canvas_image_src,
            canvas_width: w,
            canvas_height: h,
            canvas_revision: 1,
            editor_zoom: 1.0,
            editor_viewport: (920.0, 600.0),
            drag_preview: None,
            history,
            undo_banner: UndoBannerState::Hidden,
            workflows: Workflow::default_presets(),
            destinations: UploadDestination::defaults(),
            last_pipeline: None,
            status_override: None,
            search_query: String::new(),
            tool_hash_input: "XerahS".to_owned(),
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
    state().update(|s| s.settings.filename_pattern = pattern);
}

pub fn set_capture_setting(key: CaptureSettingKey, value: bool) {
    state().update(|s| match key {
        CaptureSettingKey::CopyImage => s.settings.copy_image_after_capture = value,
        CaptureSettingKey::SaveImage => s.settings.save_image_after_capture = value,
        CaptureSettingKey::OpenEditor => s.settings.open_editor_after_capture = value,
        CaptureSettingKey::Upload => s.settings.upload_after_capture = value,
        CaptureSettingKey::CopyUrl => s.settings.copy_url_after_upload = value,
        CaptureSettingKey::QuickConfirm => s.settings.quick_confirm_region = value,
        CaptureSettingKey::WindowSnapping => s.settings.window_snapping = value,
    });
}

/// Runs a capture workflow through the explicit [`CaptureLifecycle`] state machine,
/// `FILENAME-GENERATION-001`, and `POST-CAPTURE-ACTIONS-001`.
pub fn trigger_capture(kind: CaptureKind) {
    state().update(|s| {
        s.status_override = None;
        s.capture_lifecycle = s.capture_lifecycle.clone().transition(CaptureEvent::Begin(kind));
    });

    let backend = xerahs_platform::default_capture_backend();
    let frame = backend.capture_screen().ok();

    state().update(|s| {
        let (w, h, rgba) = match frame {
            Some(f) => (f.width, f.height, f.rgba),
            None => make_sample_canvas(640, 360),
        };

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

        let mut selected = Vec::new();
        if s.settings.open_editor_after_capture {
            selected.push("annotation".to_owned());
        }
        if s.settings.save_image_after_capture {
            selected.push("save".to_owned());
        }
        if s.settings.copy_image_after_capture {
            selected.push("image-clipboard".to_owned());
        }
        if s.settings.upload_after_capture {
            selected.push("upload".to_owned());
            if s.settings.copy_url_after_upload {
                selected.push("url-clipboard".to_owned());
            }
        }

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

        let saved_path = format!("{}/{}", s.settings.save_folder, fname);
        s.canvas_width = w;
        s.canvas_height = h;
        s.canvas_image_src = ImageSrc::rgba(w, h, rgba.clone());
        s.canvas_rgba = rgba;
        s.canvas_revision += 1;
        s.editor = EditorSession::new(w, h);

        s.history.push(HistoryEntry {
            id: format!("cap-{}", s.canvas_revision),
            timestamp: now.format("%Y-%m-%d %H:%M:%S").to_string(),
            filename: fname.clone(),
            file_path: Some(saved_path),
            url: None,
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
    });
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
            AnnotationTool::Arrow => {
                if s.editor.create_arrow(start, end) {
                    s.canvas_revision += 1;
                    s.status_override = Some(format!(
                        "Added Arrow annotation #{} in editor",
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
    state().update(|s| {
        s.editor.mark_saved();
        s.status_override = Some("Saved raster image and .xann annotation sidecar".to_owned());
    });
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

// History with Optimistic Undo (`desktop-native-ui` §5)
pub fn history_entries() -> Vec<HistoryEntry> {
    state().with(|s| {
        let q = s.search_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            s.history.entries.clone()
        } else {
            s.history
                .entries
                .iter()
                .filter(|e| {
                    e.filename.to_ascii_lowercase().contains(&q)
                        || e.kind.to_ascii_lowercase().contains(&q)
                })
                .cloned()
                .collect()
        }
    })
}

pub fn set_search_query(q: String) {
    state().update(|s| s.search_query = q);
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
    state().with(|s| s.workflows.clone())
}

pub fn toggle_workflow(id: &str) {
    state().update(|s| {
        if let Some(wf) = s.workflows.iter_mut().find(|w| w.id == id) {
            wf.enabled = !wf.enabled;
        }
    });
}

pub fn destinations() -> Vec<UploadDestination> {
    state().with(|s| s.destinations.clone())
}

pub fn set_default_destination(id: &str) {
    state().update(|s| {
        for d in &mut s.destinations {
            d.is_default = d.id == id;
            if d.is_default {
                d.enabled = true;
            }
        }
        s.status_override = Some(format!("Default upload destination set to {id}"));
    });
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
