//! `EDITOR-SESSION-001`, `EDITOR-ANNOTATIONS-001`, `EDITOR-CANVAS-001`, and `EDITOR-EFFECTS-001`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

// ---------------------------------------------------------------------------
// EDITOR-ANNOTATIONS-001: Step formatting & allocation (EA-009)
// ---------------------------------------------------------------------------

/// Formats a step number according to EA-009 (bijective spreadsheet letters, greedy Roman, plain digits for <= 0).
pub fn step_format(value: i64, style: &str) -> String {
    if value <= 0 {
        return value.to_string();
    }
    match style.to_ascii_lowercase().as_str() {
        "uppercaseletter" | "uppercase_letter" => bijective_letters(value as u64, true),
        "lowercaseletter" | "lowercase_letter" => bijective_letters(value as u64, false),
        "uppercaseroman" | "uppercase_roman" => greedy_roman(value as u64, true),
        "lowercaseroman" | "lowercase_roman" => greedy_roman(value as u64, false),
        _ => value.to_string(),
    }
}

fn bijective_letters(mut n: u64, upper: bool) -> String {
    let base = if upper { b'A' } else { b'a' };
    let mut chars = Vec::new();
    while n > 0 {
        n -= 1;
        chars.push((base + (n % 26) as u8) as char);
        n /= 26;
    }
    chars.into_iter().rev().collect()
}

fn greedy_roman(mut n: u64, upper: bool) -> String {
    const TABLE: &[(u64, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for &(val, sym) in TABLE {
        while n >= val {
            out.push_str(sym);
            n -= val;
        }
    }
    if upper {
        out
    } else {
        out.to_ascii_lowercase()
    }
}

/// Allocates the next step value per EA-009.
pub fn step_allocation(highest: i64, start: i64, reset: bool) -> Value {
    let clamped_start = start.clamp(1, 10);
    if reset {
        let retired = if highest > 0 { 1 } else { 0 };
        json!({ "next": clamped_start, "retired": retired })
    } else {
        let next = (highest + 1).max(clamped_start);
        json!({ "next": next, "retired": 0 })
    }
}

// ---------------------------------------------------------------------------
// EDITOR-SESSION-001: Document model, history, ES-025 renderer, .xann & sidecar
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AnnotationKind {
    Rectangle,
    Ellipse,
    Line { x0: f64, y0: f64, x1: f64, y1: f64 },
    Arrow { x0: f64, y0: f64, x1: f64, y1: f64 },
    Highlighter,
    Text { x: f64, y: f64, content: String },
    Spotlight,
    Step { cx: f64, cy: f64, number: i64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RectAnnotation {
    pub id: usize,
    pub kind: AnnotationKind,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub stroke_color: String,
    pub fill_color: String,
    pub stroke_width: f64,
    pub rotation_degrees: f64,
    pub opacity: f64,
}

#[derive(Debug, Clone)]
struct HistorySnapshot {
    annotations: Vec<RectAnnotation>,
    selected: Vec<usize>,
}

/// Interactive editor session with atomic undo/redo and persistence checkpoint tracking (ES-005..ES-027).
#[derive(Debug, Clone)]
pub struct EditorSession {
    pub source_width: u32,
    pub source_height: u32,
    pub annotations: Vec<RectAnnotation>,
    pub selected: Vec<usize>,
    pub tool_stroke_color: String,
    pub tool_fill_color: String,
    pub tool_stroke_width: f64,
    pub tool_opacity: f64,
    next_id: usize,
    undo_stack: Vec<HistorySnapshot>,
    redo_stack: Vec<HistorySnapshot>,
    /// Index in the undo timeline where the last save happened (`None` if truncated or never saved).
    saved_depth: Option<usize>,
}

impl EditorSession {
    pub fn new(source_width: u32, source_height: u32) -> Self {
        Self {
            source_width,
            source_height,
            annotations: Vec::new(),
            selected: Vec::new(),
            tool_stroke_color: "#FFFF0000".to_owned(),
            tool_fill_color: "#00000000".to_owned(),
            tool_stroke_width: 4.0,
            tool_opacity: 1.0,
            next_id: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            saved_depth: Some(0),
        }
    }

    pub fn undo_count(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_count(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn is_dirty(&self) -> bool {
        self.saved_depth != Some(self.undo_stack.len())
    }

    pub fn mark_saved(&mut self) {
        self.saved_depth = Some(self.undo_stack.len());
    }

    fn push_undo(&mut self) {
        let current_depth = self.undo_stack.len();
        self.undo_stack.push(HistorySnapshot {
            annotations: self.annotations.clone(),
            selected: self.selected.clone(),
        });
        if !self.redo_stack.is_empty() {
            if let Some(sd) = self.saved_depth {
                if sd > current_depth {
                    self.saved_depth = None;
                }
            }
            self.redo_stack.clear();
        }
    }

    pub fn create_rectangle(&mut self, start: [f64; 2], end: [f64; 2]) -> bool {
        let left = start[0].min(end[0]);
        let right = start[0].max(end[0]);
        let top = start[1].min(end[1]);
        let bottom = start[1].max(end[1]);
        if right <= left || bottom <= top {
            return false;
        }
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        self.annotations.push(RectAnnotation {
            id,
            kind: AnnotationKind::Rectangle,
            left,
            top,
            right,
            bottom,
            stroke_color: self.tool_stroke_color.clone(),
            fill_color: self.tool_fill_color.clone(),
            stroke_width: self.tool_stroke_width,
            rotation_degrees: 0.0,
            opacity: self.tool_opacity,
        });
        self.selected = vec![id];
        true
    }

    pub fn create_ellipse(&mut self, start: [f64; 2], end: [f64; 2]) -> bool {
        let left = start[0].min(end[0]);
        let right = start[0].max(end[0]);
        let top = start[1].min(end[1]);
        let bottom = start[1].max(end[1]);
        if (right - left) < 2.0 || (bottom - top) < 2.0 {
            return false;
        }
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        self.annotations.push(RectAnnotation {
            id,
            kind: AnnotationKind::Ellipse,
            left,
            top,
            right,
            bottom,
            stroke_color: self.tool_stroke_color.clone(),
            fill_color: self.tool_fill_color.clone(),
            stroke_width: self.tool_stroke_width,
            rotation_degrees: 0.0,
            opacity: self.tool_opacity,
        });
        self.selected = vec![id];
        true
    }

    pub fn create_line(&mut self, start: [f64; 2], end: [f64; 2]) -> bool {
        let dx = end[0] - start[0];
        let dy = end[1] - start[1];
        if (dx * dx + dy * dy).sqrt() < 3.0 {
            return false;
        }
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        self.annotations.push(RectAnnotation {
            id,
            kind: AnnotationKind::Line {
                x0: start[0],
                y0: start[1],
                x1: end[0],
                y1: end[1],
            },
            left: start[0].min(end[0]),
            top: start[1].min(end[1]),
            right: start[0].max(end[0]),
            bottom: start[1].max(end[1]),
            stroke_color: self.tool_stroke_color.clone(),
            fill_color: self.tool_fill_color.clone(),
            stroke_width: self.tool_stroke_width,
            rotation_degrees: 0.0,
            opacity: self.tool_opacity,
        });
        self.selected = vec![id];
        true
    }

    pub fn create_highlighter(&mut self, start: [f64; 2], end: [f64; 2]) -> bool {
        let left = start[0].min(end[0]);
        let right = start[0].max(end[0]);
        let top = start[1].min(end[1]);
        let bottom = start[1].max(end[1]);
        if (right - left) < 2.0 || (bottom - top) < 2.0 {
            return false;
        }
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        self.annotations.push(RectAnnotation {
            id,
            kind: AnnotationKind::Highlighter,
            left,
            top,
            right,
            bottom,
            stroke_color: "#facc15".to_owned(),
            fill_color: "#facc15".to_owned(),
            stroke_width: 0.0,
            rotation_degrees: 0.0,
            opacity: 0.42,
        });
        self.selected = vec![id];
        true
    }

    pub fn create_text(&mut self, x: f64, y: f64, content: String) -> bool {
        if content.trim().is_empty() {
            return false;
        }
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        let w = (content.len() as f64 * 9.0).max(40.0);
        self.annotations.push(RectAnnotation {
            id,
            kind: AnnotationKind::Text { x, y, content },
            left: x,
            top: y - 16.0,
            right: x + w,
            bottom: y + 8.0,
            stroke_color: self.tool_stroke_color.clone(),
            fill_color: self.tool_fill_color.clone(),
            stroke_width: self.tool_stroke_width,
            rotation_degrees: 0.0,
            opacity: self.tool_opacity,
        });
        self.selected = vec![id];
        true
    }

    pub fn create_spotlight(&mut self, start: [f64; 2], end: [f64; 2]) -> bool {
        let left = start[0].min(end[0]);
        let right = start[0].max(end[0]);
        let top = start[1].min(end[1]);
        let bottom = start[1].max(end[1]);
        if (right - left) < 4.0 || (bottom - top) < 4.0 {
            return false;
        }
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        self.annotations.push(RectAnnotation {
            id,
            kind: AnnotationKind::Spotlight,
            left,
            top,
            right,
            bottom,
            stroke_color: self.tool_stroke_color.clone(),
            fill_color: "#000000".to_owned(),
            stroke_width: 2.0,
            rotation_degrees: 0.0,
            opacity: 0.55,
        });
        self.selected = vec![id];
        true
    }

    pub fn bring_selected_forward(&mut self) -> bool {
        let Some(&sel) = self.selected.first() else {
            return false;
        };
        let Some(pos) = self.annotations.iter().position(|a| a.id == sel) else {
            return false;
        };
        if pos + 1 >= self.annotations.len() {
            return false;
        }
        self.push_undo();
        self.annotations.swap(pos, pos + 1);
        true
    }

    pub fn send_selected_backward(&mut self) -> bool {
        let Some(&sel) = self.selected.first() else {
            return false;
        };
        let Some(pos) = self.annotations.iter().position(|a| a.id == sel) else {
            return false;
        };
        if pos == 0 {
            return false;
        }
        self.push_undo();
        self.annotations.swap(pos, pos - 1);
        true
    }

    pub fn create_arrow(&mut self, start: [f64; 2], end: [f64; 2]) -> bool {
        let dx = end[0] - start[0];
        let dy = end[1] - start[1];
        if (dx * dx + dy * dy).sqrt() < 3.0 {
            return false;
        }
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        self.annotations.push(RectAnnotation {
            id,
            kind: AnnotationKind::Arrow {
                x0: start[0],
                y0: start[1],
                x1: end[0],
                y1: end[1],
            },
            left: start[0].min(end[0]),
            top: start[1].min(end[1]),
            right: start[0].max(end[0]),
            bottom: start[1].max(end[1]),
            stroke_color: self.tool_stroke_color.clone(),
            fill_color: self.tool_fill_color.clone(),
            stroke_width: self.tool_stroke_width,
            rotation_degrees: 0.0,
            opacity: self.tool_opacity,
        });
        self.selected = vec![id];
        true
    }

    pub fn create_step(&mut self, cx: f64, cy: f64) -> i64 {
        let highest = self
            .annotations
            .iter()
            .filter_map(|a| match a.kind {
                AnnotationKind::Step { number, .. } => Some(number),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let next = step_allocation(highest, 1, false)
            .get("next")
            .and_then(Value::as_i64)
            .unwrap_or(highest + 1);
        self.push_undo();
        let id = self.next_id;
        self.next_id += 1;
        let r = 18.0;
        self.annotations.push(RectAnnotation {
            id,
            kind: AnnotationKind::Step {
                cx,
                cy,
                number: next,
            },
            left: cx - r,
            top: cy - r,
            right: cx + r,
            bottom: cy + r,
            stroke_color: self.tool_stroke_color.clone(),
            fill_color: self.tool_stroke_color.clone(),
            stroke_width: self.tool_stroke_width,
            rotation_degrees: 0.0,
            opacity: self.tool_opacity,
        });
        self.selected = vec![id];
        next
    }

    pub fn hit_test(&self, x: f64, y: f64) -> Option<usize> {
        let pad = 8.0;
        for ann in self.annotations.iter().rev() {
            if x >= ann.left - pad
                && x <= ann.right + pad
                && y >= ann.top - pad
                && y <= ann.bottom + pad
            {
                return Some(ann.id);
            }
        }
        None
    }

    pub fn translate_all_for_crop(&mut self, ox: f64, oy: f64, new_w: u32, new_h: u32) {
        self.push_undo();
        self.source_width = new_w;
        self.source_height = new_h;
        for ann in &mut self.annotations {
            ann.left -= ox;
            ann.right -= ox;
            ann.top -= oy;
            ann.bottom -= oy;
            match &mut ann.kind {
                AnnotationKind::Rectangle
                | AnnotationKind::Ellipse
                | AnnotationKind::Highlighter
                | AnnotationKind::Spotlight => {}
                AnnotationKind::Line { x0, y0, x1, y1 }
                | AnnotationKind::Arrow { x0, y0, x1, y1 } => {
                    *x0 -= ox;
                    *y0 -= oy;
                    *x1 -= ox;
                    *y1 -= oy;
                }
                AnnotationKind::Text { x, y, .. } => {
                    *x -= ox;
                    *y -= oy;
                }
                AnnotationKind::Step { cx, cy, .. } => {
                    *cx -= ox;
                    *cy -= oy;
                }
            }
        }
    }

    pub fn select(&mut self, ids: Vec<usize>) {
        // ES-026: Selection alone is not a history mutation.
        let valid: BTreeSet<usize> = self.annotations.iter().map(|a| a.id).collect();
        self.selected = ids.into_iter().filter(|id| valid.contains(id)).collect();
    }

    pub fn move_selection(&mut self, dx: f64, dy: f64) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        for ann in &mut self.annotations {
            if self.selected.contains(&ann.id) {
                ann.left += dx;
                ann.right += dx;
                ann.top += dy;
                ann.bottom += dy;
                match &mut ann.kind {
                    AnnotationKind::Rectangle
                    | AnnotationKind::Ellipse
                    | AnnotationKind::Highlighter
                    | AnnotationKind::Spotlight => {}
                    AnnotationKind::Line { x0, y0, x1, y1 }
                    | AnnotationKind::Arrow { x0, y0, x1, y1 } => {
                        *x0 += dx;
                        *y0 += dy;
                        *x1 += dx;
                        *y1 += dy;
                    }
                    AnnotationKind::Text { x, y, .. } => {
                        *x += dx;
                        *y += dy;
                    }
                    AnnotationKind::Step { cx, cy, .. } => {
                        *cx += dx;
                        *cy += dy;
                    }
                }
            }
        }
    }

    pub fn set_stroke_width(&mut self, value: f64) {
        self.tool_stroke_width = value;
        if !self.selected.is_empty() {
            self.push_undo();
            for ann in &mut self.annotations {
                if self.selected.contains(&ann.id) {
                    ann.stroke_width = value;
                }
            }
        }
    }

    pub fn set_stroke_color(&mut self, value: String) {
        self.tool_stroke_color = value.clone();
        if !self.selected.is_empty() {
            self.push_undo();
            for ann in &mut self.annotations {
                if self.selected.contains(&ann.id) {
                    ann.stroke_color = value.clone();
                }
            }
        }
    }

    pub fn set_fill_color(&mut self, value: String) {
        self.tool_fill_color = value.clone();
        if !self.selected.is_empty() {
            self.push_undo();
            for ann in &mut self.annotations {
                if self.selected.contains(&ann.id) {
                    ann.fill_color = value.clone();
                }
            }
        }
    }

    pub fn set_opacity(&mut self, value: f64) {
        self.tool_opacity = value;
        if !self.selected.is_empty() {
            self.push_undo();
            for ann in &mut self.annotations {
                if self.selected.contains(&ann.id) {
                    ann.opacity = value;
                }
            }
        }
    }

    pub fn delete_selection(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.push_undo();
        let sel: BTreeSet<usize> = self.selected.iter().copied().collect();
        self.annotations.retain(|a| !sel.contains(&a.id));
        self.selected.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(HistorySnapshot {
            annotations: self.annotations.clone(),
            selected: self.selected.clone(),
        });
        self.annotations = prev.annotations;
        self.selected = prev.selected;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(HistorySnapshot {
            annotations: self.annotations.clone(),
            selected: self.selected.clone(),
        });
        self.annotations = next.annotations;
        self.selected = next.selected;
        true
    }
}

/// Runs the `EDITOR-SESSION-001` `history` vector operation.
pub fn run_history_op(input: &Value) -> Value {
    let sw = input
        .get("source_size")
        .and_then(|v| v.get(0))
        .and_then(Value::as_u64)
        .unwrap_or(800) as u32;
    let sh = input
        .get("source_size")
        .and_then(|v| v.get(1))
        .and_then(Value::as_u64)
        .unwrap_or(600) as u32;
    let mut session = EditorSession::new(sw, sh);

    if let Some(ops) = input.get("operations").and_then(Value::as_array) {
        for op in ops {
            let name = op.get("op").and_then(Value::as_str).unwrap_or("");
            match name {
                "create-rectangle" => {
                    let s = parse_f64_pair(op.get("start")).unwrap_or([0.0, 0.0]);
                    let e = parse_f64_pair(op.get("end")).unwrap_or([0.0, 0.0]);
                    session.create_rectangle(s, e);
                }
                "select" => {
                    let ids = op
                        .get("ids")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(Value::as_u64)
                                .map(|n| n as usize)
                                .collect()
                        })
                        .unwrap_or_default();
                    session.select(ids);
                }
                "move-selection" => {
                    let d = parse_f64_pair(op.get("delta")).unwrap_or([0.0, 0.0]);
                    session.move_selection(d[0], d[1]);
                }
                "set-stroke-width" => {
                    if let Some(v) = op.get("value").and_then(Value::as_f64) {
                        session.set_stroke_width(v);
                    }
                }
                "set-stroke-color" => {
                    if let Some(v) = op.get("value").and_then(Value::as_str) {
                        session.set_stroke_color(v.to_owned());
                    }
                }
                "set-fill-color" => {
                    if let Some(v) = op.get("value").and_then(Value::as_str) {
                        session.set_fill_color(v.to_owned());
                    }
                }
                "set-opacity" => {
                    if let Some(v) = op.get("value").and_then(Value::as_f64) {
                        session.set_opacity(v);
                    }
                }
                "delete-selection" => session.delete_selection(),
                "undo" => {
                    session.undo();
                }
                "redo" => {
                    session.redo();
                }
                "mark-saved" => session.mark_saved(),
                _ => {}
            }
        }
    }

    let mut out = json!({
        "annotation_count": session.annotations.len(),
        "selected_count": session.selected.len(),
        "tool_stroke_width": num_json(session.tool_stroke_width),
        "undo_count": session.undo_count(),
        "redo_count": session.redo_count(),
        "dirty": session.is_dirty(),
    });
    if let Some(first) = session.annotations.first() {
        out["rectangle_bounds"] = json!([
            num_json(first.left),
            num_json(first.top),
            num_json(first.right),
            num_json(first.bottom),
        ]);
        out["stroke_color"] = json!(first.stroke_color);
        out["fill_color"] = json!(first.fill_color);
        out["stroke_width"] = num_json(first.stroke_width);
        out["rotation_degrees"] = num_json(first.rotation_degrees);
        out["opacity"] = num_json(first.opacity);
    }
    if let Some(second) = session.annotations.get(1) {
        out["second_stroke_width"] = num_json(second.stroke_width);
    }
    out
}

fn num_json(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

fn parse_f64_pair(v: Option<&Value>) -> Option<[f64; 2]> {
    let arr = v?.as_array()?;
    Some([arr.first()?.as_f64()?, arr.get(1)?.as_f64()?])
}

/// Parses `#AARRGGBB` into `[a, r, g, b]` bytes.
pub fn parse_argb_hex(s: &str) -> Option<[u8; 4]> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 8 {
        return None;
    }
    let a = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let r = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
    let b = u8::from_str_radix(&hex[6..8], 16).ok()?;
    Some([a, r, g, b])
}

fn rect_overlap_area(px: f64, py: f64, l: f64, t: f64, r: f64, b: f64) -> f64 {
    let ox = ((px + 1.0).min(r) - px.max(l)).max(0.0);
    let oy = ((py + 1.0).min(b) - py.max(t)).max(0.0);
    ox * oy
}

/// ES-025 exact binary64 rectangle rasterizer.
pub fn run_render_op(input: &Value) -> Value {
    let w = input
        .get("source_size")
        .and_then(|v| v.get(0))
        .and_then(Value::as_u64)
        .unwrap_or(1) as usize;
    let h = input
        .get("source_size")
        .and_then(|v| v.get(1))
        .and_then(Value::as_u64)
        .unwrap_or(1) as usize;
    let fill_hex = input
        .get("source_fill")
        .and_then(Value::as_str)
        .unwrap_or("#FFFFFFFF");
    let bg = parse_argb_hex(fill_hex).unwrap_or([255, 255, 255, 255]);

    // Grid of [a, r, g, b] quantized bytes
    let mut grid = vec![bg; w * h];

    if let Some(anns) = input.get("annotations").and_then(Value::as_array) {
        for ann in anns {
            let start = parse_f64_pair(ann.get("start")).unwrap_or([0.0, 0.0]);
            let end = parse_f64_pair(ann.get("end")).unwrap_or([0.0, 0.0]);
            let l = start[0].min(end[0]);
            let r = start[0].max(end[0]);
            let t = start[1].min(end[1]);
            let b = start[1].max(end[1]);
            let sw = ann.get("strokeWidth").and_then(Value::as_f64).unwrap_or(4.0);
            let opacity = ann.get("opacity").and_then(Value::as_f64).unwrap_or(1.0);
            let stroke = parse_argb_hex(
                ann.get("strokeColor")
                    .and_then(Value::as_str)
                    .unwrap_or("#FFFF0000"),
            )
            .unwrap_or([255, 255, 0, 0]);
            let fill = parse_argb_hex(
                ann.get("fillColor")
                    .and_then(Value::as_str)
                    .unwrap_or("#00000000"),
            )
            .unwrap_or([0, 0, 0, 0]);

            let half = sw * 0.5;
            let ol = l - half;
            let ot = t - half;
            let or = r + half;
            let ob = b + half;
            let il = l + half;
            let it = t + half;
            let ir = r - half;
            let ib = b - half;
            let has_inner = ir > il && ib > it;

            let af_src = fill[0] as f64 / 255.0;
            let cf = [
                fill[1] as f64 / 255.0,
                fill[2] as f64 / 255.0,
                fill[3] as f64 / 255.0,
            ];
            let as_src = stroke[0] as f64 / 255.0;
            let cs = [
                stroke[1] as f64 / 255.0,
                stroke[2] as f64 / 255.0,
                stroke[3] as f64 / 255.0,
            ];

            for j in 0..h {
                for i in 0..w {
                    let px = i as f64;
                    let py = j as f64;
                    let cov_fill = rect_overlap_area(px, py, l, t, r, b);
                    let cov_outer = rect_overlap_area(px, py, ol, ot, or, ob);
                    let cov_inner = if has_inner {
                        rect_overlap_area(px, py, il, it, ir, ib)
                    } else {
                        0.0
                    };
                    let cov_stroke = (cov_outer - cov_inner).max(0.0);

                    let af = cov_fill * af_src;
                    let a_s = cov_stroke * as_src;
                    let layer_alpha = a_s + af * (1.0 - a_s);

                    let layer_c = if layer_alpha == 0.0 {
                        [0.0; 3]
                    } else {
                        [
                            (cs[0] * a_s + cf[0] * af * (1.0 - a_s)) / layer_alpha,
                            (cs[1] * a_s + cf[1] * af * (1.0 - a_s)) / layer_alpha,
                            (cs[2] * a_s + cf[2] * af * (1.0 - a_s)) / layer_alpha,
                        ]
                    };

                    let a_eff = layer_alpha * opacity;
                    let dst = grid[j * w + i];
                    let ad = dst[0] as f64 / 255.0;
                    let cd = [
                        dst[1] as f64 / 255.0,
                        dst[2] as f64 / 255.0,
                        dst[3] as f64 / 255.0,
                    ];

                    let ao = a_eff + ad * (1.0 - a_eff);
                    let co = if ao == 0.0 {
                        [0.0; 3]
                    } else {
                        [
                            (layer_c[0] * a_eff + cd[0] * ad * (1.0 - a_eff)) / ao,
                            (layer_c[1] * a_eff + cd[1] * ad * (1.0 - a_eff)) / ao,
                            (layer_c[2] * a_eff + cd[2] * ad * (1.0 - a_eff)) / ao,
                        ]
                    };

                    let q = |v: f64| -> u8 { (v * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8 };
                    grid[j * w + i] = [q(ao), q(co[0]), q(co[1]), q(co[2])];
                }
            }
        }
    }

    let mut rows = Vec::with_capacity(h);
    for j in 0..h {
        let mut row = Vec::with_capacity(w);
        for i in 0..w {
            let p = grid[j * w + i];
            row.push(format!("#{:02X}{:02X}{:02X}{:02X}", p[0], p[1], p[2], p[3]));
        }
        rows.push(row);
    }
    json!({ "pixels": rows })
}

fn has_unsafe_extension_key(v: &Value) -> bool {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if k == "$ref" || k == "__proto__" || k == "constructor" || k == "prototype" {
                    return true;
                }
                if has_unsafe_extension_key(val) {
                    return true;
                }
            }
            false
        }
        Value::Array(arr) => arr.iter().any(has_unsafe_extension_key),
        _ => false,
    }
}

fn has_path_traversal(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return true;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return true;
    }
    path.split(['/', '\\']).any(|seg| seg == "..")
}

/// ES-015, ES-017, ES-028, ES-029 `.xann` validation with strict error precedence.
pub fn parse_document(doc: &Value) -> Value {
    let Some(obj) = doc.as_object() else {
        return json!({ "error": "document-invalid", "document_rewritten": false });
    };

    // Precedence 1: version check
    let version = obj.get("version").and_then(Value::as_i64);
    if version != Some(1) {
        return json!({ "error": "document-version-unsupported", "document_rewritten": false });
    }

    // Precedence 2: size / resource limits before pixel allocation (ES-028)
    let cw = obj.get("canvasWidth").and_then(Value::as_i64).unwrap_or(0);
    let ch = obj.get("canvasHeight").and_then(Value::as_i64).unwrap_or(0);
    if cw > 100_000 || ch > 100_000 || (cw > 0 && ch > 0 && cw.saturating_mul(ch) > 268_435_456) {
        return json!({ "error": "document-too-large", "pixels_allocated": false });
    }

    // Precedence 3: structural & security validity (ES-017, ES-029)
    if cw < 1 || ch < 1 {
        return json!({ "error": "document-invalid" });
    }
    if let Some(img_path) = obj.get("imagePath").and_then(Value::as_str) {
        if has_path_traversal(img_path) {
            return json!({ "error": "document-invalid" });
        }
    }
    if let Some(exts) = obj.get("extensions") {
        if has_unsafe_extension_key(exts) {
            return json!({ "error": "document-invalid" });
        }
    }
    if let Some(anns) = obj.get("annotations").and_then(Value::as_array) {
        let mut seen_ids = BTreeSet::new();
        for ann in anns {
            if let Some(id) = ann.get("id").and_then(Value::as_str) {
                if !seen_ids.insert(id.to_owned()) {
                    return json!({ "error": "document-invalid" });
                }
            }
        }
    }

    json!({ "ok": true, "version": 1 })
}

const KNOWN_ANNOTATION_TYPES: &[&str] = &[
    "rectangle",
    "ellipse",
    "line",
    "arrow",
    "freehand",
    "text",
    "speech-balloon",
    "step",
    "blur",
    "pixelate",
    "highlight",
    "spotlight",
    "magnifier",
    "image",
    "crop",
    "cut-out",
];

const KNOWN_ROOT_KEYS: &[&str] = &[
    "version",
    "imagePath",
    "imageHash",
    "canvasWidth",
    "canvasHeight",
    "createdAt",
    "modifiedAt",
    "sourceImagePngBase64",
    "embeddedImages",
    "annotations",
];

const KNOWN_ANN_KEYS: &[&str] = &[
    "id",
    "type",
    "start",
    "end",
    "strokeColor",
    "fillColor",
    "strokeWidth",
    "rotationDegrees",
    "opacity",
    "zIndex",
];

/// ES-015 round-trip preserving unknown fields and unsupported annotation types.
pub fn round_trip_document(doc: &Value) -> Value {
    let check = parse_document(doc);
    if check.get("error").is_some() {
        return check;
    }
    let mut preserved_paths = Vec::new();
    let mut unsupported_placeholders = 0usize;

    if let Some(obj) = doc.as_object() {
        for k in obj.keys() {
            if !KNOWN_ROOT_KEYS.contains(&k.as_str()) {
                preserved_paths.push(k.clone());
            }
        }
        if let Some(anns) = obj.get("annotations").and_then(Value::as_array) {
            for (i, ann) in anns.iter().enumerate() {
                if let Some(amap) = ann.as_object() {
                    let ty = amap.get("type").and_then(Value::as_str).unwrap_or("");
                    if !KNOWN_ANNOTATION_TYPES.contains(&ty) {
                        unsupported_placeholders += 1;
                        preserved_paths.push(format!("annotations[{i}].type"));
                    }
                    for k in amap.keys() {
                        if !KNOWN_ANN_KEYS.contains(&k.as_str()) {
                            preserved_paths.push(format!("annotations[{i}].{k}"));
                        }
                    }
                }
            }
        }
    }

    json!({
        "document": doc,
        "preserved_paths": preserved_paths,
        "unsupported_placeholders": unsupported_placeholders,
    })
}

/// ES-030 sidecar path resolution.
pub fn resolve_sidecar_path(raster_path: &str, existing_files: &[String]) -> Value {
    let write_path = format!("{raster_path}.xann");
    let baseline_path = match raster_path.rfind('.') {
        Some(dot) => format!("{}.xann", &raster_path[..dot]),
        None => format!("{raster_path}.xann"),
    };
    let read_path = if existing_files.iter().any(|f| f == &write_path) {
        Some(write_path.clone())
    } else if existing_files.iter().any(|f| f == &baseline_path) {
        Some(baseline_path)
    } else {
        None
    };
    json!({
        "write_path": write_path,
        "read_path": read_path,
    })
}

/// ES-014 & ES-030 save-sidecar policy.
pub fn save_sidecar_policy(input: &Value) -> Value {
    let existing_sidecar = input
        .get("existing_sidecar")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let existing_baseline = input
        .get("existing_baseline_sidecar")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ann_count = input
        .get("annotations")
        .and_then(Value::as_array)
        .map(|a| a.len())
        .unwrap_or(0);
    let sidecar_intent = input
        .get("sidecar_intent")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let default_path = input
        .get("raster_path")
        .and_then(Value::as_str)
        .map(|p| format!("{p}.xann"))
        .unwrap_or_else(|| "capture.png.xann".to_owned());

    if !sidecar_intent {
        return json!({
            "sidecar_exists": existing_sidecar,
            "sidecar_path": Value::Null,
            "baseline_untouched": true,
            "raster_untouched": true,
            "default_untouched": true,
        });
    }

    if ann_count == 0 {
        if existing_baseline {
            json!({
                "sidecar_exists": true,
                "sidecar_path": default_path,
                "baseline_untouched": true,
                "raster_untouched": true,
                "sidecar_annotation_count": 0,
            })
        } else {
            json!({
                "sidecar_exists": false,
                "sidecar_path": Value::Null,
                "baseline_untouched": true,
                "raster_untouched": true,
            })
        }
    } else {
        json!({
            "sidecar_exists": true,
            "sidecar_path": default_path,
            "baseline_untouched": true,
            "raster_untouched": true,
            "sidecar_annotation_count": ann_count,
        })
    }
}

// ---------------------------------------------------------------------------
// EDITOR-CANVAS-001: Canvas & image operations
// ---------------------------------------------------------------------------

pub fn apply_canvas_operations(input: &Value) -> Value {
    let mut w = input
        .get("source_size")
        .and_then(|v| v.get(0))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let mut h = input
        .get("source_size")
        .and_then(|v| v.get(1))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let mut points: Vec<[i64; 2]> = input
        .get("points")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|p| {
                    let a = p.as_array()?;
                    Some([a.first()?.as_i64()?, a.get(1)?.as_i64()?])
                })
                .collect()
        })
        .unwrap_or_default();

    let mut source_offset = [0i64, 0i64];
    let mut pixels_resampled = false;
    let mut history_delta = 0i64;
    let mut document_changed = false;

    if let Some(ops) = input.get("operations").and_then(Value::as_array) {
        for op in ops {
            let id = op.get("id").and_then(Value::as_str).unwrap_or("");
            match id {
                "rotate_90_clockwise" => {
                    let old_h = h;
                    for pt in &mut points {
                        let [x, y] = *pt;
                        *pt = [old_h - 1 - y, x];
                    }
                    std::mem::swap(&mut w, &mut h);
                    history_delta += 1;
                    document_changed = true;
                }
                "rotate_90_counterclockwise" => {
                    let old_w = w;
                    for pt in &mut points {
                        let [x, y] = *pt;
                        *pt = [y, old_w - 1 - x];
                    }
                    std::mem::swap(&mut w, &mut h);
                    history_delta += 1;
                    document_changed = true;
                }
                "rotate_180" => {
                    for pt in &mut points {
                        pt[0] = w - 1 - pt[0];
                        pt[1] = h - 1 - pt[1];
                    }
                    history_delta += 1;
                    document_changed = true;
                }
                "flip_horizontal" => {
                    for pt in &mut points {
                        pt[0] = w - 1 - pt[0];
                    }
                    history_delta += 1;
                    document_changed = true;
                }
                "flip_vertical" => {
                    for pt in &mut points {
                        pt[1] = h - 1 - pt[1];
                    }
                    history_delta += 1;
                    document_changed = true;
                }
                "resize_canvas" => {
                    let new_w = op
                        .get("size")
                        .and_then(|v| v.get(0))
                        .and_then(Value::as_i64)
                        .unwrap_or(w);
                    let new_h = op
                        .get("size")
                        .and_then(|v| v.get(1))
                        .and_then(Value::as_i64)
                        .unwrap_or(h);
                    let anchor = op.get("anchor").and_then(Value::as_str).unwrap_or("center");
                    let (ox, oy) = match anchor {
                        "top_left" => (0, 0),
                        "top_right" => (new_w - w, 0),
                        "bottom_left" => (0, new_h - h),
                        "bottom_right" => (new_w - w, new_h - h),
                        _ => ((new_w - w) / 2, (new_h - h) / 2),
                    };
                    source_offset = [ox, oy];
                    for pt in &mut points {
                        pt[0] += ox;
                        pt[1] += oy;
                    }
                    w = new_w;
                    h = new_h;
                    pixels_resampled = false;
                    history_delta += 1;
                    document_changed = true;
                }
                "resize_image" => {
                    let new_w = op
                        .get("size")
                        .and_then(|v| v.get(0))
                        .and_then(Value::as_i64)
                        .unwrap_or(w);
                    let new_h = op
                        .get("size")
                        .and_then(|v| v.get(1))
                        .and_then(Value::as_i64)
                        .unwrap_or(h);
                    w = new_w;
                    h = new_h;
                    pixels_resampled = true;
                    history_delta += 1;
                    document_changed = true;
                }
                "zoom_in" | "zoom_out" | "zoom_reset" | "pan" => {
                    // Viewport-only operations never mutate document or history.
                }
                _ => {}
            }
        }
    }

    let mut out = Map::new();
    out.insert("canvas_size".to_owned(), json!([w, h]));
    out.insert("points".to_owned(), json!(points));
    out.insert("source_offset".to_owned(), json!(source_offset));
    out.insert("pixels_resampled".to_owned(), json!(pixels_resampled));
    out.insert("history_delta".to_owned(), json!(history_delta));
    out.insert("document_changed".to_owned(), json!(document_changed));
    out.insert("dirty_delta".to_owned(), json!(document_changed));
    Value::Object(out)
}

// ---------------------------------------------------------------------------
// EDITOR-EFFECTS-001: Real RGBA pixel effects for live editor & export
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageEffectKind {
    Grayscale,
    Invert,
    Sepia,
    Pixelate(u32),
    BoxBlur(u32),
    Brightness(i32),
    Contrast(i32),
    Border(u32),
    RoundedCorners(u32),
}

/// Applies a deterministic RGBA image effect in place.
pub fn apply_effect_rgba(rgba: &mut [u8], width: u32, height: u32, effect: ImageEffectKind) {
    let w = width as usize;
    let h = height as usize;
    if rgba.len() < w * h * 4 || w == 0 || h == 0 {
        return;
    }
    match effect {
        ImageEffectKind::Grayscale => {
            for px in rgba.chunks_exact_mut(4) {
                let lum = ((px[0] as u32 * 299 + px[1] as u32 * 587 + px[2] as u32 * 114) / 1000) as u8;
                px[0] = lum;
                px[1] = lum;
                px[2] = lum;
            }
        }
        ImageEffectKind::Invert => {
            for px in rgba.chunks_exact_mut(4) {
                px[0] = 255 - px[0];
                px[1] = 255 - px[1];
                px[2] = 255 - px[2];
            }
        }
        ImageEffectKind::Sepia => {
            for px in rgba.chunks_exact_mut(4) {
                let r = px[0] as f32;
                let g = px[1] as f32;
                let b = px[2] as f32;
                px[0] = (0.393 * r + 0.769 * g + 0.189 * b).clamp(0.0, 255.0) as u8;
                px[1] = (0.349 * r + 0.686 * g + 0.168 * b).clamp(0.0, 255.0) as u8;
                px[2] = (0.272 * r + 0.534 * g + 0.131 * b).clamp(0.0, 255.0) as u8;
            }
        }
        ImageEffectKind::Brightness(delta) => {
            for px in rgba.chunks_exact_mut(4) {
                px[0] = (px[0] as i32 + delta).clamp(0, 255) as u8;
                px[1] = (px[1] as i32 + delta).clamp(0, 255) as u8;
                px[2] = (px[2] as i32 + delta).clamp(0, 255) as u8;
            }
        }
        ImageEffectKind::Contrast(amount) => {
            let f = (259.0 * (amount as f32 + 255.0)) / (255.0 * (259.0 - amount as f32).max(1.0));
            for px in rgba.chunks_exact_mut(4) {
                for c in 0..3 {
                    px[c] = (f * (px[c] as f32 - 128.0) + 128.0).clamp(0.0, 255.0) as u8;
                }
            }
        }
        ImageEffectKind::Border(thickness) => {
            let t = (thickness as usize).min(w / 2).min(h / 2);
            for y in 0..h {
                for x in 0..w {
                    if x < t || y < t || x >= w - t || y >= h - t {
                        let idx = (y * w + x) * 4;
                        rgba[idx] = 24;
                        rgba[idx + 1] = 24;
                        rgba[idx + 2] = 27;
                        rgba[idx + 3] = 255;
                    }
                }
            }
        }
        ImageEffectKind::RoundedCorners(radius) => {
            let r = (radius as f32).min(w as f32 * 0.5).min(h as f32 * 0.5);
            let r2 = r * r;
            for y in 0..h {
                for x in 0..w {
                    let cx = if (x as f32) < r {
                        r
                    } else if (x as f32) > (w as f32 - 1.0 - r) {
                        w as f32 - 1.0 - r
                    } else {
                        continue;
                    };
                    let cy = if (y as f32) < r {
                        r
                    } else if (y as f32) > (h as f32 - 1.0 - r) {
                        h as f32 - 1.0 - r
                    } else {
                        continue;
                    };
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    if dx * dx + dy * dy > r2 {
                        let idx = (y * w + x) * 4;
                        rgba[idx + 3] = 0;
                    }
                }
            }
        }
        ImageEffectKind::Pixelate(block) => {
            let b = (block as usize).max(2);
            let src = rgba.to_vec();
            for by in (0..h).step_by(b) {
                for bx in (0..w).step_by(b) {
                    let y_end = (by + b).min(h);
                    let x_end = (bx + b).min(w);
                    let mut sum = [0u64; 4];
                    let mut count = 0u64;
                    for y in by..y_end {
                        for x in bx..x_end {
                            let idx = (y * w + x) * 4;
                            for c in 0..4 {
                                sum[c] += src[idx + c] as u64;
                            }
                            count += 1;
                        }
                    }
                    let avg = [
                        (sum[0] / count) as u8,
                        (sum[1] / count) as u8,
                        (sum[2] / count) as u8,
                        (sum[3] / count) as u8,
                    ];
                    for y in by..y_end {
                        for x in bx..x_end {
                            let idx = (y * w + x) * 4;
                            rgba[idx..idx + 4].copy_from_slice(&avg);
                        }
                    }
                }
            }
        }
        ImageEffectKind::BoxBlur(radius) => {
            let r = (radius as isize).clamp(1, 24);
            let src = rgba.to_vec();
            for y in 0..h {
                for x in 0..w {
                    let mut sum = [0u64; 4];
                    let mut count = 0u64;
                    for dy in -r..=r {
                        let ny = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                        for dx in -r..=r {
                            let nx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                            let idx = (ny * w + nx) * 4;
                            for c in 0..4 {
                                sum[c] += src[idx + c] as u64;
                            }
                            count += 1;
                        }
                    }
                    let idx = (y * w + x) * 4;
                    for c in 0..4 {
                        rgba[idx + c] = (sum[c] / count) as u8;
                    }
                }
            }
        }
    }
}

/// Applies an effect to a rectangular sub-region `[x0..x1, y0..y1)` of an RGBA buffer.
pub fn apply_effect_region_rgba(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    rect: [u32; 4],
    effect: ImageEffectKind,
) {
    let x0 = rect[0].min(width);
    let y0 = rect[1].min(height);
    let x1 = rect[2].min(width);
    let y1 = rect[3].min(height);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let rw = (x1 - x0) as usize;
    let rh = (y1 - y0) as usize;
    let w = width as usize;
    let mut sub = vec![0u8; rw * rh * 4];
    for sy in 0..rh {
        let src_off = ((y0 as usize + sy) * w + x0 as usize) * 4;
        let dst_off = sy * rw * 4;
        sub[dst_off..dst_off + rw * 4].copy_from_slice(&rgba[src_off..src_off + rw * 4]);
    }
    apply_effect_rgba(&mut sub, rw as u32, rh as u32, effect);
    for sy in 0..rh {
        let dst_off = ((y0 as usize + sy) * w + x0 as usize) * 4;
        let src_off = sy * rw * 4;
        rgba[dst_off..dst_off + rw * 4].copy_from_slice(&sub[src_off..src_off + rw * 4]);
    }
}

/// Crops an RGBA buffer to `[x0..x1, y0..y1)` and returns `(new_w, new_h, new_rgba)`.
pub fn crop_rgba(rgba: &[u8], width: u32, height: u32, rect: [u32; 4]) -> Option<(u32, u32, Vec<u8>)> {
    let x0 = rect[0].min(width);
    let y0 = rect[1].min(height);
    let x1 = rect[2].min(width);
    let y1 = rect[3].min(height);
    if x1 <= x0 + 3 || y1 <= y0 + 3 {
        return None;
    }
    let nw = (x1 - x0) as usize;
    let nh = (y1 - y0) as usize;
    let w = width as usize;
    let mut out = vec![0u8; nw * nh * 4];
    for sy in 0..nh {
        let src_off = ((y0 as usize + sy) * w + x0 as usize) * 4;
        let dst_off = sy * nw * 4;
        out[dst_off..dst_off + nw * 4].copy_from_slice(&rgba[src_off..src_off + nw * 4]);
    }
    Some((nw as u32, nh as u32, out))
}

/// Rotates an RGBA buffer 90 degrees clockwise (`EDITOR-CANVAS-001`).
pub fn rotate_90_cw_rgba(rgba: &[u8], width: u32, height: u32) -> (u32, u32, Vec<u8>) {
    let w = width as usize;
    let h = height as usize;
    let nw = h;
    let nh = w;
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..h {
        for x in 0..w {
            let src = (y * w + x) * 4;
            let dx = h - 1 - y;
            let dy = x;
            let dst = (dy * nw + dx) * 4;
            out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
        }
    }
    (nw as u32, nh as u32, out)
}

/// Flips an RGBA buffer horizontally (`EDITOR-CANVAS-001`).
pub fn flip_horizontal_rgba(rgba: &mut [u8], width: u32, height: u32) {
    let w = width as usize;
    let h = height as usize;
    for y in 0..h {
        for x in 0..(w / 2) {
            let a = (y * w + x) * 4;
            let b = (y * w + (w - 1 - x)) * 4;
            for c in 0..4 {
                rgba.swap(a + c, b + c);
            }
        }
    }
}

/// Flips an RGBA buffer vertically (`EDITOR-CANVAS-001`).
pub fn flip_vertical_rgba(rgba: &mut [u8], width: u32, height: u32) {
    let row_bytes = width as usize * 4;
    let h = height as usize;
    for y in 0..(h / 2) {
        let top = y * row_bytes;
        let bot = (h - 1 - y) * row_bytes;
        let (left, right) = rgba.split_at_mut(bot);
        left[top..top + row_bytes].swap_with_slice(&mut right[..row_bytes]);
    }
}

fn parse_hex_rgba(hex: &str, default_rgb: (u8, u8, u8)) -> (u8, u8, u8, u8) {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return (r, g, b, 255);
        }
    } else if s.len() == 8 {
        if let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
            u8::from_str_radix(&s[6..8], 16),
        ) {
            return (r, g, b, a);
        }
    }
    (default_rgb.0, default_rgb.1, default_rgb.2, 255)
}

#[inline]
fn blend_px(buf: &mut [u8], w: i32, h: i32, x: i32, y: i32, r: u8, g: u8, b: u8, a: f64) {
    if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
        return;
    }
    let idx = ((y as usize) * (w as usize) + (x as usize)) * 4;
    if idx + 3 >= buf.len() {
        return;
    }
    let alpha = a.clamp(0.0, 1.0);
    let inv = 1.0 - alpha;
    buf[idx] = ((r as f64) * alpha + (buf[idx] as f64) * inv).round() as u8;
    buf[idx + 1] = ((g as f64) * alpha + (buf[idx + 1] as f64) * inv).round() as u8;
    buf[idx + 2] = ((b as f64) * alpha + (buf[idx + 2] as f64) * inv).round() as u8;
    buf[idx + 3] = 255;
}

fn fill_rect_rgba(
    buf: &mut [u8],
    w: i32,
    h: i32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    r: u8,
    g: u8,
    b: u8,
    a: f64,
) {
    let lx = (x0.min(x1).floor() as i32).max(0);
    let rx = (x0.max(x1).ceil() as i32).min(w);
    let ty = (y0.min(y1).floor() as i32).max(0);
    let by = (y0.max(y1).ceil() as i32).min(h);
    for y in ty..by {
        for x in lx..rx {
            blend_px(buf, w, h, x, y, r, g, b, a);
        }
    }
}

fn draw_thick_segment(
    buf: &mut [u8],
    w: i32,
    h: i32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    stroke: f64,
    r: u8,
    g: u8,
    b: u8,
    a: f64,
) {
    let radius = (stroke * 0.5).max(1.0);
    let pad = radius.ceil() as i32 + 1;
    let min_x = (x0.min(x1).floor() as i32 - pad).max(0);
    let max_x = (x0.max(x1).ceil() as i32 + pad).min(w - 1);
    let min_y = (y0.min(y1).floor() as i32 - pad).max(0);
    let max_y = (y0.max(y1).ceil() as i32 + pad).min(h - 1);
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len2 = dx * dx + dy * dy;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = x as f64 + 0.5;
            let py = y as f64 + 0.5;
            let t = if len2 < 1e-6 {
                0.0
            } else {
                (((px - x0) * dx + (py - y0) * dy) / len2).clamp(0.0, 1.0)
            };
            let cx = x0 + t * dx;
            let cy = y0 + t * dy;
            let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            if dist <= radius + 0.5 {
                let cov = (radius + 0.5 - dist).clamp(0.0, 1.0);
                blend_px(buf, w, h, x, y, r, g, b, a * cov);
            }
        }
    }
}

fn fill_triangle(
    buf: &mut [u8],
    w: i32,
    h: i32,
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    r: u8,
    g: u8,
    b: u8,
    a: f64,
) {
    let min_x = (p0.0.min(p1.0).min(p2.0).floor() as i32).max(0);
    let max_x = (p0.0.max(p1.0).max(p2.0).ceil() as i32).min(w - 1);
    let min_y = (p0.1.min(p1.1).min(p2.1).floor() as i32).max(0);
    let max_y = (p0.1.max(p1.1).max(p2.1).ceil() as i32).min(h - 1);
    let edge = |ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64| -> f64 {
        (cx - ax) * (by - ay) - (cy - ay) * (bx - ax)
    };
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = x as f64 + 0.5;
            let py = y as f64 + 0.5;
            let e0 = edge(p0.0, p0.1, p1.0, p1.1, px, py);
            let e1 = edge(p1.0, p1.1, p2.0, p2.1, px, py);
            let e2 = edge(p2.0, p2.1, p0.0, p0.1, px, py);
            if (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0) {
                blend_px(buf, w, h, x, y, r, g, b, a);
            }
        }
    }
}

fn draw_circle_filled(
    buf: &mut [u8],
    w: i32,
    h: i32,
    cx: f64,
    cy: f64,
    radius: f64,
    r: u8,
    g: u8,
    b: u8,
    a: f64,
) {
    let min_x = ((cx - radius).floor() as i32 - 1).max(0);
    let max_x = ((cx + radius).ceil() as i32 + 1).min(w - 1);
    let min_y = ((cy - radius).floor() as i32 - 1).max(0);
    let max_y = ((cy + radius).ceil() as i32 + 1).min(h - 1);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let d = ((x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2)).sqrt();
            if d <= radius + 0.5 {
                let cov = (radius + 0.5 - d).clamp(0.0, 1.0);
                blend_px(buf, w, h, x, y, r, g, b, a * cov);
            }
        }
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        _ => [0x00; 7],
    }
}

fn draw_bitmap_text(
    buf: &mut [u8],
    w: i32,
    h: i32,
    text: &str,
    x0: i32,
    y0: i32,
    scale: i32,
    r: u8,
    g: u8,
    b: u8,
    a: f64,
) {
    let sc = scale.max(1);
    for (ci, ch) in text.chars().enumerate() {
        let rows = glyph_5x7(ch);
        let gx = x0 + (ci as i32) * 6 * sc;
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    for sy in 0..sc {
                        for sx in 0..sc {
                            blend_px(buf, w, h, gx + rx * sc + sx, y0 + (ry as i32) * sc + sy, r, g, b, a);
                        }
                    }
                }
            }
        }
    }
}

/// Flattens all vector [`RectAnnotation`] layers onto a copy of `base_rgba` so saved,
/// copied, and uploaded PNG/JPEG/WEBP images include every drawn arrow, rectangle,
/// ellipse, line, highlight, spotlight, step badge, and text annotation.
pub fn flatten_annotations_rgba(
    base_rgba: &[u8],
    width: u32,
    height: u32,
    annotations: &[RectAnnotation],
    step_style: &str,
) -> Vec<u8> {
    let mut out = base_rgba.to_vec();
    if annotations.is_empty() || width == 0 || height == 0 {
        return out;
    }
    let w = width as i32;
    let h = height as i32;

    for ann in annotations {
        let (sr, sg, sb, sa) = parse_hex_rgba(&ann.stroke_color, (239, 68, 68));
        let alpha = (sa as f64 / 255.0) * ann.opacity.clamp(0.0, 1.0);
        let sw = ann.stroke_width.max(1.0);

        match &ann.kind {
            AnnotationKind::Rectangle => {
                if !ann.fill_color.eq_ignore_ascii_case("transparent") && !ann.fill_color.is_empty() {
                    let (fr, fg, fb, fa) = parse_hex_rgba(&ann.fill_color, (239, 68, 68));
                    let fa_f = (fa as f64 / 255.0) * ann.opacity.clamp(0.0, 1.0);
                    fill_rect_rgba(&mut out, w, h, ann.left, ann.top, ann.right, ann.bottom, fr, fg, fb, fa_f);
                }
                draw_thick_segment(&mut out, w, h, ann.left, ann.top, ann.right, ann.top, sw, sr, sg, sb, alpha);
                draw_thick_segment(&mut out, w, h, ann.right, ann.top, ann.right, ann.bottom, sw, sr, sg, sb, alpha);
                draw_thick_segment(&mut out, w, h, ann.right, ann.bottom, ann.left, ann.bottom, sw, sr, sg, sb, alpha);
                draw_thick_segment(&mut out, w, h, ann.left, ann.bottom, ann.left, ann.top, sw, sr, sg, sb, alpha);
            }
            AnnotationKind::Ellipse => {
                let cx = (ann.left + ann.right) * 0.5;
                let cy = (ann.top + ann.bottom) * 0.5;
                let rx = ((ann.right - ann.left).abs() * 0.5).max(1.0);
                let ry = ((ann.bottom - ann.top).abs() * 0.5).max(1.0);
                let steps = ((rx + ry) * 2.0).clamp(48.0, 360.0) as usize;
                let mut prev = (cx + rx, cy);
                for i in 1..=steps {
                    let theta = (i as f64 / steps as f64) * std::f64::consts::TAU;
                    let cur = (cx + rx * theta.cos(), cy + ry * theta.sin());
                    draw_thick_segment(&mut out, w, h, prev.0, prev.1, cur.0, cur.1, sw, sr, sg, sb, alpha);
                    prev = cur;
                }
            }
            AnnotationKind::Line { x0, y0, x1, y1 } => {
                draw_thick_segment(&mut out, w, h, *x0, *y0, *x1, *y1, sw, sr, sg, sb, alpha);
            }
            AnnotationKind::Arrow { x0, y0, x1, y1 } => {
                draw_thick_segment(&mut out, w, h, *x0, *y0, *x1, *y1, sw, sr, sg, sb, alpha);
                let dx = x1 - x0;
                let dy = y1 - y0;
                let len = (dx * dx + dy * dy).sqrt().max(1.0);
                let ux = dx / len;
                let uy = dy / len;
                let head = (sw * 4.0).clamp(12.0, 34.0);
                let wing = head * 0.52;
                let bx = x1 - ux * head;
                let by = y1 - uy * head;
                let p1 = (bx - uy * wing, by + ux * wing);
                let p2 = (bx + uy * wing, by - ux * wing);
                fill_triangle(&mut out, w, h, (*x1, *y1), p1, p2, sr, sg, sb, alpha);
            }
            AnnotationKind::Highlighter => {
                fill_rect_rgba(
                    &mut out,
                    w,
                    h,
                    ann.left,
                    ann.top,
                    ann.right,
                    ann.bottom,
                    250,
                    204,
                    21,
                    0.35 * ann.opacity.clamp(0.0, 1.0),
                );
            }
            AnnotationKind::Spotlight => {
                let dim = 0.58;
                fill_rect_rgba(&mut out, w, h, 0.0, 0.0, width as f64, ann.top.max(0.0), 0, 0, 0, dim);
                fill_rect_rgba(&mut out, w, h, 0.0, ann.bottom, width as f64, height as f64, 0, 0, 0, dim);
                fill_rect_rgba(&mut out, w, h, 0.0, ann.top, ann.left.max(0.0), ann.bottom, 0, 0, 0, dim);
                fill_rect_rgba(&mut out, w, h, ann.right, ann.top, width as f64, ann.bottom, 0, 0, 0, dim);
                draw_thick_segment(&mut out, w, h, ann.left, ann.top, ann.right, ann.top, 2.0, 255, 255, 255, 0.9);
                draw_thick_segment(&mut out, w, h, ann.right, ann.top, ann.right, ann.bottom, 2.0, 255, 255, 255, 0.9);
                draw_thick_segment(&mut out, w, h, ann.right, ann.bottom, ann.left, ann.bottom, 2.0, 255, 255, 255, 0.9);
                draw_thick_segment(&mut out, w, h, ann.left, ann.bottom, ann.left, ann.top, 2.0, 255, 255, 255, 0.9);
            }
            AnnotationKind::Step { cx, cy, number } => {
                let rad = 16.0;
                draw_circle_filled(&mut out, w, h, *cx, *cy, rad + 2.0, 255, 255, 255, alpha);
                draw_circle_filled(&mut out, w, h, *cx, *cy, rad, sr, sg, sb, alpha);
                let label = step_format(*number, step_style);
                let sc = 2;
                let tw = (label.len() as i32) * 6 * sc - sc;
                let th = 7 * sc;
                draw_bitmap_text(
                    &mut out,
                    w,
                    h,
                    &label,
                    (*cx as i32) - tw / 2,
                    (*cy as i32) - th / 2,
                    sc,
                    255,
                    255,
                    255,
                    1.0,
                );
            }
            AnnotationKind::Text { x, y, content } => {
                let sc = 2;
                let tw = (content.len().max(1) as i32) * 6 * sc + 12;
                let th = 7 * sc + 10;
                fill_rect_rgba(
                    &mut out,
                    w,
                    h,
                    *x - 6.0,
                    *y - 5.0,
                    *x - 6.0 + tw as f64,
                    *y - 5.0 + th as f64,
                    15,
                    23,
                    42,
                    0.85 * alpha,
                );
                draw_bitmap_text(
                    &mut out,
                    w,
                    h,
                    content,
                    *x as i32,
                    *y as i32,
                    sc,
                    255,
                    255,
                    255,
                    alpha,
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod flatten_tests {
    use super::*;

    #[test]
    fn flatten_annotations_draws_arrow_and_rect_into_rgba() {
        let base = vec![0u8; 64 * 64 * 4];
        let annotations = vec![
            RectAnnotation {
                id: 1,
                kind: AnnotationKind::Rectangle,
                left: 10.0,
                top: 10.0,
                right: 40.0,
                bottom: 40.0,
                stroke_color: "#ff0000".to_owned(),
                fill_color: "transparent".to_owned(),
                stroke_width: 4.0,
                rotation_degrees: 0.0,
                opacity: 1.0,
            },
            RectAnnotation {
                id: 2,
                kind: AnnotationKind::Arrow {
                    x0: 5.0,
                    y0: 50.0,
                    x1: 55.0,
                    y1: 50.0,
                },
                left: 5.0,
                top: 50.0,
                right: 55.0,
                bottom: 50.0,
                stroke_color: "#00ff00".to_owned(),
                fill_color: "transparent".to_owned(),
                stroke_width: 4.0,
                rotation_degrees: 0.0,
                opacity: 1.0,
            },
        ];
        let flat = flatten_annotations_rgba(&base, 64, 64, &annotations, "numeric");
        // Pixel on rectangle top edge (20, 10) should be red
        let r_idx = (10 * 64 + 20) * 4;
        assert!(flat[r_idx] > 200 && flat[r_idx + 1] < 20);
        // Pixel on arrow shaft (30, 50) should be green
        let g_idx = (50 * 64 + 30) * 4;
        assert!(flat[g_idx + 1] > 200 && flat[g_idx] < 20);
    }
}
