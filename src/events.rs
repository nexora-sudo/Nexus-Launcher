use crate::models::{CoverSyncProgressPayload, GameCoverUpdatedPayload, PlaytimeTickPayload};
use crate::updater::UpdateInfo;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub enum AppEvent {
    PlaytimeTick(PlaytimeTickPayload),
    CoverUpdated(GameCoverUpdatedPayload),
    CoverSyncProgress(CoverSyncProgressPayload),
    UpdateAvailable(UpdateInfo),
    TrayRequestScan,
}

#[derive(Clone, Default)]
pub struct EventBus {
    queue: Arc<Mutex<VecDeque<AppEvent>>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            queue: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    pub fn emit(&self, ev: AppEvent) {
        if let Ok(mut q) = self.queue.lock() {
            if q.len() > 256 {
                q.pop_front();
            }
            q.push_back(ev);
        }
    }

    pub fn drain(&self) -> Vec<AppEvent> {
        if let Ok(mut q) = self.queue.lock() {
            q.drain(..).collect()
        } else {
            Vec::new()
        }
    }
}
