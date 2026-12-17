//! Bounded LRU thumbnail cache and off-thread image decoder for XerahS's virtualized History view.
//!
//! Keeps large (1,000+ screenshot) histories smooth and low-memory by:
//! - Decoding thumbnails (`<= 320x200`) on a background worker thread (never blocking the UI thread)
//! - Bounding memory to `MAX_ENTRIES` (160) / `MAX_BYTES` (32 MiB) with true LRU eviction
//! - Notifying the UI via a reactive revision counter drained on the root UI loop.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use nsh_core::element::ImageSrc;

const MAX_ENTRIES: usize = 160;
const MAX_BYTES: usize = 32 * 1024 * 1024;
const THUMB_MAX_W: u32 = 320;
const THUMB_MAX_H: u32 = 200;

#[derive(Clone)]
struct CachedThumb {
    width: u32,
    height: u32,
    pixels: Arc<[u8]>,
}

impl CachedThumb {
    fn byte_len(&self) -> usize {
        self.pixels.len()
    }

    fn to_image_src(&self) -> ImageSrc {
        ImageSrc::rgba(self.width, self.height, self.pixels.clone())
    }
}

struct LruCache {
    max_entries: usize,
    max_bytes: usize,
    total_bytes: usize,
    order: VecDeque<String>,
    map: HashMap<String, CachedThumb>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
}

impl LruCache {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(4096),
            total_bytes: 0,
            order: VecDeque::new(),
            map: HashMap::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
        }
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            if let Some(k) = self.order.remove(pos) {
                self.order.push_back(k);
            }
        }
    }

    fn get(&mut self, key: &str) -> Option<CachedThumb> {
        let hit = self.map.get(key)?.clone();
        self.touch(key);
        Some(hit)
    }

    fn begin_decode(&mut self, key: &str) -> bool {
        if self.map.contains_key(key)
            || self.failed.contains(key)
            || self.in_flight.contains(key)
        {
            return false;
        }
        self.in_flight.insert(key.to_owned());
        true
    }

    fn insert(&mut self, key: String, thumb: CachedThumb) {
        self.in_flight.remove(&key);
        self.failed.remove(&key);
        if let Some(prev) = self.map.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(prev.byte_len());
            self.order.retain(|k| k != &key);
        }
        self.total_bytes += thumb.byte_len();
        self.order.push_back(key.clone());
        self.map.insert(key, thumb);
        while (self.map.len() > self.max_entries || self.total_bytes > self.max_bytes)
            && let Some(oldest) = self.order.pop_front()
        {
            if let Some(evicted) = self.map.remove(&oldest) {
                self.total_bytes = self.total_bytes.saturating_sub(evicted.byte_len());
            }
        }
    }

    fn mark_failed(&mut self, key: &str) {
        self.in_flight.remove(key);
        self.failed.insert(key.to_owned());
    }
}

struct DecodeQueue {
    pending: Mutex<VecDeque<(String, PathBuf)>>,
    cv: Condvar,
}

struct ThumbService {
    cache: Mutex<LruCache>,
    queue: Arc<DecodeQueue>,
    dirty: Arc<AtomicBool>,
}

impl ThumbService {
    fn global() -> &'static Self {
        static SVC: OnceLock<ThumbService> = OnceLock::new();
        SVC.get_or_init(|| {
            let queue = Arc::new(DecodeQueue {
                pending: Mutex::new(VecDeque::new()),
                cv: Condvar::new(),
            });
            let dirty = Arc::new(AtomicBool::new(false));
            let svc = ThumbService {
                cache: Mutex::new(LruCache::new(MAX_ENTRIES, MAX_BYTES)),
                queue: queue.clone(),
                dirty: dirty.clone(),
            };
            // Spawn 2 lightweight background decoder threads.
            for idx in 0..2 {
                let q = queue.clone();
                let d = dirty.clone();
                let _ = std::thread::Builder::new()
                    .name(format!("xerahs-thumb-{idx}"))
                    .spawn(move || worker_loop(q, d));
            }
            svc
        })
    }
}

fn worker_loop(queue: Arc<DecodeQueue>, dirty: Arc<AtomicBool>) {
    loop {
        let job = {
            let mut guard = queue.pending.lock().unwrap();
            while guard.is_empty() {
                guard = queue.cv.wait(guard).unwrap();
            }
            guard.pop_front()
        };
        let Some((key, path)) = job else {
            continue;
        };
        let decoded = image::open(&path).ok().map(|img| {
            let thumb = img.thumbnail(THUMB_MAX_W, THUMB_MAX_H).to_rgba8();
            let (width, height) = thumb.dimensions();
            CachedThumb {
                width,
                height,
                pixels: Arc::from(thumb.into_raw()),
            }
        });
        let svc = ThumbService::global();
        if let Ok(mut cache) = svc.cache.lock() {
            match decoded {
                Some(thumb) => cache.insert(key, thumb),
                None => cache.mark_failed(&key),
            }
        }
        dirty.store(true, Ordering::Release);
    }
}

/// Returns a cached thumbnail immediately if available; otherwise queues an off-thread decode
/// and returns `None` (the UI will re-render once `take_dirty()` triggers a revision bump).
pub fn get_or_request(raw_key: &str, resolved_path: PathBuf) -> Option<ImageSrc> {
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        return None;
    }
    let svc = ThumbService::global();
    let should_queue = {
        let mut cache = svc.cache.lock().ok()?;
        if let Some(hit) = cache.get(raw_key) {
            return Some(hit.to_image_src());
        }
        cache.begin_decode(raw_key)
    };
    if should_queue {
        if let Ok(mut pending) = svc.queue.pending.lock() {
            // LIFO-capped queue so rapidly scrolled-past items don't starve visible ones.
            if pending.len() >= 120 {
                pending.pop_front();
            }
            pending.push_back((raw_key.to_owned(), resolved_path));
            svc.queue.cv.notify_one();
        }
    }
    None
}

/// Returns `true` if at least one background thumbnail finished decoding since the last drain.
pub fn take_dirty() -> bool {
    ThumbService::global().dirty.swap(false, Ordering::AcqRel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lru_evicts_oldest_entries_over_budget() {
        let mut cache = LruCache::new(2, 1024 * 1024);
        let mk = |v: u8| CachedThumb {
            width: 2,
            height: 2,
            pixels: Arc::from(vec![v; 16]),
        };
        cache.insert("a".into(), mk(1));
        cache.insert("b".into(), mk(2));
        // Touch "a" so "b" becomes least-recently-used.
        assert!(cache.get("a").is_some());
        cache.insert("c".into(), mk(3));
        assert!(cache.get("a").is_some());
        assert!(cache.get("c").is_some());
        assert!(cache.get("b").is_none());
    }
}
