use crate::covers;
use crate::disks;
use crate::events::{AppEvent, EventBus};
use crate::icon_extract;
use crate::launcher;
use crate::models::{
    AddManualGameInput, AppData, AppSettings, BootstrapState, CoverCacheStats, DiskInfo, Game,
    GameCoverUpdatedPayload, ScanResult, UpdateGameInput,
};
use crate::scanner;
use crate::storage;
use crate::updater::{self, UpdateCheckOutcome};
use chrono::Utc;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct NexusBackend {
    pub state: Arc<Mutex<AppData>>,
    pub events: EventBus,
}

impl NexusBackend {
    pub fn new(initial: AppData, events: EventBus) -> Self {
        Self {
            state: Arc::new(Mutex::new(initial)),
            events,
        }
    }

    pub fn redact_settings(settings: &AppSettings) -> AppSettings {
        let mut safe = settings.clone();
        safe.steamgriddb_api_key = None;
        safe
    }

    /// Fast lock-scoped initial state read without blocking on Win32 disk IOCTLs.
    pub fn get_initial_state_fast(
        &self,
    ) -> Result<(Vec<Game>, AppSettings, Option<String>, String), String> {
        let data = self
            .state
            .lock()
            .map_err(|_| "Falha ao acessar estado da biblioteca.".to_string())?;
        Ok((
            data.games.clone(),
            Self::redact_settings(&data.settings),
            data.last_scan_at.clone(),
            storage::data_file_path().to_string_lossy().to_string(),
        ))
    }

    pub fn get_bootstrap_state(&self) -> Result<BootstrapState, String> {
        let (games, settings, last_scan_at, data_path) = self.get_initial_state_fast()?;
        let disks = disks::get_system_disks();
        Ok(BootstrapState {
            games,
            disks,
            settings,
            last_scan_at,
            data_path,
        })
    }

    pub fn get_disks(&self) -> Vec<DiskInfo> {
        disks::get_system_disks()
    }

    pub fn scan_games(&self) -> Result<ScanResult, String> {
        let (existing_games, settings) = {
            let guard = self
                .state
                .lock()
                .map_err(|_| "Falha ao ler biblioteca atual.".to_string())?;
            (guard.games.clone(), guard.settings.clone())
        };

        let (merged, newly_added, updated, sources_checked) =
            scanner::scan_all_local_games(&existing_games, &settings);
        let scanned_at = Utc::now().to_rfc3339();

        {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| "Falha ao atualizar biblioteca.".to_string())?;
            guard.games = merged.clone();
            guard.last_scan_at = Some(scanned_at.clone());
            storage::save_data(&guard)?;
        }

        if settings.auto_fetch_covers {
            covers::spawn_background_cover_sync(
                self.events.clone(),
                Arc::clone(&self.state),
                false,
            );
        }

        Ok(ScanResult {
            total_found: merged.len(),
            newly_added,
            updated,
            sources_checked,
            games: merged,
            scanned_at,
        })
    }

    pub fn add_manual_game(&self, input: AddManualGameInput) -> Result<Game, String> {
        let mut new_game = launcher::create_manual_game(input)?;

        if let Some(ref manual_src) = new_game.cover_path.clone() {
            if let Ok((cached_path, w, h)) = covers::store_manual_cover(&new_game.id, manual_src) {
                new_game.cover_path = Some(cached_path);
                new_game.cover_width = Some(w);
                new_game.cover_height = Some(h);
                new_game.cover_source = Some(format!("Manual ({}×{})", w, h));
                new_game.manual_cover = true;
            }
        }

        let auto_fetch = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;

            if let Some(existing) = guard
                .games
                .iter()
                .find(|g| g.executable_path.eq_ignore_ascii_case(&new_game.executable_path))
            {
                return Err(format!(
                    "Este executável já está na sua biblioteca como \"{}\".",
                    existing.title
                ));
            }

            guard.games.insert(0, new_game.clone());
            storage::save_data(&guard)?;
            guard.settings.auto_fetch_covers
        };

        if auto_fetch && !new_game.manual_cover {
            covers::spawn_background_cover_sync(
                self.events.clone(),
                Arc::clone(&self.state),
                false,
            );
        }

        Ok(new_game)
    }

    pub fn update_game(&self, input: UpdateGameInput) -> Result<Game, String> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;

        let game = guard
            .games
            .iter_mut()
            .find(|g| g.id == input.id)
            .ok_or_else(|| "Jogo não encontrado.".to_string())?;

        if let Some(title) = input.title {
            let t = title.trim();
            if !t.is_empty() {
                game.title = t.to_string();
                game.custom_title = true;
            }
        }
        if let Some(exe_path) = input.executable_path {
            let trimmed = exe_path.trim();
            if !trimmed.is_empty() {
                let p = Path::new(trimmed);
                if !p.exists() {
                    return Err(format!("Executável não encontrado: {}", trimmed));
                }
                game.executable_path = scanner::normalize_path(p);
                game.executable_name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !game.match_executables.contains(&game.executable_name) {
                    game.match_executables.push(game.executable_name.clone());
                }
                game.drive_letter = scanner::extract_drive_letter(&game.executable_path);
                game.is_installed = true;
                if game.cover_path.is_none() {
                    game.icon_data_url =
                        icon_extract::extract_exe_icon_data_url(&game.executable_path);
                }
            }
        }
        if let Some(category) = input.category {
            if !category.trim().is_empty() {
                game.category = category.trim().to_string();
            }
        }
        if let Some(cover) = input.cover_path {
            let trimmed = cover.trim();
            if trimmed.is_empty() {
                game.cover_path = None;
                game.cover_width = None;
                game.cover_height = None;
                game.cover_source = None;
                game.manual_cover = false;
            } else if game.cover_path.as_deref() != Some(trimmed) {
                let (stored, w, h) = covers::store_manual_cover(&game.id, trimmed)?;
                game.cover_path = Some(stored);
                game.cover_width = Some(w);
                game.cover_height = Some(h);
                game.cover_source = Some(format!("Manual ({}×{})", w, h));
                game.manual_cover = true;
            }
        }
        if let Some(hero) = input.hero_path {
            let trimmed = hero.trim();
            game.hero_path = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        if let Some(args) = input.launch_args {
            game.launch_args = args;
        }
        if let Some(fav) = input.is_favorite {
            game.is_favorite = fav;
        }

        let updated = game.clone();
        storage::save_data(&guard)?;
        Ok(updated)
    }

    pub fn set_manual_cover(&self, id: &str, image_path: &str) -> Result<Game, String> {
        let (stored_path, w, h) = covers::store_manual_cover(id, image_path)?;
        crate::clear_runtime_asset_cache();
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;
        let game = guard
            .games
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or_else(|| "Jogo não encontrado.".to_string())?;

        game.cover_path = Some(stored_path);
        game.cover_width = Some(w);
        game.cover_height = Some(h);
        game.cover_source = Some(format!("Manual ({}×{})", w, h));
        game.manual_cover = true;

        let updated = game.clone();
        storage::save_data(&guard)?;

        self.events.emit(AppEvent::CoverUpdated(GameCoverUpdatedPayload {
            game_id: updated.id.clone(),
            cover_path: updated.cover_path.clone(),
            hero_path: updated.hero_path.clone(),
            header_path: updated.header_path.clone(),
            cover_width: updated.cover_width,
            cover_height: updated.cover_height,
            cover_source: updated.cover_source.clone(),
            manual_cover: updated.manual_cover,
        }));

        Ok(updated)
    }

    pub fn clear_manual_cover(&self, id: &str) -> Result<Game, String> {
        crate::clear_runtime_asset_cache();
        let updated = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;
            let game = guard
                .games
                .iter_mut()
                .find(|g| g.id == id)
                .ok_or_else(|| "Jogo não encontrado.".to_string())?;

            game.manual_cover = false;
            game.cover_path = None;
            game.cover_width = None;
            game.cover_height = None;
            game.cover_source = None;

            let cloned = game.clone();
            storage::save_data(&guard)?;
            cloned
        };

        self.events.emit(AppEvent::CoverUpdated(GameCoverUpdatedPayload {
            game_id: updated.id.clone(),
            cover_path: None,
            hero_path: updated.hero_path.clone(),
            header_path: updated.header_path.clone(),
            cover_width: None,
            cover_height: None,
            cover_source: None,
            manual_cover: false,
        }));

        Ok(updated)
    }

    pub fn fetch_missing_covers(&self, force: bool) -> bool {
        covers::spawn_background_cover_sync(self.events.clone(), Arc::clone(&self.state), force)
    }

    pub fn fetch_game_cover(&self, id: &str, force: bool) -> Result<Game, String> {
        let (target_game, api_key) = {
            let guard = self
                .state
                .lock()
                .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;
            let g = guard
                .games
                .iter()
                .find(|g| g.id == id)
                .cloned()
                .ok_or_else(|| "Jogo não encontrado.".to_string())?;
            (g, guard.settings.steamgriddb_api_key.clone())
        };

        let resolved = covers::resolve_cover_for_game(&target_game, api_key.as_deref(), force)?;
        let Some(art) = resolved else {
            return Err(
                "Nenhuma capa de alta resolução oficial foi encontrada para este título."
                    .to_string(),
            );
        };

        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Falha ao atualizar biblioteca.".to_string())?;
        let game = guard
            .games
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or_else(|| "Jogo não encontrado.".to_string())?;

        covers::apply_resolved_cover(game, &art);
        crate::clear_runtime_asset_cache();
        let updated = game.clone();
        storage::save_data(&guard)?;

        self.events.emit(AppEvent::CoverUpdated(GameCoverUpdatedPayload {
            game_id: updated.id.clone(),
            cover_path: updated.cover_path.clone(),
            hero_path: updated.hero_path.clone(),
            header_path: updated.header_path.clone(),
            cover_width: updated.cover_width,
            cover_height: updated.cover_height,
            cover_source: updated.cover_source.clone(),
            manual_cover: updated.manual_cover,
        }));

        Ok(updated)
    }

    pub fn get_cover_cache_stats(&self) -> Result<CoverCacheStats, String> {
        let has_key = self
            .state
            .lock()
            .map_err(|_| "Falha ao ler configurações.".to_string())?
            .settings
            .steamgriddb_api_key
            .as_ref()
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false);
        Ok(covers::get_cache_stats(has_key))
    }

    pub fn clear_cover_cache(&self) -> Result<usize, String> {
        crate::clear_runtime_asset_cache();
        covers::clear_auto_cache()
    }

    pub fn set_steamgriddb_api_key(&self, api_key: &str) -> Result<bool, String> {
        let trimmed = api_key.trim().to_string();
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Falha ao salvar chave.".to_string())?;
        guard.settings.steamgriddb_api_key = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        let has_key = guard.settings.steamgriddb_api_key.is_some();
        storage::save_data(&guard)?;
        Ok(has_key)
    }

    pub fn toggle_favorite(&self, id: &str) -> Result<Game, String> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;
        let game = guard
            .games
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or_else(|| "Jogo não encontrado.".to_string())?;
        game.is_favorite = !game.is_favorite;
        let updated = game.clone();
        storage::save_data(&guard)?;
        Ok(updated)
    }

    pub fn remove_game(&self, id: &str) -> Result<(), String> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;
        let prev = guard.games.len();
        guard.games.retain(|g| g.id != id);
        if guard.games.len() == prev {
            return Err("Jogo não encontrado.".to_string());
        }
        storage::save_data(&guard)?;
        Ok(())
    }

    pub fn launch_game(&self, id: &str) -> Result<u32, String> {
        let game = {
            let guard = self
                .state
                .lock()
                .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;
            guard
                .games
                .iter()
                .find(|g| g.id == id)
                .cloned()
                .ok_or_else(|| "Jogo não encontrado.".to_string())?
        };

        let pid = launcher::launch_game_process(&game)?;

        if let Ok(mut guard) = self.state.lock() {
            if let Some(g) = guard.games.iter_mut().find(|g| g.id == id) {
                g.last_played = Some(Utc::now().to_rfc3339());
            }
            let _ = storage::save_data(&guard);
        }

        Ok(pid)
    }

    pub fn open_game_folder(&self, path: &str) -> Result<(), String> {
        launcher::open_in_explorer(path)
    }

    pub fn open_external_url(&self, url: &str) -> Result<(), String> {
        launcher::open_url(url)
    }

    pub fn check_for_updates_now(&self) -> Result<UpdateCheckOutcome, String> {
        let outcome = updater::check_github_latest_release()?;
        let now_iso = Utc::now().to_rfc3339();
        if let Ok(mut guard) = self.state.lock() {
            guard.settings.last_update_check_at = Some(now_iso);
            let _ = storage::save_data(&guard);
        }
        Ok(outcome)
    }

    pub fn skip_update_version(&self, version: &str) -> Result<(), String> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Falha ao salvar preferência de atualização.".to_string())?;
        guard.settings.skipped_update_version = Some(version.to_string());
        storage::save_data(&guard)?;
        Ok(())
    }

    pub fn update_settings(&self, mut next: AppSettings) -> Result<AppSettings, String> {
        next.interface.sanitize();
        if matches!(next.theme.as_str(), "dark" | "light" | "auto")
            && next.theme != next.interface.theme_mode
        {
            next.theme = next.interface.theme_mode.clone();
        }
        next.process_poll_interval_secs = next.process_poll_interval_secs.clamp(1, 30);

        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Falha ao salvar configurações.".to_string())?;

        // Preserve backend-only API key and updater tracking timestamps unless explicitly changed
        if next.steamgriddb_api_key.is_none() {
            next.steamgriddb_api_key = guard.settings.steamgriddb_api_key.clone();
        }
        if next.last_update_check_at.is_none() {
            next.last_update_check_at = guard.settings.last_update_check_at.clone();
        }
        if next.skipped_update_version.is_none() {
            next.skipped_update_version = guard.settings.skipped_update_version.clone();
        }

        let autostart_changed = guard.settings.start_with_windows != next.start_with_windows;
        guard.settings = next.clone();
        storage::save_data(&guard)?;
        drop(guard);

        if autostart_changed {
            let _ = launcher::set_windows_autostart(next.start_with_windows);
        }

        Ok(Self::redact_settings(&next))
    }

    pub fn get_initial_tab() -> Option<String> {
        std::env::var("NEXUS_INITIAL_TAB")
            .ok()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| {
                matches!(
                    s.as_str(),
                    "home" | "library" | "installed" | "favorites" | "settings" | "settings:interface"
                )
            })
    }
}
