//! `REGION-CAPTURE-001`: Half-open physical pixel geometry, mixed-DPI mapping,
//! keyboard adjustment, composite coverage, last-region validation, and session state machine.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalRect {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

impl PhysicalRect {
    pub fn width(&self) -> i64 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i64 {
        (self.bottom - self.top).max(0)
    }

    pub fn is_positive(&self) -> bool {
        self.right > self.left && self.bottom > self.top
    }

    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let left = self.left.max(other.left);
        let top = self.top.max(other.top);
        let right = self.right.min(other.right);
        let bottom = self.bottom.min(other.bottom);
        if right > left && bottom > top {
            Some(Self { left, top, right, bottom })
        } else {
            None
        }
    }

    pub fn contains_point(&self, x: i64, y: i64) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LogicalRect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub id: String,
    pub physical: PhysicalRect,
    #[serde(default)]
    pub logical: Option<LogicalRect>,
    #[serde(default = "default_scale")]
    pub scale: f64,
}

fn default_scale() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogicalPointRef {
    pub display: String,
    pub logical: [f64; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapSelectionInput {
    pub topology: Vec<DisplayInfo>,
    pub start: LogicalPointRef,
    pub end: LogicalPointRef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapSelectionOutput {
    pub rectangle: PhysicalRect,
    pub output_size: [i64; 2],
}

/// RC-022 & RC-023: Map logical point on its display to clamped desktop physical pixel.
pub fn map_logical_point(display: &DisplayInfo, x: f64, y: f64) -> (i64, i64) {
    let logical = display.logical.unwrap_or(LogicalRect {
        left: display.physical.left as f64,
        top: display.physical.top as f64,
        right: display.physical.right as f64,
        bottom: display.physical.bottom as f64,
    });
    let px = (display.physical.left as f64 + (x - logical.left) * display.scale + 0.000001).floor() as i64;
    let py = (display.physical.top as f64 + (y - logical.top) * display.scale + 0.000001).floor() as i64;
    let cx = px.clamp(display.physical.left, display.physical.right);
    let cy = py.clamp(display.physical.top, display.physical.bottom);
    (cx, cy)
}

pub fn map_selection(input: &MapSelectionInput) -> Result<MapSelectionOutput, String> {
    let d0 = input
        .topology
        .iter()
        .find(|d| d.id == input.start.display)
        .ok_or_else(|| format!("unknown display {}", input.start.display))?;
    let d1 = input
        .topology
        .iter()
        .find(|d| d.id == input.end.display)
        .ok_or_else(|| format!("unknown display {}", input.end.display))?;

    let (x0, y0) = map_logical_point(d0, input.start.logical[0], input.start.logical[1]);
    let (x1, y1) = map_logical_point(d1, input.end.logical[0], input.end.logical[1]);
    let rect = PhysicalRect {
        left: x0.min(x1),
        top: y0.min(y1),
        right: x0.max(x1),
        bottom: y0.max(y1),
    };
    Ok(MapSelectionOutput {
        output_size: [rect.width(), rect.height()],
        rectangle: rect,
    })
}

fn desktop_bounds(topology: &[DisplayInfo]) -> PhysicalRect {
    if topology.is_empty() {
        return PhysicalRect { left: 0, top: 0, right: 1920, bottom: 1080 };
    }
    let mut left = i64::MAX;
    let mut top = i64::MAX;
    let mut right = i64::MIN;
    let mut bottom = i64::MIN;
    for d in topology {
        left = left.min(d.physical.left);
        top = top.min(d.physical.top);
        right = right.max(d.physical.right);
        bottom = bottom.max(d.physical.bottom);
    }
    PhysicalRect { left, top, right, bottom }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardStep {
    pub action: String,
    #[serde(default)]
    pub dx: i64,
    #[serde(default)]
    pub dy: i64,
    #[serde(default)]
    pub edge: Option<String>,
    #[serde(default)]
    pub delta: i64,
    #[serde(default)]
    pub precision: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardAdjustInput {
    pub topology: Vec<DisplayInfo>,
    pub rectangle: PhysicalRect,
    pub steps: Vec<KeyboardStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardAdjustOutput {
    pub rectangle: PhysicalRect,
}

/// RC-024: Apply keyboard move/resize steps clamped to desktop bounding box.
pub fn keyboard_adjust(input: &KeyboardAdjustInput) -> KeyboardAdjustOutput {
    let bounds = desktop_bounds(&input.topology);
    let mut r = input.rectangle;

    for step in &input.steps {
        let mult = if step.precision { 10 } else { 1 };
        match step.action.as_str() {
            "move" => {
                let w = r.width();
                let h = r.height();
                let new_left = (r.left + step.dx * mult).clamp(bounds.left, (bounds.right - w).max(bounds.left));
                let new_top = (r.top + step.dy * mult).clamp(bounds.top, (bounds.bottom - h).max(bounds.top));
                r = PhysicalRect {
                    left: new_left,
                    top: new_top,
                    right: new_left + w,
                    bottom: new_top + h,
                };
            }
            "resize" => {
                let d = step.delta * mult;
                match step.edge.as_deref() {
                    Some("left") => {
                        r.left = (r.left + d).clamp(bounds.left, r.right - 1);
                    }
                    Some("right") => {
                        r.right = (r.right + d).clamp(r.left + 1, bounds.right);
                    }
                    Some("top") => {
                        r.top = (r.top + d).clamp(bounds.top, r.bottom - 1);
                    }
                    Some("bottom") => {
                        r.bottom = (r.bottom + d).clamp(r.top + 1, bounds.bottom);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    KeyboardAdjustOutput { rectangle: r }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompositeCoverageInput {
    pub topology: Vec<DisplayInfo>,
    pub rectangle: PhysicalRect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompositeCoverageOutput {
    pub output_size: [i64; 2],
    pub transparent_pixels: i64,
    pub source_displays: Vec<String>,
}

/// RC-012 & RC-023: Compute exact covered vs transparent pixels across display topology.
pub fn composite_coverage(input: &CompositeCoverageInput) -> CompositeCoverageOutput {
    let r = input.rectangle;
    let total = r.width() * r.height();
    let mut source_displays = Vec::new();
    let mut intersections = Vec::new();
    for d in &input.topology {
        if let Some(inter) = r.intersect(&d.physical) {
            source_displays.push(d.id.clone());
            intersections.push(inter);
        }
    }
    // Sweep-line union area of intersecting rectangles
    let mut xs: Vec<i64> = Vec::new();
    for ir in &intersections {
        xs.push(ir.left);
        xs.push(ir.right);
    }
    xs.sort_unstable();
    xs.dedup();
    let mut covered: i64 = 0;
    for pair in xs.windows(2) {
        let x0 = pair[0];
        let x1 = pair[1];
        let mut ys: Vec<(i64, i64)> = intersections
            .iter()
            .filter(|ir| ir.left <= x0 && ir.right >= x1)
            .map(|ir| (ir.top, ir.bottom))
            .collect();
        ys.sort_unstable();
        let mut cur_start = None;
        let mut cur_end = 0i64;
        for (y0, y1) in ys {
            match cur_start {
                None => {
                    cur_start = Some(y0);
                    cur_end = y1;
                }
                Some(s) if y0 <= cur_end => {
                    cur_end = cur_end.max(y1);
                    let _ = s;
                }
                Some(s) => {
                    covered += (x1 - x0) * (cur_end - s);
                    cur_start = Some(y0);
                    cur_end = y1;
                }
            }
        }
        if let Some(s) = cur_start {
            covered += (x1 - x0) * (cur_end - s);
        }
    }

    CompositeCoverageOutput {
        output_size: [r.width(), r.height()],
        transparent_pixels: (total - covered).max(0),
        source_displays,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredDisplayRecord {
    pub id: String,
    pub physical: PhysicalRect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredLastRegion {
    pub version: u32,
    pub rectangle: PhysicalRect,
    pub displays: Vec<StoredDisplayRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LastRegionInput {
    pub stored: StoredLastRegion,
    pub topology: Vec<DisplayInfo>,
}

/// RC-027: Validate stored last region against current topology.
pub fn validate_last_region(input: &LastRegionInput) -> Value {
    if input.stored.version != 1 || !input.stored.rectangle.is_positive() {
        return serde_json::json!({ "error": "last-region-invalid", "captured": false });
    }
    for rec in &input.stored.displays {
        let Some(live) = input.topology.iter().find(|d| d.id == rec.id) else {
            return serde_json::json!({ "error": "last-region-invalid", "captured": false });
        };
        if live.physical != rec.physical {
            return serde_json::json!({ "error": "last-region-invalid", "captured": false });
        }
    }
    serde_json::json!({
        "captured": true,
        "rectangle": input.stored.rectangle,
        "output_size": [input.stored.rectangle.width(), input.stored.rectangle.height()]
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateMachineSettings {
    #[serde(default = "default_true")]
    pub quick_confirm: bool,
    #[serde(default)]
    pub snapping: bool,
}

impl Default for StateMachineSettings {
    fn default() -> Self {
        Self { quick_confirm: true, snapping: false }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapTarget {
    pub physical: PhysicalRect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateEventsInput {
    #[serde(default = "default_initial_state")]
    pub initial_state: String,
    #[serde(default)]
    pub settings: StateMachineSettings,
    #[serde(default)]
    pub topology: Vec<DisplayInfo>,
    #[serde(default)]
    pub snap_targets: Vec<SnapTarget>,
    pub events: Vec<Value>,
}

fn default_initial_state() -> String {
    "authorizing".to_owned()
}

/// RC-025 & RC-026: Region capture session state machine.
pub fn run_state_events(input: &StateEventsInput) -> Value {
    let bounds = desktop_bounds(&input.topology);
    let mut state = input.initial_state.clone();
    let mut overlay_shown = matches!(state.as_str(), "idle" | "selecting" | "selected");
    let mut diagnostic: Option<String> = None;
    let mut published_results: u32 = 0;
    let mut last_region_updated = false;
    let mut anchor: Option<(i64, i64)> = None;
    let mut rect: Option<PhysicalRect> = None;

    let is_terminal = |s: &str| matches!(s, "completed" | "cancelled" | "failed");

    for ev in &input.events {
        if is_terminal(&state) {
            // RC-016: ignore events after terminal transition
            continue;
        }
        let kind = ev.get("event").and_then(Value::as_str).unwrap_or("");
        match kind {
            "permission" => {
                if state == "authorizing" {
                    let val = ev.get("value").and_then(Value::as_str).unwrap_or("");
                    if val == "authorized" {
                        state = "preparing".to_owned();
                    } else if val == "denied" || val == "restricted" {
                        state = "failed".to_owned();
                        diagnostic = Some("capture-permission-denied".to_owned());
                        overlay_shown = false;
                        published_results += 1;
                    }
                }
            }
            "ready" => {
                if state == "preparing" {
                    state = "idle".to_owned();
                    overlay_shown = true;
                }
            }
            "pointer-down" => {
                if state == "idle" || state == "selected" {
                    if let Some(pt) = extract_point(ev) {
                        anchor = Some(pt);
                        state = "selecting".to_owned();
                    }
                }
            }
            "pointer-move" => {
                if state == "selecting" {
                    if let (Some((x0, y0)), Some((x1, y1))) = (anchor, extract_point(ev)) {
                        rect = Some(PhysicalRect {
                            left: x0.min(x1),
                            top: y0.min(y1),
                            right: x0.max(x1),
                            bottom: y0.max(y1),
                        });
                    }
                }
            }
            "pointer-up" => {
                if state == "selecting" {
                    if let (Some((x0, y0)), Some((x1, y1))) = (anchor, extract_point(ev)) {
                        let candidate = PhysicalRect {
                            left: x0.min(x1),
                            top: y0.min(y1),
                            right: x0.max(x1),
                            bottom: y0.max(y1),
                        };
                        if candidate.is_positive() {
                            rect = Some(candidate);
                            if input.settings.quick_confirm {
                                state = "capturing".to_owned();
                            } else {
                                state = "selected".to_owned();
                            }
                        } else if input.settings.snapping {
                            if let Some(target) = input
                                .snap_targets
                                .iter()
                                .find(|t| t.physical.contains_point(x1, y1))
                            {
                                let clamped = target.physical.intersect(&bounds).unwrap_or(target.physical);
                                rect = Some(clamped);
                                if input.settings.quick_confirm {
                                    state = "capturing".to_owned();
                                } else {
                                    state = "selected".to_owned();
                                }
                            } else {
                                rect = None;
                                state = "idle".to_owned();
                            }
                        } else {
                            rect = None;
                            state = "idle".to_owned();
                        }
                    }
                }
            }
            "key-enter" | "confirm" => {
                if state == "selected" {
                    if rect.map(|r| r.is_positive()).unwrap_or(false) {
                        state = "capturing".to_owned();
                    }
                }
            }
            "key-escape" | "cancel" => {
                state = "cancelled".to_owned();
                rect = None;
                published_results += 1;
            }
            "topology-changed" => {
                state = "cancelled".to_owned();
                diagnostic = Some("display-topology-changed".to_owned());
                rect = None;
                published_results += 1;
            }
            "capture-succeeded" => {
                if state == "capturing" {
                    state = "completed".to_owned();
                    last_region_updated = true;
                    published_results += 1;
                }
            }
            "capture-failed" => {
                if state == "capturing" {
                    state = "failed".to_owned();
                    diagnostic = Some("capture-source-failed".to_owned());
                    rect = None;
                    last_region_updated = false;
                    published_results += 1;
                }
            }
            _ => {}
        }
    }

    let result_val = if state == "completed" {
        serde_json::to_value(rect).unwrap_or(Value::Null)
    } else {
        Value::Null
    };

    let mut out = serde_json::json!({
        "state": state,
        "result": result_val,
        "overlay_shown": overlay_shown,
        "published_results": published_results,
        "last_region_updated": last_region_updated,
    });
    if let Some(d) = diagnostic {
        out["diagnostic"] = Value::String(d);
    }
    if let Some(r) = rect {
        out["rectangle"] = serde_json::to_value(r).unwrap();
    }
    out
}

fn extract_point(ev: &Value) -> Option<(i64, i64)> {
    let arr = ev.get("physical")?.as_array()?;
    Some((arr.first()?.as_i64()?, arr.get(1)?.as_i64()?))
}
