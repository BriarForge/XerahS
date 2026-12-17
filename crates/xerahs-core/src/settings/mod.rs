//! `EDITOR-SETTINGS-001` & `SETTINGS-CATALOG-001`: Validated settings, unknown-field round-trip,
//! recent-file deduplication, and atomic private JSON persistence.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::path::Path;

/// Application-wide settings persisted atomically.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationSettings {
    pub theme: String,
    pub filename_pattern: String,
    pub active_window_pattern: String,
    pub save_folder: String,
    pub auto_increment_counter: i64,
    pub quick_confirm_region: bool,
    pub window_snapping: bool,
    pub copy_image_after_capture: bool,
    pub save_image_after_capture: bool,
    pub open_editor_after_capture: bool,
    pub upload_after_capture: bool,
    pub copy_url_after_upload: bool,
    pub max_history_entries: usize,
}

impl Default for ApplicationSettings {
    fn default() -> Self {
        Self {
            theme: "System".to_owned(),
            filename_pattern: "%y%mo%dT%h%mi_%ra{10}".to_owned(),
            active_window_pattern: "%y%mo%dT%h%mi_%pn_%ra{10}".to_owned(),
            save_folder: "~/Pictures/XerahS".to_owned(),
            auto_increment_counter: 0,
            quick_confirm_region: true,
            window_snapping: true,
            copy_image_after_capture: true,
            save_image_after_capture: true,
            open_editor_after_capture: false,
            upload_after_capture: false,
            copy_url_after_upload: true,
            max_history_entries: 500,
        }
    }
}

/// Writes JSON atomically (write temp file in same directory, then rename).
pub fn write_private_json_atomic<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// EDITOR-SETTINGS-001 conformance operations
// ---------------------------------------------------------------------------

fn is_valid_hex_color(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else {
        return false;
    };
    (hex.len() == 6 || hex.len() == 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Validates and loads editor settings with field-level isolation (ESET-001, ESET-002, ESET-015).
pub fn load_editor_settings(stored: &Value) -> Value {
    let src = stored.as_object();
    let mut out = Map::new();
    let mut diagnostics: Vec<String> = Vec::new();

    // Preserve unknown keys for forward-compatibility (ESET-003)
    if let Some(map) = src {
        for (k, v) in map {
            out.insert(k.clone(), v.clone());
        }
    }

    // Booleans
    let bool_fields: &[(&str, bool)] = &[
        ("UseSystemTheme", true),
        ("UseSystemAccentColor", true),
        ("RememberWindowState", true),
        ("IsWindowMaximized", true),
        ("TextBold", true),
        ("TextItalic", false),
        ("SpeechBalloonTextBold", true),
        ("SpeechBalloonTextItalic", false),
        ("AutoCopyImageToClipboard", false),
        ("AutoCloseEditorOnTask", false),
        ("ZoomToFitOnOpen", false),
        ("ShowExitConfirmation", false),
        ("Shadow", false),
        ("MagnifierEllipse", false),
        ("SpotlightEllipse", false),
    ];
    for &(key, def) in bool_fields {
        match src.and_then(|m| m.get(key)) {
            None => {
                out.insert(key.to_owned(), json!(def));
            }
            Some(Value::Bool(b)) => {
                out.insert(key.to_owned(), json!(b));
            }
            Some(_) => {
                out.insert(key.to_owned(), json!(def));
                diagnostics.push(format!("invalid-{key}"));
            }
        }
    }

    // Integers with bounds
    let int_fields: &[(&str, i64, i64, i64)] = &[
        ("Thickness", 4, 1, 100),
        ("CornerRadius", 0, 0, 500),
        ("MaxRecentImageFiles", 10, 0, 100),
    ];
    for &(key, def, min_v, max_v) in int_fields {
        match src.and_then(|m| m.get(key)) {
            None => {
                out.insert(key.to_owned(), json!(def));
            }
            Some(v) => {
                let parsed = v.as_i64().filter(|&n| n >= min_v && n <= max_v);
                if let Some(n) = parsed {
                    out.insert(key.to_owned(), json!(n));
                } else {
                    out.insert(key.to_owned(), json!(def));
                    diagnostics.push(format!("invalid-{key}"));
                }
            }
        }
    }

    // Numbers with bounds
    let num_fields: &[(&str, f64, f64, f64)] = &[
        ("BlurStrength", 30.0, 1.0, 100.0),
        ("PixelateStrength", 20.0, 1.0, 100.0),
        ("MagnifierStrength", 2.0, 1.0, 10.0),
        ("SpotlightStrength", 30.0, 0.0, 100.0),
        ("SpotlightBlur", 0.0, 0.0, 100.0),
        ("ShadowBlurRadius", 4.0, 0.0, 100.0),
        ("ShadowOpacity", 1.0, 0.0, 1.0),
        ("ShadowOffsetX", 3.0, -200.0, 200.0),
        ("ShadowOffsetY", 3.0, -200.0, 200.0),
        ("TextFontSize", 24.0, 1.0, 500.0),
        ("SpeechBalloonFontSize", 24.0, 1.0, 500.0),
        ("StepFontSize", 0.0, 0.0, 500.0),
        ("WindowWidth", 1280.0, 200.0, 16384.0),
        ("WindowHeight", 720.0, 200.0, 16384.0),
    ];
    for &(key, def, min_v, max_v) in num_fields {
        match src.and_then(|m| m.get(key)) {
            None => {
                out.insert(key.to_owned(), num_value(def));
            }
            Some(v) => {
                let parsed = v
                    .as_f64()
                    .filter(|n| n.is_finite() && *n >= min_v && *n <= max_v);
                if let Some(n) = parsed {
                    out.insert(key.to_owned(), num_value(n));
                } else {
                    out.insert(key.to_owned(), num_value(def));
                    diagnostics.push(format!("invalid-{key}"));
                }
            }
        }
    }

    // Strings
    let str_fields: &[(&str, &str, usize)] = &[
        ("TextFontFamily", "", 128),
        ("SpeechBalloonFontFamily", "", 128),
        ("StepType", "Numeric", 64),
    ];
    for &(key, def, max_len) in str_fields {
        match src.and_then(|m| m.get(key)) {
            None => {
                out.insert(key.to_owned(), json!(def));
            }
            Some(Value::String(s)) if s.chars().count() <= max_len => {
                out.insert(key.to_owned(), json!(s));
            }
            Some(_) => {
                out.insert(key.to_owned(), json!(def));
                diagnostics.push(format!("invalid-{key}"));
            }
        }
    }

    // Enums
    let enum_fields: &[(&str, &str, &[&str])] = &[
        ("Theme", "Dark", &["Dark", "Light", "System"]),
        (
            "LastUsedAnnotationTool",
            "Rectangle",
            &[
                "Select", "Rectangle", "Ellipse", "Line", "Arrow", "Freehand", "Text",
                "SpeechBalloon", "Number", "Blur", "Pixelate", "Highlight", "Spotlight",
                "Magnifier", "Crop", "CutOut", "Image",
            ],
        ),
        ("BorderStyle", "Solid", &["Solid", "Dashed", "Dotted"]),
        ("ArrowStyle", "Classic", &["Classic", "Filled", "Open", "Diamond"]),
        ("CursorType", "Default", &["Default", "Crosshair", "Hand", "Move"]),
        ("TextHorizontalAlignment", "Center", &["Left", "Center", "Right"]),
        ("SpeechBalloonTextHorizontalAlignment", "Center", &["Left", "Center", "Right"]),
    ];
    for &(key, def, allowed) in enum_fields {
        match src.and_then(|m| m.get(key)) {
            None => {
                out.insert(key.to_owned(), json!(def));
            }
            Some(Value::String(s)) if allowed.contains(&s.as_str()) => {
                out.insert(key.to_owned(), json!(s));
            }
            Some(_) => {
                out.insert(key.to_owned(), json!(def));
                diagnostics.push(format!("invalid-{key}"));
            }
        }
    }

    // Colors
    let color_fields: &[(&str, &str)] = &[
        ("AccentColorHex", "#FF3E83F2"),
        ("BorderColorHex", "#FFFF0000"),
        ("FillColorHex", "#00000000"),
        ("ShadowColorHex", "#80000000"),
    ];
    for &(key, def) in color_fields {
        match src.and_then(|m| m.get(key)) {
            None => {
                out.insert(key.to_owned(), json!(def));
            }
            Some(Value::String(s)) if is_valid_hex_color(s) => {
                out.insert(key.to_owned(), json!(s));
            }
            Some(_) => {
                out.insert(key.to_owned(), json!(def));
                diagnostics.push(format!("invalid-{key}"));
            }
        }
    }

    // Collections
    match src.and_then(|m| m.get("RecentImageFiles")) {
        None => {
            out.insert("RecentImageFiles".to_owned(), json!([]));
        }
        Some(Value::Array(arr)) if arr.iter().all(Value::is_string) => {
            out.insert("RecentImageFiles".to_owned(), Value::Array(arr.clone()));
        }
        Some(_) => {
            out.insert("RecentImageFiles".to_owned(), json!([]));
            diagnostics.push("invalid-RecentImageFiles".to_owned());
        }
    }

    if let Some(first) = diagnostics.first() {
        out.insert("diagnostic".to_owned(), json!(first));
    }
    if !diagnostics.is_empty() {
        out.insert("diagnostics".to_owned(), json!(diagnostics));
    }
    Value::Object(out)
}

fn num_value(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

/// ESET-012 recent files deduplication (case-insensitive on Windows/macOS).
pub fn recent_files_add(input: &Value) -> Value {
    let platform = input.get("platform").and_then(Value::as_str).unwrap_or("linux");
    let case_insensitive = matches!(platform, "windows" | "macos");
    let max = input.get("maximum").and_then(Value::as_u64).unwrap_or(10) as usize;
    let existing: Vec<String> = input
        .get("existing")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(ToOwned::to_owned).collect())
        .unwrap_or_default();
    let add = input.get("add").and_then(Value::as_str).unwrap_or("").to_owned();

    let norm = |s: &str| -> String {
        if case_insensitive {
            s.to_ascii_lowercase()
        } else {
            s.to_owned()
        }
    };

    let target_norm = norm(&add);
    let mut items: Vec<String> = Vec::new();
    if !add.is_empty() {
        items.push(add);
    }
    for entry in existing {
        if norm(&entry) != target_norm {
            items.push(entry);
        }
    }
    items.truncate(max);
    json!({
        "count": items.len(),
        "items": items,
    })
}

/// ESET-003 settings round-trip preserving unknown fields while applying known edits.
pub fn settings_round_trip(input: &Value) -> Value {
    let mut merged = match input.get("stored").and_then(Value::as_object) {
        Some(m) => m.clone(),
        None => Map::new(),
    };
    if let Some(change) = input.get("change").and_then(Value::as_object) {
        for (k, v) in change {
            merged.insert(k.clone(), v.clone());
        }
    }
    load_editor_settings(&Value::Object(merged))
}
