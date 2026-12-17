//! `FILENAME-GENERATION-001`: Deterministic, cross-platform filename/path/text/url token expansion.

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Parse mode for filename generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParseMode {
    Filename,
    Path,
    Text,
    Url,
}

/// Authorized random-file entry for `%rf{path}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RandomFileEntry {
    pub permission: String,
    #[serde(default)]
    pub content: Option<String>,
}

/// Immutable expansion context (FN-001).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpansionContext {
    pub local_time: String,
    pub unix_time: i64,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default)]
    pub counter: i64,
    #[serde(default)]
    pub width: Option<u64>,
    #[serde(default)]
    pub height: Option<u64>,
    #[serde(default)]
    pub window_title: Option<String>,
    #[serde(default)]
    pub process_name: Option<String>,
    #[serde(default)]
    pub user_name: Option<String>,
    #[serde(default)]
    pub login_domain: Option<String>,
    #[serde(default)]
    pub computer_name: Option<String>,
    #[serde(default)]
    pub random_bytes: Option<String>,
    #[serde(default)]
    pub random_files: BTreeMap<String, RandomFileEntry>,
}

fn default_locale() -> String {
    "en-US".to_owned()
}

/// Input request for `expand` and `preview`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpandInput {
    pub mode: ParseMode,
    pub pattern: String,
    #[serde(default)]
    pub extension: Option<String>,
    #[serde(default)]
    pub max_length: Option<usize>,
    pub context: ExpansionContext,
}

/// Typed expansion error (FN-026).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpansionError {
    pub code: String,
    pub token: Option<String>,
    pub offset: usize,
}

/// Result of `expand`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExpandOutput {
    Ok {
        value: String,
        next_counter: i64,
    },
    Err {
        error: ExpansionError,
        next_counter: i64,
    },
}

/// Result of `preview` (FN-015, FN-027).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PreviewOutput {
    Ok {
        value: String,
        next_counter: i64,
        committed_counter: i64,
    },
    Err {
        error: ExpansionError,
        next_counter: i64,
        committed_counter: i64,
    },
}

/// Ordered token list sorted longest-first for greedy matching (FN-018).
const TOKENS: &[&str] = &[
    "%radjective",
    "%ranimal",
    "%remoji",
    "%height",
    "%width",
    "%mon2",
    "%unix",
    "%guid",
    "%GUID",
    "%mon",
    "%uln",
    "%rna",
    "%yy",
    "%mo",
    "%mi",
    "%ms",
    "%pm",
    "%wy",
    "%w2",
    "%pn",
    "%un",
    "%cn",
    "%ia",
    "%iA",
    "%ix",
    "%iX",
    "%rn",
    "%ra",
    "%rx",
    "%rX",
    "%rf",
    "%%",
    "%y",
    "%d",
    "%h",
    "%s",
    "%w",
    "%t",
    "%i",
];

const ADJECTIVES: &[&str] = &[
    "Able", "Agile", "Amber", "Ancient", "Bold", "Brave", "Bright", "Brisk",
    "Calm", "Clever", "Cosmic", "Crisp", "Curious", "Daring", "Deep", "Eager",
    "Early", "Fair", "Fancy", "Fast", "Fearless", "Fierce", "Fluffy", "Gentle",
    "Giant", "Glad", "Golden", "Grand", "Happy", "Hidden", "Humble", "Icy",
    "Jolly", "Keen", "Kind", "Lively", "Lucky", "Lunar", "Mellow", "Merry",
    "Mighty", "Misty", "Noble", "Nimble", "Patient", "Polar", "Proud", "Quick",
    "Quiet", "Rapid", "Royal", "Rustic", "Silent", "Silver", "Smooth", "Solar",
    "Steady", "Sunny", "Swift", "Tidy", "Vivid", "Warm", "Wild", "Witty",
];

const ANIMALS: &[&str] = &[
    "Albatross", "Alpaca", "Badger", "Beaver", "Bison", "Bobcat", "Buffalo", "Camel",
    "Cheetah", "Cobra", "Cougar", "Coyote", "Crane", "Dingo", "Dolphin", "Eagle",
    "Echidna", "Elk", "Emu", "Falcon", "Ferret", "Finch", "Fox", "Gazelle",
    "Gecko", "Gibbon", "Heron", "Ibis", "Iguana", "Jackal", "Jaguar", "Kestrel",
    "Kiwi", "Koala", "Kookaburra", "Lemur", "Leopard", "Lynx", "Magpie", "Marmot",
    "Meerkat", "Moose", "Narwhal", "Ocelot", "Octopus", "Orca", "Otter", "Owl",
    "Panda", "Pelican", "Penguin", "Platypus", "Puffin", "Quokka", "Raven", "Salmon",
    "Seal", "Sparrow", "Tiger", "Toucan", "Walrus", "Wombat", "Yak", "Zebra",
];

const MONTHS_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];

const WEEKDAYS_EN: [&str; 7] = [
    "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
];

struct WallClock {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    millis: u32,
    iso_week: u32,
    weekday_idx: usize, // 0 = Monday .. 6 = Sunday
}

fn parse_wall_clock(s: &str) -> WallClock {
    // Format: YYYY-MM-DDTHH:MM:SS(.mmm)?(Z|+HH:MM|-HH:MM)
    let bytes = s.as_bytes();
    let parse_u32 = |a: usize, b: usize| -> u32 {
        std::str::from_utf8(bytes.get(a..b).unwrap_or(b"0"))
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    };
    let year = parse_u32(0, 4) as i32;
    let month = parse_u32(5, 7).clamp(1, 12);
    let day = parse_u32(8, 10).clamp(1, 31);
    let hour = parse_u32(11, 13);
    let minute = parse_u32(14, 16);
    let second = parse_u32(17, 19);
    let millis = if bytes.get(19) == Some(&b'.') {
        let mut end = 20;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        let frac = std::str::from_utf8(&bytes[20..end]).unwrap_or("0");
        let padded = format!("{frac:0<3}");
        padded[..3].parse().unwrap_or(0)
    } else {
        0
    };
    let date = NaiveDate::from_ymd_opt(year, month, day)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    let iso_week = date.iso_week().week();
    let weekday_idx = date.weekday().num_days_from_monday() as usize;
    WallClock {
        year,
        month,
        day,
        hour,
        minute,
        second,
        millis,
        iso_week,
        weekday_idx,
    }
}

enum RandomSource {
    Fixed { bytes: Vec<u8>, pos: usize },
    Preview { next: u8 },
    Crypto,
}

impl RandomSource {
    fn from_hex(hex: &str) -> Self {
        let mut bytes = Vec::with_capacity(hex.len() / 2);
        let raw = hex.as_bytes();
        let mut i = 0;
        while i + 1 < raw.len() {
            if let Ok(s) = std::str::from_utf8(&raw[i..i + 2]) {
                if let Ok(b) = u8::from_str_radix(s, 16) {
                    bytes.push(b);
                }
            }
            i += 2;
        }
        Self::Fixed { bytes, pos: 0 }
    }

    fn next_byte(&mut self) -> Option<u8> {
        match self {
            Self::Fixed { bytes, pos } => {
                if *pos < bytes.len() {
                    let b = bytes[*pos];
                    *pos += 1;
                    Some(b)
                } else {
                    None
                }
            }
            Self::Preview { next } => {
                let b = *next;
                *next = next.wrapping_add(1);
                Some(b)
            }
            Self::Crypto => {
                let mut buf = [0u8; 1];
                getrandom::fill(&mut buf).ok()?;
                Some(buf[0])
            }
        }
    }

    /// FN-021 single-byte rejection sampling for lists with N <= 256.
    fn draw_index_u8(&mut self, n: usize) -> Option<usize> {
        let limit = 256 - (256 % n);
        loop {
            let b = self.next_byte()? as usize;
            if b < limit {
                return Some(b % n);
            }
        }
    }

    /// FN-021 general rejection sampling (1 byte for N <= 256, k bytes big-endian for N > 256).
    fn draw_index_wide(&mut self, n: usize) -> Option<usize> {
        if n <= 256 {
            return self.draw_index_u8(n);
        }
        let mut k: u32 = 1;
        let mut r: u128 = 256;
        while r < n as u128 {
            k += 1;
            r *= 256;
        }
        let n128 = n as u128;
        let limit = r - (r % n128);
        loop {
            let mut v: u128 = 0;
            for _ in 0..k {
                let b = self.next_byte()? as u128;
                v = (v << 8) | b;
            }
            if v < limit {
                return Some((v % n128) as usize);
            }
        }
    }
}

#[derive(Debug)]
enum ParsedPart {
    Literal(String),
    Token {
        name: &'static str,
        arg: Option<String>,
        offset: usize,
    },
}

fn accepts_arg(token: &str) -> bool {
    matches!(
        token,
        "%i" | "%ia" | "%iA" | "%ix" | "%iX" | "%rn" | "%ra" | "%rna" | "%rx" | "%rX" | "%remoji" | "%rf"
    )
}

fn is_counter_token(token: &str) -> bool {
    matches!(token, "%i" | "%ia" | "%iA" | "%ix" | "%iX")
}

fn parse_pattern(pattern: &str) -> Result<Vec<ParsedPart>, ExpansionError> {
    let mut parts = Vec::new();
    let mut literal = String::new();
    let chars: Vec<(usize, char)> = pattern.char_indices().collect();
    let mut idx = 0usize; // index into chars (which is also the scalar-value offset!)

    while idx < chars.len() {
        let (byte_pos, ch) = chars[idx];
        if ch == '%' {
            let rest = &pattern[byte_pos..];
            if let Some(&tok) = TOKENS.iter().find(|&&t| rest.starts_with(t)) {
                if !literal.is_empty() {
                    parts.push(ParsedPart::Literal(std::mem::take(&mut literal)));
                }
                let tok_offset = idx;
                let tok_chars = tok.chars().count();
                idx += tok_chars;

                let mut arg = None;
                if accepts_arg(tok) && idx < chars.len() && chars[idx].1 == '{' {
                    idx += 1; // skip '{'
                    let start_arg = idx;
                    while idx < chars.len() && chars[idx].1 != '}' {
                        idx += 1;
                    }
                    if idx >= chars.len() {
                        return Err(ExpansionError {
                            code: "unterminated-argument".to_owned(),
                            token: Some(tok.to_owned()),
                            offset: tok_offset,
                        });
                    }
                    let arg_str: String = chars[start_arg..idx].iter().map(|(_, c)| *c).collect();
                    idx += 1; // skip '}'
                    arg = Some(arg_str);
                }

                parts.push(ParsedPart::Token {
                    name: tok,
                    arg,
                    offset: tok_offset,
                });
                continue;
            }
        }
        literal.push(ch);
        idx += 1;
    }

    if !literal.is_empty() {
        parts.push(ParsedPart::Literal(literal));
    }
    Ok(parts)
}

fn parse_width_or_repeat(tok: &str, arg: &str, offset: usize) -> Result<usize, ExpansionError> {
    if arg.is_empty() || !arg.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ExpansionError {
            code: "invalid-argument".to_owned(),
            token: Some(tok.to_owned()),
            offset,
        });
    }
    match arg.parse::<usize>() {
        Ok(n) if (1..=256).contains(&n) => Ok(n),
        _ => Err(ExpansionError {
            code: "invalid-argument".to_owned(),
            token: Some(tok.to_owned()),
            offset,
        }),
    }
}

fn format_base36(mut n: u64, upper: bool) -> String {
    if n == 0 {
        return "0".to_owned();
    }
    let digits = if upper {
        b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    } else {
        b"0123456789abcdefghijklmnopqrstuvwxyz"
    };
    let mut buf = Vec::new();
    while n > 0 {
        buf.push(digits[(n % 36) as usize] as char);
        n /= 36;
    }
    buf.into_iter().rev().collect()
}

fn pad_left(s: String, min_width: Option<usize>) -> String {
    match min_width {
        Some(w) if s.len() < w => format!("{}{s}", "0".repeat(w - s.len())),
        _ => s,
    }
}

fn percent_encode_rfc3986(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        if unreserved {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn is_illegal_filename_char(ch: char) -> bool {
    let cp = ch as u32;
    cp <= 0x1F || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

/// FN-011 character replacement and collapsing of consecutive replacements to one `_`.
fn sanitize_component_chars(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_replaced = false;
    for ch in s.chars() {
        if is_illegal_filename_char(ch) {
            if !prev_replaced {
                out.push('_');
                prev_replaced = true;
            }
        } else {
            out.push(ch);
            prev_replaced = false;
        }
    }
    out
}

fn is_windows_reserved(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    )
}

fn trim_trailing_spaces_and_dots(s: &str) -> &str {
    s.trim_end_matches(|c: char| c == ' ' || c == '.')
}

/// FN-023 finalization for a single filename component.
fn finalize_filename_component(
    expanded: &str,
    extension: Option<&str>,
    max_length: Option<usize>,
) -> Result<String, ExpansionError> {
    let mut base = sanitize_component_chars(expanded);
    base = trim_trailing_spaces_and_dots(&base).to_owned();
    if base.is_empty() || base == "." || base == ".." {
        base = "_".to_owned();
    }

    let ext_suffix = match extension {
        Some(ext) if !ext.is_empty() => {
            let clean_ext = sanitize_component_chars(ext);
            format!(".{clean_ext}")
        }
        _ => String::new(),
    };

    if let Some(max_len) = max_length {
        let ext_len = ext_suffix.chars().count();
        if ext_len >= max_len {
            return Err(ExpansionError {
                code: "name-too-long".to_owned(),
                token: None,
                offset: 0,
            });
        }
        let max_base = max_len - ext_len;
        if base.chars().count() > max_base {
            base = base.chars().take(max_base).collect();
        }
        if ext_suffix.is_empty() {
            base = trim_trailing_spaces_and_dots(&base).to_owned();
            if base.is_empty() || base == "." || base == ".." {
                base = "_".to_owned();
            }
        }
    }

    let mut full = format!("{base}{ext_suffix}");
    let before_first_dot = full.split('.').next().unwrap_or("");
    if is_windows_reserved(before_first_dot) {
        let mut prefixed_base = format!("_{base}");
        if let Some(max_len) = max_length {
            let ext_len = ext_suffix.chars().count();
            let max_base = max_len - ext_len;
            if prefixed_base.chars().count() > max_base {
                prefixed_base = prefixed_base.chars().take(max_base).collect();
            }
        }
        full = format!("{prefixed_base}{ext_suffix}");
    }

    Ok(full)
}

fn format_metadata_value(raw: &str, replace_spaces: bool, mode: ParseMode) -> String {
    let trimmed = raw.trim();
    let spaced = if replace_spaces {
        trimmed.replace(' ', "_")
    } else {
        trimmed.to_owned()
    };
    match mode {
        ParseMode::Filename | ParseMode::Path => sanitize_component_chars(&spaced),
        ParseMode::Url => percent_encode_rfc3986(&spaced),
        ParseMode::Text => spaced,
    }
}

fn expand_internal(input: &ExpandInput, preview: bool) -> Result<(String, i64), ExpansionError> {
    let initial_counter = input.context.counter;

    // Blank pattern check (Preconditions)
    if input.pattern.trim().is_empty() {
        let value = match input.mode {
            ParseMode::Filename | ParseMode::Path => {
                finalize_filename_component("", input.extension.as_deref(), input.max_length)?
            }
            ParseMode::Text | ParseMode::Url => String::new(),
        };
        return Ok((value, initial_counter));
    }

    // Path mode structural checks before expansion (FN-024)
    if input.mode == ParseMode::Path {
        if input.pattern.starts_with('/') || input.pattern.starts_with('\\') {
            return Err(ExpansionError {
                code: "path-not-relative".to_owned(),
                token: None,
                offset: 0,
            });
        }
        let bytes = input.pattern.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Err(ExpansionError {
                code: "path-not-relative".to_owned(),
                token: None,
                offset: 0,
            });
        }
    }

    let parts = parse_pattern(&input.pattern)?;

    // Validate all token arguments upfront before advancing counter (FN-016, FN-019)
    let mut has_pm = false;
    let mut first_counter_offset: Option<(usize, &'static str)> = None;
    for part in &parts {
        if let ParsedPart::Token { name, arg, offset } = part {
            if *name == "%pm" {
                has_pm = true;
            }
            if is_counter_token(name) && first_counter_offset.is_none() {
                first_counter_offset = Some((*offset, *name));
            }
            if let Some(a) = arg {
                if *name != "%rf" {
                    parse_width_or_repeat(name, a, *offset)?;
                }
            }
        }
    }

    // Advance counter once if any counter token is present (FN-007, FN-025)
    let next_counter = if let Some((offset, tok)) = first_counter_offset {
        initial_counter.checked_add(1).ok_or_else(|| ExpansionError {
            code: "counter-overflow".to_owned(),
            token: Some(tok.to_owned()),
            offset,
        })?
    } else {
        initial_counter
    };

    let clock = parse_wall_clock(&input.context.local_time);
    let mut rng = if preview {
        RandomSource::Preview { next: 0 }
    } else if let Some(ref hex) = input.context.random_bytes {
        RandomSource::from_hex(hex)
    } else {
        RandomSource::Crypto
    };

    // For path mode, track component splits on literal `/` or `\` while keeping metadata separators sanitized.
    if input.mode == ParseMode::Path {
        let mut components: Vec<(String, usize)> = vec![(String::new(), 0)];
        let mut scalar_cursor = 0usize;

        for part in &parts {
            match part {
                ParsedPart::Literal(lit) => {
                    for ch in lit.chars() {
                        if ch == '/' || ch == '\\' {
                            components.push((String::new(), scalar_cursor + 1));
                        } else {
                            components.last_mut().unwrap().0.push(ch);
                        }
                        scalar_cursor += 1;
                    }
                }
                ParsedPart::Token { name, arg, offset } => {
                    let expanded = expand_token(
                        name,
                        arg.as_deref(),
                        *offset,
                        &input.context,
                        &clock,
                        has_pm,
                        next_counter,
                        ParseMode::Path,
                        &mut rng,
                    )?;
                    components.last_mut().unwrap().0.push_str(&expanded);
                    scalar_cursor = *offset + name.chars().count()
                        + arg.as_ref().map(|a| a.chars().count() + 2).unwrap_or(0);
                }
            }
        }

        let last_idx = components.len() - 1;
        let mut final_components = Vec::with_capacity(components.len());
        for (i, (comp, comp_offset)) in components.into_iter().enumerate() {
            if comp == ".." {
                return Err(ExpansionError {
                    code: "path-traversal".to_owned(),
                    token: None,
                    offset: comp_offset,
                });
            }
            let finalized = if i == last_idx {
                finalize_filename_component(&comp, input.extension.as_deref(), input.max_length)?
            } else {
                finalize_filename_component(&comp, None, None)?
            };
            final_components.push(finalized);
        }
        return Ok((final_components.join("/"), next_counter));
    }

    let mut expanded = String::new();
    for part in &parts {
        match part {
            ParsedPart::Literal(lit) => expanded.push_str(lit),
            ParsedPart::Token { name, arg, offset } => {
                let piece = expand_token(
                    name,
                    arg.as_deref(),
                    *offset,
                    &input.context,
                    &clock,
                    has_pm,
                    next_counter,
                    input.mode,
                    &mut rng,
                )?;
                expanded.push_str(&piece);
            }
        }
    }

    let final_value = match input.mode {
        ParseMode::Filename => {
            finalize_filename_component(&expanded, input.extension.as_deref(), input.max_length)?
        }
        ParseMode::Text | ParseMode::Url => expanded,
        ParseMode::Path => unreachable!(),
    };

    Ok((final_value, next_counter))
}

#[allow(clippy::too_many_arguments)]
fn expand_token(
    name: &str,
    arg: Option<&str>,
    offset: usize,
    ctx: &ExpansionContext,
    clock: &WallClock,
    has_pm: bool,
    counter_val: i64,
    mode: ParseMode,
    rng: &mut RandomSource,
) -> Result<String, ExpansionError> {
    let exhausted = || ExpansionError {
        code: "random-source-exhausted".to_owned(),
        token: Some(name.to_owned()),
        offset,
    };

    let res = match name {
        "%%" => "%".to_owned(),
        "%y" => format!("{:04}", clock.year),
        "%yy" => format!("{:02}", clock.year.rem_euclid(100)),
        "%mo" => format!("{:02}", clock.month),
        "%mon" | "%mon2" => MONTHS_EN[(clock.month - 1) as usize].to_owned(),
        "%d" => format!("{:02}", clock.day),
        "%h" => {
            let h = if has_pm {
                match clock.hour % 12 {
                    0 => 12,
                    v => v,
                }
            } else {
                clock.hour
            };
            format!("{h:02}")
        }
        "%mi" => format!("{:02}", clock.minute),
        "%s" => format!("{:02}", clock.second),
        "%ms" => format!("{:03}", clock.millis),
        "%pm" => if clock.hour < 12 { "AM" } else { "PM" }.to_owned(),
        "%wy" => format!("{:02}", clock.iso_week),
        "%w" | "%w2" => WEEKDAYS_EN[clock.weekday_idx].to_owned(),
        "%unix" => ctx.unix_time.to_string(),
        "%width" => ctx.width.map(|w| w.to_string()).unwrap_or_default(),
        "%height" => ctx.height.map(|h| h.to_string()).unwrap_or_default(),
        "%t" => ctx
            .window_title
            .as_deref()
            .map(|s| format_metadata_value(s, true, mode))
            .unwrap_or_default(),
        "%pn" => ctx
            .process_name
            .as_deref()
            .map(|s| format_metadata_value(s, true, mode))
            .unwrap_or_default(),
        "%un" => ctx
            .user_name
            .as_deref()
            .map(|s| format_metadata_value(s, false, mode))
            .unwrap_or_default(),
        "%uln" => ctx
            .login_domain
            .as_deref()
            .map(|s| format_metadata_value(s, false, mode))
            .unwrap_or_default(),
        "%cn" => ctx
            .computer_name
            .as_deref()
            .map(|s| format_metadata_value(s, false, mode))
            .unwrap_or_default(),
        "%i" | "%ia" | "%iA" | "%ix" | "%iX" => {
            let width = match arg {
                Some(a) => Some(parse_width_or_repeat(name, a, offset)?),
                None => None,
            };
            let v = counter_val as u64;
            let raw = match name {
                "%i" => v.to_string(),
                "%ia" => format_base36(v, false),
                "%iA" => format_base36(v, true),
                "%ix" => format!("{v:x}"),
                "%iX" => format!("{v:X}"),
                _ => unreachable!(),
            };
            pad_left(raw, width)
        }
        "%rn" | "%ra" | "%rna" | "%rx" | "%rX" => {
            let count = match arg {
                Some(a) => parse_width_or_repeat(name, a, offset)?,
                None => 1,
            };
            let alphabet: &[u8] = match name {
                "%rn" => b"0123456789",
                "%ra" => b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz",
                "%rna" => b"23456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz",
                "%rx" => b"0123456789abcdef",
                "%rX" => b"0123456789ABCDEF",
                _ => unreachable!(),
            };
            let mut out = String::with_capacity(count);
            for _ in 0..count {
                let idx = rng.draw_index_u8(alphabet.len()).ok_or_else(exhausted)?;
                out.push(alphabet[idx] as char);
            }
            out
        }
        "%remoji" => {
            let count = match arg {
                Some(a) => parse_width_or_repeat(name, a, offset)?,
                None => 1,
            };
            let mut out = String::new();
            for _ in 0..count {
                let idx = rng.draw_index_u8(64).ok_or_else(exhausted)? as u32;
                let ch = char::from_u32(0x1F600 + idx).unwrap();
                out.push(ch);
            }
            out
        }
        "%radjective" => {
            let idx = rng.draw_index_u8(ADJECTIVES.len()).ok_or_else(exhausted)?;
            ADJECTIVES[idx].to_owned()
        }
        "%ranimal" => {
            let idx = rng.draw_index_u8(ANIMALS.len()).ok_or_else(exhausted)?;
            ANIMALS[idx].to_owned()
        }
        "%guid" | "%GUID" => {
            let mut b = [0u8; 16];
            for slot in &mut b {
                *slot = rng.next_byte().ok_or_else(exhausted)?;
            }
            b[6] = (b[6] & 0x0F) | 0x40;
            b[8] = (b[8] & 0x3F) | 0x80;
            let upper = name == "%GUID";
            let fmt_slice = |s: &[u8]| -> String {
                s.iter()
                    .map(|byte| {
                        if upper {
                            format!("{byte:02X}")
                        } else {
                            format!("{byte:02x}")
                        }
                    })
                    .collect()
            };
            format!(
                "{}-{}-{}-{}-{}",
                fmt_slice(&b[0..4]),
                fmt_slice(&b[4..6]),
                fmt_slice(&b[6..8]),
                fmt_slice(&b[8..10]),
                fmt_slice(&b[10..16]),
            )
        }
        "%rf" => {
            let path = arg.ok_or_else(|| ExpansionError {
                code: "invalid-argument".to_owned(),
                token: Some(name.to_owned()),
                offset,
            })?;
            let entry = ctx.random_files.get(path).ok_or_else(|| ExpansionError {
                code: "file-unavailable".to_owned(),
                token: Some(name.to_owned()),
                offset,
            })?;
            if entry.permission != "granted" {
                return Err(ExpansionError {
                    code: "file-permission-denied".to_owned(),
                    token: Some(name.to_owned()),
                    offset,
                });
            }
            let content = entry.content.as_deref().unwrap_or("");
            let lines: Vec<&str> = content
                .split('\n')
                .map(|l| l.trim_end_matches('\r').trim())
                .filter(|l| !l.is_empty())
                .collect();
            if lines.is_empty() {
                return Err(ExpansionError {
                    code: "file-unavailable".to_owned(),
                    token: Some(name.to_owned()),
                    offset,
                });
            }
            let idx = rng.draw_index_wide(lines.len()).ok_or_else(exhausted)?;
            format_metadata_value(lines[idx], false, mode)
        }
        _ => name.to_owned(),
    };

    Ok(res)
}

/// Executes `FILENAME-GENERATION-001` `expand`.
pub fn expand(input: &ExpandInput) -> ExpandOutput {
    match expand_internal(input, false) {
        Ok((value, next_counter)) => ExpandOutput::Ok { value, next_counter },
        Err(error) => ExpandOutput::Err {
            error,
            next_counter: input.context.counter,
        },
    }
}

/// Executes `FILENAME-GENERATION-001` `preview` (non-committing counter, deterministic random bytes).
pub fn preview(input: &ExpandInput) -> PreviewOutput {
    let committed = input.context.counter;
    match expand_internal(input, true) {
        Ok((value, next_counter)) => PreviewOutput::Ok {
            value,
            next_counter,
            committed_counter: committed,
        },
        Err(error) => PreviewOutput::Err {
            error,
            next_counter: committed,
            committed_counter: committed,
        },
    }
}
