use crate::models::{CoverSyncProgressPayload, Game, GameCoverUpdatedPayload, PlaytimeTickPayload};
use crate::updater::UpdateInfo;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

#[derive(Debug, Clone)]
pub enum AppEvent {
    PlaytimeTick(PlaytimeTickPayload),
    CoverUpdated(GameCoverUpdatedPayload),
    CoverSyncProgress(CoverSyncProgressPayload),
    GamesScanned {
        games: Vec<Game>,
        scanned_at: String,
    },
    UpdateAvailable(UpdateInfo),
    TrayRequestScan,
    TrayRestoreWindow,
}

#[derive(Clone, Default)]
pub struct EventBus {
    queue: Arc<Mutex<VecDeque<AppEvent>>>,
    notify: Arc<Notify>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            queue: Arc::new(Mutex::new(VecDeque::new())),
            notify: Arc::new(Notify::new()),
        }
    }

    pub fn emit(&self, ev: AppEvent) {
        if let Ok(mut q) = self.queue.lock() {
            if q.len() > 256 {
                q.pop_front();
            }
            q.push_back(ev);
        }
        self.notify.notify_one();
    }

    pub fn drain(&self) -> Vec<AppEvent> {
        if let Ok(mut q) = self.queue.lock() {
            q.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    /// Event-driven wait: sleeps with 0% CPU until at least one event is enqueued.
    pub async fn wait_and_drain(&self) -> Vec<AppEvent> {
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                if let Ok(mut q) = self.queue.lock() {
                    if !q.is_empty() {
                        return q.drain(..).collect();
                    }
                }
            }
            notified.await;
        }
    }
}
