use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use ort::session::Session;

pub struct CachedSession {
    pub model_id: String,
    pub session: Session,
}

pub struct AppState {
    pub cached_session: Arc<Mutex<Option<CachedSession>>>,
    pub batch_cancel_flag: Arc<AtomicBool>,
    pub downloading_models: Mutex<HashSet<String>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            cached_session: Arc::new(Mutex::new(None)),
            batch_cancel_flag: Arc::new(AtomicBool::new(false)),
            downloading_models: Mutex::new(HashSet::new()),
        }
    }
}

impl AppState {
    pub fn invalidate_session(&self, model_id: &str) {
        if let Ok(mut guard) = self.cached_session.lock() {
            if let Some(cached) = guard.as_ref() {
                if cached.model_id == model_id {
                    *guard = None;
                }
            }
        }
    }
}
