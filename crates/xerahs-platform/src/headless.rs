//! Deterministic headless platform backend for CI, unit tests, and conformance.

use crate::{
    CaptureBackend, CapturedFrame, ClipboardBackend, CredentialStoreBackend, MonitorInfo,
    PlatformError, SystemShellBackend,
};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

static HEADLESS_SECRETS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

pub struct HeadlessBackend;

impl CaptureBackend for HeadlessBackend {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        Ok(vec![MonitorInfo {
            id: "headless-0".to_owned(),
            name: "Headless Primary".to_owned(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
            primary: true,
        }])
    }

    fn capture_screen(&self) -> Result<CapturedFrame, PlatformError> {
        let w = 640u32;
        let h = 360u32;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                rgba[idx] = ((x * 255) / w) as u8;
                rgba[idx + 1] = ((y * 255) / h) as u8;
                rgba[idx + 2] = 160;
                rgba[idx + 3] = 255;
            }
        }
        Ok(CapturedFrame { width: w, height: h, rgba })
    }

    fn capture_region(&self, _x: i32, _y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError> {
        let w = w.max(1);
        let h = h.max(1);
        Ok(CapturedFrame {
            width: w,
            height: h,
            rgba: vec![255u8; (w * h * 4) as usize],
        })
    }

    fn capture_interactive_region(&self) -> Result<Option<CapturedFrame>, PlatformError> {
        self.capture_region(0, 0, 640, 360).map(Some)
    }

    fn capture_active_window(&self) -> Result<CapturedFrame, PlatformError> {
        self.capture_screen()
    }
}

impl ClipboardBackend for HeadlessBackend {
    fn set_text(&self, _text: &str) -> Result<(), PlatformError> {
        Ok(())
    }
    fn set_image_png(&self, _png_bytes: &[u8]) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl SystemShellBackend for HeadlessBackend {
    fn reveal_in_file_manager(&self, _path: &Path) -> Result<(), PlatformError> {
        Ok(())
    }
    fn notify(&self, _title: &str, _body: &str) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl CredentialStoreBackend for HeadlessBackend {
    fn set_secret(&self, key: &str, secret: &str) -> Result<(), PlatformError> {
        HEADLESS_SECRETS
            .lock()
            .unwrap()
            .insert(key.to_owned(), secret.to_owned());
        Ok(())
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, PlatformError> {
        Ok(HEADLESS_SECRETS.lock().unwrap().get(key).cloned())
    }

    fn delete_secret(&self, key: &str) -> Result<(), PlatformError> {
        HEADLESS_SECRETS.lock().unwrap().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_credential_store_round_trips() {
        let store = HeadlessBackend;
        store.set_secret("imgur-token", "secret-123").unwrap();
        assert_eq!(store.get_secret("imgur-token").unwrap().as_deref(), Some("secret-123"));
        store.delete_secret("imgur-token").unwrap();
        assert_eq!(store.get_secret("imgur-token").unwrap(), None);
    }
}
