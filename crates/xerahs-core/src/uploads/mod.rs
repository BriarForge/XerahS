//! Upload destinations, bounded history store, and secret-free credential references.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// img.fish uploader settings (ShareX / ShareX-Lite compatible).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImgFishConfig {
    #[serde(rename = "APIKey", alias = "api_key", default)]
    pub api_key: String,
    #[serde(rename = "FileIDLength", alias = "file_id_length", default = "default_imgfish_len")]
    pub file_id_length: i32,
}

fn default_imgfish_len() -> i32 {
    8
}

impl Default for ImgFishConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            file_id_length: 8,
        }
    }
}

impl std::fmt::Debug for ImgFishConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImgFishConfig")
            .field("api_key", if self.api_key.is_empty() { &"" } else { &"<REDACTED>" })
            .field("file_id_length", &self.file_id_length)
            .finish()
    }
}

/// Amazon S3 (and S3-compatible) uploader settings (ShareX / ShareX-Lite compatible).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmazonS3Config {
    #[serde(rename = "AccessKeyID", alias = "access_key_id", default)]
    pub access_key_id: String,
    #[serde(rename = "SecretAccessKey", alias = "secret_access_key", default)]
    pub secret_access_key: String,
    #[serde(rename = "Endpoint", alias = "endpoint", default)]
    pub endpoint: String,
    #[serde(rename = "Region", alias = "region", default)]
    pub region: String,
    #[serde(rename = "UsePathStyle", alias = "use_path_style", default)]
    pub use_path_style: bool,
    #[serde(rename = "Bucket", alias = "bucket", default)]
    pub bucket: String,
    #[serde(rename = "ObjectPrefix", alias = "object_prefix", default)]
    pub object_prefix: String,
    #[serde(rename = "UseCustomCNAME", alias = "use_custom_cname", default)]
    pub use_custom_cname: bool,
    #[serde(rename = "CustomDomain", alias = "custom_domain", default)]
    pub custom_domain: String,
    #[serde(rename = "StorageClass", alias = "storage_class", default = "default_s3_storage")]
    pub storage_class: String,
    #[serde(rename = "SetPublicACL", alias = "set_public_acl", default)]
    pub set_public_acl: bool,
    #[serde(rename = "SignedPayload", alias = "signed_payload", default = "default_true")]
    pub signed_payload: bool,
    #[serde(rename = "RemoveExtensionImage", alias = "remove_extension_image", default)]
    pub remove_extension_image: bool,
}

fn default_s3_storage() -> String {
    "STANDARD".to_owned()
}
fn default_true() -> bool {
    true
}

impl Default for AmazonS3Config {
    fn default() -> Self {
        Self {
            access_key_id: String::new(),
            secret_access_key: String::new(),
            endpoint: "s3.amazonaws.com".to_owned(),
            region: "us-east-1".to_owned(),
            use_path_style: false,
            bucket: String::new(),
            object_prefix: "ShareX/%y-%mo".to_owned(),
            use_custom_cname: false,
            custom_domain: String::new(),
            storage_class: "STANDARD".to_owned(),
            set_public_acl: false,
            signed_payload: true,
            remove_extension_image: false,
        }
    }
}

impl std::fmt::Debug for AmazonS3Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AmazonS3Config")
            .field("access_key_id", if self.access_key_id.is_empty() { &"" } else { &"<REDACTED>" })
            .field("secret_access_key", if self.secret_access_key.is_empty() { &"" } else { &"<REDACTED>" })
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("object_prefix", &self.object_prefix)
            .field("use_custom_cname", &self.use_custom_cname)
            .field("custom_domain", &self.custom_domain)
            .finish()
    }
}

/// Imported ShareX / ShareX-Lite `UploadersConfig.json` subset.
#[derive(Debug, Clone, Default)]
pub struct ImportedUploadersConfig {
    pub amazon_s3: Option<AmazonS3Config>,
    pub img_fish: Option<ImgFishConfig>,
}

/// Parses ShareX / ShareX-Lite `UploadersConfig.json` for `AmazonS3Settings` and `ImgFishSettings`.
pub fn parse_sharex_uploaders_config(raw: &str) -> Result<ImportedUploadersConfig, String> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid UploadersConfig.json: {e}"))?;
    let amazon_s3 = val
        .get("AmazonS3Settings")
        .and_then(|v| serde_json::from_value::<AmazonS3Config>(v.clone()).ok())
        .filter(|s| !s.bucket.trim().is_empty() || !s.endpoint.trim().is_empty());
    let img_fish = val
        .get("ImgFishSettings")
        .and_then(|v| serde_json::from_value::<ImgFishConfig>(v.clone()).ok());
    Ok(ImportedUploadersConfig {
        amazon_s3,
        img_fish,
    })
}

/// HMAC-SHA256 in pure Rust using `sha2::Sha256`.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        let hashed = Sha256::digest(key);
        k[..32].copy_from_slice(&hashed);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// URI-encodes an S3 path preserving `/` separators per AWS SigV4 spec.
pub fn s3_uri_encode(path: &str) -> String {
    let mut out = String::new();
    for &b in path.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Expands ShareX `%y`, `%mo`, `%d`, `%h`, `%mi`, `%s` tokens in `object_prefix` and joins `filename`.
pub fn build_s3_object_key(cfg: &AmazonS3Config, filename: &str, now: chrono::DateTime<chrono::Local>) -> String {
    let prefix = cfg
        .object_prefix
        .trim_matches('/')
        .replace("%y", &now.format("%Y").to_string())
        .replace("%mo", &now.format("%m").to_string())
        .replace("%d", &now.format("%d").to_string())
        .replace("%h", &now.format("%H").to_string())
        .replace("%mi", &now.format("%M").to_string())
        .replace("%s", &now.format("%S").to_string());
    let final_name = if cfg.remove_extension_image {
        std::path::Path::new(filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(filename)
            .to_owned()
    } else {
        filename.to_owned()
    };
    if prefix.is_empty() {
        final_name
    } else {
        format!("{prefix}/{final_name}")
    }
}

/// Prepared signed AWS S3 `PUT` request (URL, headers, and public URL).
#[derive(Debug, Clone)]
pub struct SignedS3Put {
    pub request_url: String,
    pub public_url: String,
    pub headers: Vec<(String, String)>,
}

/// Resolves endpoint host, region, canonical URI, public URL, and AWS SigV4 headers for `PUT`.
pub fn sign_s3_put_request(
    cfg: &AmazonS3Config,
    object_key: &str,
    content_type: &str,
    payload: &[u8],
    utc_now: chrono::DateTime<chrono::Utc>,
) -> Result<SignedS3Put, String> {
    let bucket = cfg.bucket.trim();
    let raw_ep = cfg.endpoint.trim().trim_end_matches('/');
    if bucket.is_empty() || raw_ep.is_empty() {
        return Err("Amazon S3 requires Bucket and Endpoint".to_owned());
    }
    if cfg.access_key_id.trim().is_empty() || cfg.secret_access_key.trim().is_empty() {
        return Err("Amazon S3 requires AccessKeyID and SecretAccessKey".to_owned());
    }
    let (scheme, ep_host) = if let Some(rest) = raw_ep.strip_prefix("https://") {
        ("https://", rest)
    } else if let Some(rest) = raw_ep.strip_prefix("http://") {
        ("http://", rest)
    } else {
        ("https://", raw_ep)
    };
    let region = if !cfg.region.trim().is_empty() {
        cfg.region.trim().to_owned()
    } else {
        "us-east-1".to_owned()
    };
    let is_path_style = cfg.use_path_style || bucket.contains('.');
    let host = if is_path_style {
        ep_host.to_owned()
    } else {
        format!("{bucket}.{ep_host}")
    };
    let raw_path = if is_path_style {
        format!("/{bucket}/{}", object_key.trim_start_matches('/'))
    } else {
        format!("/{}", object_key.trim_start_matches('/'))
    };
    let canonical_uri = s3_uri_encode(&raw_path);
    let request_url = format!("{scheme}{host}{canonical_uri}");

    let public_url = if cfg.use_custom_cname && !cfg.custom_domain.trim().is_empty() {
        let dom = cfg.custom_domain.trim().trim_end_matches('/');
        let base = if dom.starts_with("http://") || dom.starts_with("https://") {
            dom.to_owned()
        } else {
            format!("https://{dom}")
        };
        format!("{base}/{}", s3_uri_encode(object_key.trim_start_matches('/')))
    } else {
        request_url.clone()
    };

    let amz_date = utc_now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = utc_now.format("%Y%m%d").to_string();
    let payload_hash = if cfg.signed_payload {
        sha256_hex(payload)
    } else {
        "UNSIGNED-PAYLOAD".to_owned()
    };

    let mut signed_map: BTreeMap<String, String> = BTreeMap::new();
    signed_map.insert("content-type".to_owned(), content_type.to_owned());
    signed_map.insert("host".to_owned(), host.clone());
    signed_map.insert("x-amz-content-sha256".to_owned(), payload_hash.clone());
    signed_map.insert("x-amz-date".to_owned(), amz_date.clone());
    if cfg.set_public_acl {
        signed_map.insert("x-amz-acl".to_owned(), "public-read".to_owned());
    }
    let sc = cfg.storage_class.trim();
    if !sc.is_empty() && !sc.eq_ignore_ascii_case("STANDARD") {
        signed_map.insert("x-amz-storage-class".to_owned(), sc.to_owned());
    }

    let mut canonical_headers = String::new();
    let mut signed_headers_list = Vec::new();
    for (k, v) in &signed_map {
        canonical_headers.push_str(k);
        canonical_headers.push(':');
        canonical_headers.push_str(v.trim());
        canonical_headers.push('\n');
        signed_headers_list.push(k.as_str());
    }
    let signed_headers = signed_headers_list.join(";");
    let canonical_request = format!(
        "PUT\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );

    let credential_scope = format!("{date_stamp}/{region}/s3/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );

    let k_date = hmac_sha256(format!("AWS4{}", cfg.secret_access_key.trim()).as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex_lower(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}",
        cfg.access_key_id.trim()
    );

    let mut headers = Vec::new();
    headers.push(("Content-Type".to_owned(), content_type.to_owned()));
    headers.push(("x-amz-date".to_owned(), amz_date));
    headers.push(("x-amz-content-sha256".to_owned(), payload_hash));
    if cfg.set_public_acl {
        headers.push(("x-amz-acl".to_owned(), "public-read".to_owned()));
    }
    if !sc.is_empty() && !sc.eq_ignore_ascii_case("STANDARD") {
        headers.push(("x-amz-storage-class".to_owned(), sc.to_owned()));
    }
    headers.push(("Authorization".to_owned(), authorization));

    Ok(SignedS3Put {
        request_url,
        public_url,
        headers,
    })
}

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

/// Configured upload destination (secrets live in OS keychain / private 0600 store).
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
    #[serde(default)]
    pub amazon_s3: Option<AmazonS3Config>,
    #[serde(default)]
    pub img_fish: Option<ImgFishConfig>,
}

impl UploadDestination {
    pub fn s3_endpoint_summary(cfg: &AmazonS3Config) -> String {
        let base = if cfg.use_custom_cname && !cfg.custom_domain.trim().is_empty() {
            format!("{} → https://{}", cfg.bucket, cfg.custom_domain.trim())
        } else if !cfg.bucket.trim().is_empty() {
            format!("{} ({})", cfg.bucket, cfg.endpoint)
        } else {
            cfg.endpoint.clone()
        };
        let prefix = cfg.object_prefix.trim();
        if prefix.is_empty() {
            base
        } else {
            format!("{base} [{prefix}]")
        }
    }

    pub fn imgfish_endpoint_summary(cfg: &ImgFishConfig) -> String {
        if cfg.api_key.trim().is_empty() {
            format!("https://img.fish/up (len {})", cfg.file_id_length)
        } else {
            format!(
                "https://img.fish/up (API key set, len {})",
                cfg.file_id_length
            )
        }
    }

    pub fn refresh_endpoint_summary(&mut self) {
        if let Some(ref s3) = self.amazon_s3 {
            self.endpoint = Self::s3_endpoint_summary(s3);
        } else if let Some(ref imf) = self.img_fish {
            self.endpoint = Self::imgfish_endpoint_summary(imf);
        } else if let Some(ref sxcu) = self.sxcu {
            self.endpoint = sxcu.request_url.clone();
        }
    }

    /// Creates a new independent Amazon S3 destination instance (built-in, zero DLLs).
    pub fn new_s3_instance(id: String, name: String, object_prefix: String) -> Self {
        let cfg = AmazonS3Config {
            object_prefix,
            ..AmazonS3Config::default()
        };
        let endpoint = Self::s3_endpoint_summary(&cfg);
        Self {
            id,
            name,
            kind: "s3".to_owned(),
            endpoint,
            enabled: true,
            is_default: false,
            sxcu: None,
            amazon_s3: Some(cfg),
            img_fish: None,
        }
    }

    /// Creates a new independent img.fish destination instance (built-in, zero DLLs).
    pub fn new_imgfish_instance(id: String, name: String) -> Self {
        let cfg = ImgFishConfig::default();
        let endpoint = Self::imgfish_endpoint_summary(&cfg);
        Self {
            id,
            name,
            kind: "imgfish".to_owned(),
            endpoint,
            enabled: true,
            is_default: false,
            sxcu: None,
            amazon_s3: None,
            img_fish: Some(cfg),
        }
    }

    /// Duplicates an existing destination instance (cloning credentials/settings) with a new ID,
    /// name, and optional S3 `object_prefix` override (e.g. separate prefixes for images vs text).
    pub fn duplicate_instance(
        &self,
        new_id: String,
        new_name: String,
        object_prefix_override: Option<String>,
    ) -> Self {
        let mut copy = self.clone();
        copy.id = new_id;
        copy.name = new_name;
        copy.is_default = false;
        copy.enabled = true;
        if let (Some(prefix), Some(s3)) = (object_prefix_override, &mut copy.amazon_s3) {
            s3.object_prefix = prefix;
        }
        copy.refresh_endpoint_summary();
        copy
    }

    pub fn defaults() -> Vec<Self> {
        vec![
            Self {
                id: "imgfish".to_owned(),
                name: "img.fish".to_owned(),
                kind: "imgfish".to_owned(),
                endpoint: "https://img.fish/up".to_owned(),
                enabled: true,
                is_default: true,
                sxcu: None,
                amazon_s3: None,
                img_fish: Some(ImgFishConfig::default()),
            },
            Self {
                id: "amazon-s3".to_owned(),
                name: "Amazon S3".to_owned(),
                kind: "s3".to_owned(),
                endpoint: "s3.amazonaws.com".to_owned(),
                enabled: false,
                is_default: false,
                sxcu: None,
                amazon_s3: Some(AmazonS3Config::default()),
                img_fish: None,
            },
            Self {
                id: "local-folder".to_owned(),
                name: "Local Pictures Folder".to_owned(),
                kind: "filesystem".to_owned(),
                endpoint: "~/Pictures/XerahS".to_owned(),
                enabled: true,
                is_default: false,
                sxcu: None,
                amazon_s3: None,
                img_fish: None,
            },
        ]
    }
}

/// Premade, non-overlapping file categories for deterministic upload routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FileCategory {
    Images,
    Videos,
    Audio,
    Text,
    Documents,
    Archives,
    OtherFiles,
}

impl FileCategory {
    pub const ALL: [Self; 7] = [
        Self::Images,
        Self::Videos,
        Self::Audio,
        Self::Text,
        Self::Documents,
        Self::Archives,
        Self::OtherFiles,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Images => "Images",
            Self::Videos => "Videos",
            Self::Audio => "Audio",
            Self::Text => "Text",
            Self::Documents => "Documents",
            Self::Archives => "Archives",
            Self::OtherFiles => "Other Files",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Images => "images",
            Self::Videos => "videos",
            Self::Audio => "audio",
            Self::Text => "text",
            Self::Documents => "documents",
            Self::Archives => "archives",
            Self::OtherFiles => "other",
        }
    }

    pub fn sample_extensions(self) -> &'static str {
        match self {
            Self::Images => "png, jpg, webp, gif, svg, avif",
            Self::Videos => "mp4, mkv, webm, mov, ogv",
            Self::Audio => "mp3, wav, flac, ogg, opus",
            Self::Text => "txt, md, json, yaml, rs, log",
            Self::Documents => "pdf, docx, xlsx, pptx, epub",
            Self::Archives => "zip, 7z, tar.gz, tar.zst, rar",
            Self::OtherFiles => "Everything else",
        }
    }
}

/// Normalizes a user-entered file extension (`".TAR.GZ "` -> `"tar.gz"`).
pub fn normalize_extension(raw: &str) -> String {
    raw.trim().trim_start_matches('.').to_ascii_lowercase()
}

/// Extracts candidate extensions from a filename or path, longest-first
/// (e.g. `"backup.tar.gz"` -> `["tar.gz", "gz"]`).
pub fn extract_extensions_longest_first(filename: &str) -> Vec<String> {
    let base = std::path::Path::new(filename)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(filename)
        .trim();
    let trimmed = base.trim_start_matches('.');
    let mut parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() < 2 {
        return Vec::new();
    }
    parts.remove(0);
    let mut out = Vec::new();
    if parts.len() >= 2 {
        let compound = format!(
            "{}.{}",
            parts[parts.len() - 2].to_ascii_lowercase(),
            parts[parts.len() - 1].to_ascii_lowercase()
        );
        if !compound.starts_with('.') && !compound.ends_with('.') {
            out.push(compound);
        }
    }
    if let Some(last) = parts.last() {
        let single = last.to_ascii_lowercase();
        if !single.is_empty() {
            out.push(single);
        }
    }
    out
}

/// Classifies a filename into its matched extension and non-overlapping [`FileCategory`].
pub fn classify_file(filename: &str) -> (Option<String>, FileCategory) {
    let exts = extract_extensions_longest_first(filename);
    for ext in &exts {
        let cat = match ext.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tiff" | "tif" | "ico" | "svg"
            | "avif" | "heic" | "heif" | "jxl" | "psd" | "raw" | "cr2" | "nef" | "arw" => {
                Some(FileCategory::Images)
            }
            "mp4" | "mkv" | "webm" | "mov" | "avi" | "wmv" | "flv" | "m4v" | "mpg" | "mpeg"
            | "3gp" | "ogv" | "mts" | "m2ts" => Some(FileCategory::Videos),
            "mp3" | "wav" | "flac" | "ogg" | "opus" | "aac" | "m4a" | "wma" | "aiff" | "aif"
            | "mid" | "midi" => Some(FileCategory::Audio),
            "txt" | "md" | "markdown" | "log" | "json" | "jsonc" | "yaml" | "yml" | "toml"
            | "xml" | "csv" | "tsv" | "ini" | "cfg" | "conf" | "env" | "rs" | "py" | "js"
            | "ts" | "tsx" | "jsx" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "go" | "rb"
            | "php" | "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "sql" | "html" | "htm"
            | "css" | "scss" | "less" | "diff" | "patch" => Some(FileCategory::Text),
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
            | "rtf" | "epub" | "pages" | "numbers" | "key" => Some(FileCategory::Documents),
            "tar.gz" | "tar.xz" | "tar.bz2" | "tar.zst" | "zip" | "7z" | "rar" | "tar" | "gz"
            | "bz2" | "xz" | "zst" | "tgz" | "tbz2" | "txz" | "iso" | "dmg" | "deb" | "rpm"
            | "appimage" => Some(FileCategory::Archives),
            _ => None,
        };
        if let Some(c) = cat {
            return (Some(ext.clone()), c);
        }
    }
    (exts.last().cloned(), FileCategory::OtherFiles)
}

/// Direct extension-to-destination override (beats category routes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionRoute {
    pub extension: String,
    pub destination_id: String,
}

/// Result of resolving a filename through [`RoutingTable`].
#[derive(Debug, Clone)]
pub struct RouteResolution<'a> {
    pub destination: &'a UploadDestination,
    pub category: FileCategory,
    pub matched_rule: String,
}

/// Deterministic file routing rules mapping extensions and categories to named destination instances.
///
/// Precedence:
/// 1. Direct extension override (longest matching extension wins, e.g. `tar.gz` before `gz`).
/// 2. Category route (`Images`, `Videos`, `Audio`, `Text`, `Documents`, `Archives`, `OtherFiles`).
/// 3. Default enabled remote destination (or first enabled remote destination).
///
/// Fail-closed safety: if an explicit extension or category rule points to a missing or disabled
/// destination instance, resolution returns `Err` instead of silently uploading to another host.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingTable {
    #[serde(default)]
    pub category_routes: BTreeMap<FileCategory, String>,
    #[serde(default)]
    pub extension_overrides: Vec<ExtensionRoute>,
}

impl RoutingTable {
    pub fn set_category_route(&mut self, cat: FileCategory, dest_id: Option<String>) {
        match dest_id {
            Some(id) if !id.trim().is_empty() => {
                self.category_routes.insert(cat, id);
            }
            _ => {
                self.category_routes.remove(&cat);
            }
        }
    }

    pub fn set_extension_override(
        &mut self,
        raw_ext: &str,
        dest_id: String,
    ) -> Result<String, String> {
        let ext = normalize_extension(raw_ext);
        if ext.is_empty() || ext.contains('/') || ext.contains('\\') || ext.contains(' ') {
            return Err("Enter a valid extension such as md, png, or tar.gz".to_owned());
        }
        if dest_id.trim().is_empty() {
            return Err("Select a target destination instance".to_owned());
        }
        self.extension_overrides.retain(|r| r.extension != ext);
        self.extension_overrides.push(ExtensionRoute {
            extension: ext.clone(),
            destination_id: dest_id,
        });
        self.extension_overrides.sort_by(|a, b| {
            b.extension
                .len()
                .cmp(&a.extension.len())
                .then_with(|| a.extension.cmp(&b.extension))
        });
        Ok(ext)
    }

    pub fn remove_extension_override(&mut self, raw_ext: &str) -> bool {
        let ext = normalize_extension(raw_ext);
        let before = self.extension_overrides.len();
        self.extension_overrides.retain(|r| r.extension != ext);
        self.extension_overrides.len() < before
    }

    pub fn references_destination(&self, dest_id: &str) -> Vec<String> {
        let mut refs = Vec::new();
        for (cat, target) in &self.category_routes {
            if target == dest_id {
                refs.push(format!("Category {}", cat.label()));
            }
        }
        for ov in &self.extension_overrides {
            if ov.destination_id == dest_id {
                refs.push(format!(".{}", ov.extension));
            }
        }
        refs
    }

    pub fn resolve<'a>(
        &self,
        filename: &str,
        destinations: &'a [UploadDestination],
    ) -> Result<RouteResolution<'a>, String> {
        let (_matched_ext, category) = classify_file(filename);
        let candidates = extract_extensions_longest_first(filename);

        // 1. Direct extension override (longest match first)
        for ext in &candidates {
            if let Some(ov) = self.extension_overrides.iter().find(|r| r.extension == *ext) {
                let dest = destinations
                    .iter()
                    .find(|d| d.id == ov.destination_id)
                    .ok_or_else(|| {
                        format!(
                            "Route for .{ext} points to missing destination '{}'",
                            ov.destination_id
                        )
                    })?;
                if !dest.enabled {
                    return Err(format!(
                        "Route for .{ext} points to disabled destination '{}'",
                        dest.name
                    ));
                }
                return Ok(RouteResolution {
                    destination: dest,
                    category,
                    matched_rule: format!("Extension .{ext} → {}", dest.name),
                });
            }
        }

        // 2. Category route
        if let Some(dest_id) = self.category_routes.get(&category) {
            let dest = destinations
                .iter()
                .find(|d| d.id == *dest_id)
                .ok_or_else(|| {
                    format!(
                        "Category {} route points to missing destination '{dest_id}'",
                        category.label()
                    )
                })?;
            if !dest.enabled {
                return Err(format!(
                    "Category {} route points to disabled destination '{}'",
                    category.label(),
                    dest.name
                ));
            }
            return Ok(RouteResolution {
                destination: dest,
                category,
                matched_rule: format!("Category {} → {}", category.label(), dest.name),
            });
        }

        // 3. Default enabled remote destination fallback
        let fallback = destinations
            .iter()
            .find(|d| d.is_default && d.enabled && d.kind != "filesystem")
            .or_else(|| {
                destinations
                    .iter()
                    .find(|d| d.enabled && d.kind != "filesystem")
            })
            .ok_or_else(|| {
                "No remote uploader configured — import or enable img.fish / Amazon S3 in Destinations"
                    .to_owned()
            })?;

        Ok(RouteResolution {
            destination: fallback,
            category,
            matched_rule: format!("Default ({}) → {}", category.label(), fallback.name),
        })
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
    #[serde(default)]
    pub destination: Option<String>,
    pub width: u32,
    pub height: u32,
    pub kind: String,
}

impl HistoryEntry {
    /// Human-readable destination label (e.g. `"Amazon S3"`, `"img.fish"`, or `"Local"`).
    pub fn destination_label(&self) -> String {
        if let Some(ref dest) = self.destination
            && !dest.trim().is_empty()
        {
            return dest.clone();
        }
        if let Some(ref url) = self.url
            && !url.trim().is_empty()
        {
            let lower = url.to_ascii_lowercase();
            if lower.contains("img.fish") {
                return "img.fish".to_owned();
            }
            if lower.contains("amazonaws.com") || lower.contains("://s3.") {
                return "Amazon S3".to_owned();
            }
            if let Some(after_scheme) = url.split("://").nth(1)
                && let Some(host) = after_scheme.split('/').next()
                && !host.is_empty()
            {
                return host.to_owned();
            }
            return "Uploaded".to_owned();
        }
        "Local".to_owned()
    }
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

    #[test]
    fn amazon_s3_sigv4_handles_dotted_bucket_path_style_and_custom_cname() {
        let cfg = AmazonS3Config {
            access_key_id: "AKIAEXAMPLE".to_owned(),
            secret_access_key: "secret-example".to_owned(),
            endpoint: "s3.ap-southeast-2.amazonaws.com".to_owned(),
            region: "ap-southeast-2".to_owned(),
            use_path_style: false,
            bucket: "mike.getsharex.com".to_owned(),
            object_prefix: "ShareX/%y-%mo".to_owned(),
            use_custom_cname: true,
            custom_domain: "mcored.com".to_owned(),
            storage_class: "STANDARD".to_owned(),
            set_public_acl: false,
            signed_payload: true,
            remove_extension_image: false,
        };
        let dt = chrono::DateTime::parse_from_rfc3339("2026-12-17T10:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let signed = sign_s3_put_request(&cfg, "ShareX/2026-12/shot.png", "image/png", b"png", dt).unwrap();
        assert_eq!(
            signed.request_url,
            "https://s3.ap-southeast-2.amazonaws.com/mike.getsharex.com/ShareX/2026-12/shot.png"
        );
        assert_eq!(signed.public_url, "https://mcored.com/ShareX/2026-12/shot.png");
        assert!(signed
            .headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v.starts_with("AWS4-HMAC-SHA256 Credential=AKIAEXAMPLE/20261217/ap-southeast-2/s3/aws4_request")));
    }

    #[test]
    fn multi_instance_s3_and_file_routing_precedence() {
        let mut s3_images = UploadDestination::new_s3_instance(
            "s3-images".to_owned(),
            "S3 Images".to_owned(),
            "ShareX/images/%y-%mo".to_owned(),
        );
        if let Some(ref mut cfg) = s3_images.amazon_s3 {
            cfg.bucket = "mike.getsharex.com".to_owned();
            cfg.access_key_id = "AKIA".to_owned();
            cfg.secret_access_key = "SECRET".to_owned();
            cfg.use_custom_cname = true;
            cfg.custom_domain = "mcored.com".to_owned();
        }
        s3_images.refresh_endpoint_summary();
        s3_images.is_default = true;

        // Duplicate S3 instance for Text with a separate prefix, inheriting credentials/bucket
        let s3_text = s3_images.duplicate_instance(
            "s3-text".to_owned(),
            "S3 Text".to_owned(),
            Some("ShareX/text/%y-%mo".to_owned()),
        );
        assert_eq!(s3_text.amazon_s3.as_ref().unwrap().bucket, "mike.getsharex.com");
        assert_eq!(
            s3_text.amazon_s3.as_ref().unwrap().object_prefix,
            "ShareX/text/%y-%mo"
        );
        assert!(!s3_text.is_default);
        assert!(s3_text.endpoint.contains("[ShareX/text/%y-%mo]"));

        let imgfish = UploadDestination::new_imgfish_instance(
            "imgfish-quick".to_owned(),
            "img.fish Quick".to_owned(),
        );
        let destinations = vec![s3_images, s3_text, imgfish];

        let mut routes = RoutingTable::default();
        routes.set_category_route(FileCategory::Images, Some("s3-images".to_owned()));
        routes.set_category_route(FileCategory::Text, Some("s3-text".to_owned()));
        routes
            .set_extension_override(".GIF", "imgfish-quick".to_owned())
            .unwrap();
        routes
            .set_extension_override("gz", "s3-text".to_owned())
            .unwrap();
        routes
            .set_extension_override("tar.gz", "imgfish-quick".to_owned())
            .unwrap();

        // Images -> S3 Images
        let r_png = routes.resolve("shot.png", &destinations).unwrap();
        assert_eq!(r_png.destination.id, "s3-images");
        assert_eq!(r_png.category, FileCategory::Images);

        // Text -> S3 Text
        let r_md = routes.resolve("notes.md", &destinations).unwrap();
        assert_eq!(r_md.destination.id, "s3-text");
        assert_eq!(r_md.category, FileCategory::Text);

        // Extension override (.gif) beats Images category
        let r_gif = routes.resolve("anim.GIF", &destinations).unwrap();
        assert_eq!(r_gif.destination.id, "imgfish-quick");
        assert!(r_gif.matched_rule.contains("Extension .gif"));

        // Longest compound extension (.tar.gz) beats .gz
        let r_targz = routes.resolve("/tmp/backup.tar.gz", &destinations).unwrap();
        assert_eq!(r_targz.destination.id, "imgfish-quick");
        assert!(r_targz.matched_rule.contains("Extension .tar.gz"));

        // Unrouted category falls back to default (s3-images)
        let r_pdf = routes.resolve("spec.pdf", &destinations).unwrap();
        assert_eq!(r_pdf.destination.id, "s3-images");
        assert_eq!(r_pdf.category, FileCategory::Documents);
    }

    #[test]
    fn routing_fails_closed_on_missing_or_disabled_target() {
        let mut s3_text = UploadDestination::new_s3_instance(
            "s3-text".to_owned(),
            "S3 Text".to_owned(),
            "ShareX/text".to_owned(),
        );
        s3_text.enabled = false;
        let mut fallback =
            UploadDestination::new_imgfish_instance("imgfish".to_owned(), "img.fish".to_owned());
        fallback.is_default = true;
        let destinations = vec![s3_text, fallback];

        let mut routes = RoutingTable::default();
        routes.set_category_route(FileCategory::Text, Some("s3-text".to_owned()));
        routes
            .set_extension_override("log", "deleted-instance".to_owned())
            .unwrap();

        // Disabled target must error, never silently redirect to imgfish
        let err_disabled = routes.resolve("notes.txt", &destinations).unwrap_err();
        assert!(err_disabled.contains("disabled"));

        // Missing target must error, never silently redirect to imgfish
        let err_missing = routes.resolve("app.log", &destinations).unwrap_err();
        assert!(err_missing.contains("missing"));
    }
}
