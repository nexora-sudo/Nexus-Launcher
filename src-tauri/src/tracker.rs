use crate::models::{ActiveGameProgress, AppData, Game, PlaytimeTickPayload};
use crate::storage::save_data;
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::{AppHandle, Emitter};

/// Generic Windows system executables that should ONLY match by exact full path (never filename-only).
const GENERIC_EXE_NAMES: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "explorer.exe",
    "rundll32.exe",
    "svchost.exe",
    "python.exe",
    "pythonw.exe",
    "node.exe",
    "java.exe",
    "javaw.exe",
    "dotnet.exe",
    "launcher.exe",
    "game.exe",
    "start.exe",
    "main.exe",
    "app.exe",
];

#[derive(Debug, Clone)]
pub struct RunningProcessSnapshot {
    pub full_paths: HashSet<String>,
    pub exe_names: HashSet<String>,
}

pub fn capture_running_processes(sys: &mut System) -> RunningProcessSnapshot {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );

    let mut full_paths = HashSet::new();
    let mut exe_names = HashSet::new();

    for proc_info in sys.processes().values() {
        let name = proc_info.name().to_string_lossy().to_ascii_lowercase();
        if !name.is_empty() {
            exe_names.insert(name);
        }
        if let Some(exe) = proc_info.exe() {
            let norm = exe
                .to_string_lossy()
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_ascii_lowercase();
            if !norm.is_empty() {
                if let Some(fname) = Path::new(&norm).file_name().and_then(|n| n.to_str()) {
                    exe_names.insert(fname.to_ascii_lowercase());
                }
                full_paths.insert(norm);
            }
        }
    }

    RunningProcessSnapshot {
        full_paths,
        exe_names,
    }
}

pub fn is_game_matching_snapshot(game: &Game, snapshot: &RunningProcessSnapshot) -> bool {
    let target_path = game
        .executable_path
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();

    // 1. Exact full executable path match (works for ANY executable including generic/test binaries!)
    if !target_path.is_empty() && snapshot.full_paths.contains(&target_path) {
        return true;
    }

    // 2. Any running executable located inside this game's install_dir matching known game executables
    let install_prefix = game
        .install_dir
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    if !install_prefix.is_empty() && install_prefix.len() > 4 {
        let prefix_slash = format!("{}\\", install_prefix);
        for running_path in &snapshot.full_paths {
            if running_path.starts_with(&prefix_slash) {
                if let Some(fname) = Path::new(running_path).file_name().and_then(|n| n.to_str()) {
                    let lower_fname = fname.to_ascii_lowercase();
                    if lower_fname == game.executable_name
                        || game.match_executables.iter().any(|m| m == &lower_fname)
                    {
                        return true;
                    }
                }
            }
        }
    }

    // 3. Unique non-generic filename match (catches games launched via Steam/Epic/desktop shortcuts
    //    even if Windows reports an alternate path casing or symlink)
    if !game.executable_name.is_empty()
        && !GENERIC_EXE_NAMES.contains(&game.executable_name.as_str())
        && snapshot.exe_names.contains(&game.executable_name)
    {
        return true;
    }

    for candidate in &game.match_executables {
        if !candidate.is_empty()
            && !GENERIC_EXE_NAMES.contains(&candidate.as_str())
            && snapshot.exe_names.contains(candidate)
        {
            return true;
        }
    }

    false
}

pub struct PlaytimeTracker {
    /// game_id -> (session_start_instant, last_counted_instant, fractional_remainder_ms)
    sessions: HashMap<String, (Instant, Instant, u128)>,
    last_persist: Instant,
    dirty: bool,
}

impl PlaytimeTracker {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
            last_persist: Instant::now(),
            dirty: false,
        }
    }

    /// Evaluate one monitoring tick against the given process snapshot.
    /// Increments playtime for every matching game even if launched directly outside Nexus.
    pub fn process_tick(
        &mut self,
        data: &mut AppData,
        snapshot: &RunningProcessSnapshot,
        now: Instant,
    ) -> (PlaytimeTickPayload, bool) {
        let mut active_ids = Vec::new();
        let mut updates = Vec::new();
        let mut should_persist_immediately = false;
        let utc_now = Utc::now().to_rfc3339();

        for game in &mut data.games {
            let matched = is_game_matching_snapshot(game, snapshot);
            if matched {
                active_ids.push(game.id.clone());
                let entry = self
                    .sessions
                    .entry(game.id.clone())
                    .or_insert_with(|| {
                        should_persist_immediately = true;
                        (now, now, 0)
                    });

                let delta_ms = now.saturating_duration_since(entry.1).as_millis() + entry.2;
                let whole_secs = (delta_ms / 1000) as u64;
                entry.2 = delta_ms % 1000;
                entry.1 = now;

                if whole_secs > 0 {
                    game.playtime_seconds = game.playtime_seconds.saturating_add(whole_secs);
                    self.dirty = true;
                }

                game.is_running = true;
                game.current_session_seconds = now.saturating_duration_since(entry.0).as_secs();
                game.last_played = Some(utc_now.clone());

                updates.push(ActiveGameProgress {
                    id: game.id.clone(),
                    title: game.title.clone(),
                    playtime_seconds: game.playtime_seconds,
                    current_session_seconds: game.current_session_seconds,
                    last_played: game.last_played.clone(),
                    is_running: true,
                });
            } else if let Some(entry) = self.sessions.remove(&game.id) {
                // Game just closed: flush remaining elapsed time and persist immediately
                let delta_ms = now.saturating_duration_since(entry.1).as_millis() + entry.2;
                let whole_secs = (delta_ms / 1000) as u64;
                if whole_secs > 0 {
                    game.playtime_seconds = game.playtime_seconds.saturating_add(whole_secs);
                }
                // Count at least 1 second if the user ran the game briefly
                let total_session = now.saturating_duration_since(entry.0).as_secs();
                if whole_secs == 0 && total_session == 0 && delta_ms >= 500 {
                    game.playtime_seconds = game.playtime_seconds.saturating_add(1);
                }
                game.is_running = false;
                game.current_session_seconds = 0;
                game.last_played = Some(utc_now.clone());
                self.dirty = true;
                should_persist_immediately = true;

                updates.push(ActiveGameProgress {
                    id: game.id.clone(),
                    title: game.title.clone(),
                    playtime_seconds: game.playtime_seconds,
                    current_session_seconds: 0,
                    last_played: game.last_played.clone(),
                    is_running: false,
                });
            } else {
                game.is_running = false;
                game.current_session_seconds = 0;
            }
        }

        // Persist every 5 seconds while playing or immediately when a session starts/stops
        let persisted = if should_persist_immediately
            || (self.dirty && now.saturating_duration_since(self.last_persist) >= Duration::from_secs(5))
        {
            if save_data(data).is_ok() {
                self.dirty = false;
                self.last_persist = now;
                true
            } else {
                false
            }
        } else {
            false
        };

        let payload = PlaytimeTickPayload {
            active_game_ids: active_ids,
            updates,
            total_monitored_games: data.games.len(),
            checked_at: utc_now,
        };

        (payload, persisted)
    }
}

/// Spawn the always-on background monitor thread for the Tauri desktop app.
pub fn spawn_background_monitor(app_handle: AppHandle, state: Arc<Mutex<AppData>>) {
    std::thread::spawn(move || {
        let mut sys = System::new();
        let mut tracker = PlaytimeTracker::new();

        loop {
            let poll_secs = {
                state
                    .lock()
                    .map(|d| d.settings.process_poll_interval_secs.clamp(1, 15))
                    .unwrap_or(2)
            };

            let snapshot = capture_running_processes(&mut sys);
            let tick_payload = {
                if let Ok(mut guard) = state.lock() {
                    let (payload, _) = tracker.process_tick(&mut guard, &snapshot, Instant::now());
                    Some(payload)
                } else {
                    None
                }
            };

            if let Some(payload) = tick_payload {
                let _ = app_handle.emit("playtime-tick", payload);
            }

            std::thread::sleep(Duration::from_secs(poll_secs));
        }
    });
}
