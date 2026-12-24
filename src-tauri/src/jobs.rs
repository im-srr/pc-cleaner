use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

pub struct JobManager {
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl JobManager {
    pub fn new() -> Self {
        Self {
            jobs: Mutex::new(HashMap::new()),
        }
    }

    pub fn register(&self, id: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.jobs.lock() {
            map.insert(id.to_string(), flag.clone());
        }
        flag
    }

    pub fn cancel(&self, id: &str) -> bool {
        if let Ok(map) = self.jobs.lock() {
            if let Some(flag) = map.get(id) {
                flag.store(true, Ordering::Relaxed);
                return true;
            }
        }
        false
    }

    pub fn finish(&self, id: &str) {
        if let Ok(mut map) = self.jobs.lock() {
            map.remove(id);
        }
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub job_id: String,
    pub phase: String,
    pub current: u64,
    pub total: Option<u64>,
    pub bytes: Option<u64>,
    pub message: Option<String>,
}

#[derive(Clone)]
pub struct Progress {
    app: AppHandle,
    job_id: String,
    cancel: Arc<AtomicBool>,
    last_emit: Arc<Mutex<Instant>>,
}

impl Progress {
    pub fn new(app: AppHandle, job_id: String, cancel: Arc<AtomicBool>) -> Self {
        Self {
            app,
            job_id,
            cancel,
            last_emit: Arc::new(Mutex::new(Instant::now() - Duration::from_secs(1))),
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn emit(
        &self,
        phase: &str,
        current: u64,
        total: Option<u64>,
        bytes: Option<u64>,
        message: Option<&str>,
    ) {
        let mut last = match self.last_emit.lock() {
            Ok(l) => l,
            Err(_) => return,
        };
        let now = Instant::now();
        if now.duration_since(*last) < Duration::from_millis(80) {
            return;
        }
        *last = now;
        drop(last);
        let payload = ProgressEvent {
            job_id: self.job_id.clone(),
            phase: phase.to_string(),
            current,
            total,
            bytes,
            message: message.map(|s| s.to_string()),
        };
        let _ = self.app.emit("job://progress", payload);
    }

    pub fn phase(&self, phase: &str) {
        self.emit(phase, 0, None, None, None);
    }
}
