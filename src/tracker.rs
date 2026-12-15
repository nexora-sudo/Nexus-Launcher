use crate::events::{AppEvent, EventBus};
use crate::models::{ActiveGameProgress, AppData, Game, PlaytimeTickPayload};
use crate::storage::save_data;
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};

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

#[derive(Debug, Clone, Default)]
pub struct RunningProcessSnapshot {
    pub full_paths: HashSet<String>,
    pub exe_names: HashSet<String>,
}

fn query_process_full_path_lower(pid: u32, buf: &mut [u16; 1024]) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return None;
        }
        let mut s = String::from_utf16_lossy(&buf[..len as usize]);
        if s.contains('/') {
            s = s.replace('/', "\\");
        }
        while s.ends_with('\\') {
            s.pop();
        }
        s.make_ascii_lowercase();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

/// Fast native Win32 process snapshot using Toolhelp32 (zero `sysinfo`, zero `rayon` thread pool).
/// When `watched_names` is `Some`, only processes whose executable filename is in the watched set
/// incur an `OpenProcess`/`QueryFullProcessImageNameW` call — keeping idle CPU near 0%.
pub fn capture_running_processes_filtered(
    watched_names: Option<&HashSet<String>>,
) -> RunningProcessSnapshot {
    let mut full_paths = HashSet::new();
    let mut exe_names = HashSet::new();

    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return RunningProcessSnapshot::default();
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        let mut path_buf = [0u16; 1024];
        let mut name_scratch = String::with_capacity(64);

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let nul_pos = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());

                name_scratch.clear();
                for ch in std::char::decode_utf16(entry.szExeFile[..nul_pos].iter().copied()) {
                    if let Ok(c) = ch {
                        name_scratch.push(c.to_ascii_lowercase());
                    }
                }

                if !name_scratch.is_empty() {
                    let is_relevant = match watched_names {
                        Some(set) => set.contains(&name_scratch),
                        None => true,
                    };

                    if is_relevant {
                        exe_names.insert(name_scratch.clone());
                        if let Some(full) =
                            query_process_full_path_lower(entry.th32ProcessID, &mut path_buf)
                        {
                            if let Some(fname) =
                                Path::new(&full).file_name().and_then(|n| n.to_str())
                            {
                                if fname != name_scratch {
                                    exe_names.insert(fname.to_string());
                                }
                            }
                            full_paths.insert(full);
                        }
                    }
                }

                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snap);
    }

    RunningProcessSnapshot {
        full_paths,
        exe_names,
    }
}

/// Capture all running processes (used in unit tests and diagnostic helpers).
pub fn capture_running_processes() -> RunningProcessSnapshot {
    capture_running_processes_filtered(None)
}

fn normalize_lower_path(raw: &str) -> String {
    let mut s = if raw.contains('/') {
        raw.replace('/', "\\")
    } else {
        raw.to_string()
    };
    while s.ends_with('\\') {
        s.pop();
    }
    s.make_ascii_lowercase();
    s
}

pub fn build_watched_exe_set(games: &[Game]) -> HashSet<String> {
    let mut set = HashSet::with_capacity(games.len() * 2);
    for g in games {
        if !g.executable_name.is_empty() {
            set.insert(g.executable_name.to_ascii_lowercase());
        }
        for m in &g.match_executables {
            if !m.is_empty() {
                set.insert(m.to_ascii_lowercase());
            }
        }
    }
    set
}

pub fn is_game_matching_snapshot(game: &Game, snapshot: &RunningProcessSnapshot) -> bool {
    if snapshot.exe_names.is_empty() && snapshot.full_paths.is_empty() {
        return false;
    }

    // Fast pre-check: if neither primary exe nor any match_executables is running by filename, skip path checks
    let name_hit = (!game.executable_name.is_empty()
        && snapshot.exe_names.contains(&game.executable_name))
        || game
            .match_executables
            .iter()
            .any(|m| !m.is_empty() && snapshot.exe_names.contains(m));

    if !name_hit && snapshot.full_paths.is_empty() {
        return false;
    }

    if !game.executable_path.is_empty() {
        let target_path = normalize_lower_path(&game.executable_path);
        if !target_path.is_empty() && snapshot.full_paths.contains(&target_path) {
            return true;
        }
    }

    if !game.install_dir.is_empty() && game.install_dir.len() > 4 && !snapshot.full_paths.is_empty()
    {
        let mut prefix_slash = normalize_lower_path(&game.install_dir);
        prefix_slash.push('\\');
        for running_path in &snapshot.full_paths {
            if running_path.starts_with(&prefix_slash) {
                if let Some(fname) = Path::new(running_path).file_name().and_then(|n| n.to_str()) {
                    if fname == game.executable_name
                        || game.match_executables.iter().any(|m| m == fname)
                    {
                        return true;
                    }
                }
            }
        }
    }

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

    pub fn process_tick(
        &mut self,
        data: &mut AppData,
        snapshot: &RunningProcessSnapshot,
        now: Instant,
    ) -> (PlaytimeTickPayload, bool) {
        // Ultra-fast idle path: zero matched processes and zero active sessions -> zero allocations/I/O
        if snapshot.exe_names.is_empty()
            && snapshot.full_paths.is_empty()
            && self.sessions.is_empty()
        {
            return (
                PlaytimeTickPayload {
                    active_game_ids: Vec::new(),
                    updates: Vec::new(),
                    total_monitored_games: data.games.len(),
                    checked_at: String::new(),
                },
                false,
            );
        }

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
                let delta_ms = now.saturating_duration_since(entry.1).as_millis() + entry.2;
                let whole_secs = (delta_ms / 1000) as u64;
                if whole_secs > 0 {
                    game.playtime_seconds = game.playtime_seconds.saturating_add(whole_secs);
                }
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

        let persisted = if should_persist_immediately
            || (self.dirty
                && now.saturating_duration_since(self.last_persist) >= Duration::from_secs(15))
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

fn games_watch_signature(games: &[Game]) -> u64 {
    let mut h: u64 = games.len() as u64;
    for g in games {
        h = h
            .wrapping_mul(1099511628211)
            .wrapping_add(g.executable_name.len() as u64)
            .wrapping_add(g.match_executables.len() as u64);
        for b in g.executable_name.as_bytes() {
            h = h.wrapping_mul(1099511628211) ^ (*b as u64);
        }
    }
    h
}

/// Spawn the always-on background monitor thread for the pure-Rust desktop app.
pub fn spawn_background_monitor(bus: EventBus, state: Arc<Mutex<AppData>>) {
    std::thread::spawn(move || {
        let mut tracker = PlaytimeTracker::new();
        let mut cached_sig: u64 = u64::MAX;
        let mut watched_names: HashSet<String> = HashSet::new();
        let mut prev_had_active = false;

        loop {
            let poll_secs = {
                match state.lock() {
                    Ok(d) => {
                        let sig = games_watch_signature(&d.games);
                        if sig != cached_sig {
                            watched_names = build_watched_exe_set(&d.games);
                            cached_sig = sig;
                        }
                        d.settings.process_poll_interval_secs.clamp(1, 30)
                    }
                    Err(_) => 2,
                }
            };

            if !watched_names.is_empty() || prev_had_active {
                let snapshot = capture_running_processes_filtered(Some(&watched_names));
                let has_candidates = !snapshot.exe_names.is_empty()
                    || !snapshot.full_paths.is_empty()
                    || prev_had_active;

                if has_candidates {
                    let tick_payload = {
                        if let Ok(mut guard) = state.lock() {
                            let (payload, _) =
                                tracker.process_tick(&mut guard, &snapshot, Instant::now());
                            Some(payload)
                        } else {
                            None
                        }
                    };

                    if let Some(payload) = tick_payload {
                        let now_active = !payload.active_game_ids.is_empty();
                        // Only wake the UI when a game is actively running, just started, or just stopped
                        if now_active || !payload.updates.is_empty() || prev_had_active {
                            prev_had_active = now_active;
                            bus.emit(AppEvent::PlaytimeTick(payload));
                        }
                    }
                }
            }

            std::thread::sleep(Duration::from_secs(poll_secs));
        }
    });
}
