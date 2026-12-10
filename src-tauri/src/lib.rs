pub mod covers;
pub mod disks;
pub mod icon_extract;
pub mod launcher;
pub mod models;
pub mod scanner;
pub mod storage;
pub mod tracker;

use chrono::Utc;
use models::{
    AddManualGameInput, AppData, AppSettings, BootstrapState, CoverCacheStats, DiskInfo, Game,
    GameCoverUpdatedPayload, ScanResult, UpdateGameInput,
};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

pub struct SharedState(pub Arc<Mutex<AppData>>);

fn redact_settings_for_frontend(settings: &AppSettings) -> AppSettings {
    let mut safe = settings.clone();
    // Never expose stored API keys to frontend JavaScript state
    safe.steamgriddb_api_key = None;
    safe
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, SharedState>) -> Result<BootstrapState, String> {
    let data = state
        .0
        .lock()
        .map_err(|_| "Falha ao acessar estado da biblioteca.".to_string())?;
    let disks = disks::get_system_disks();
    Ok(BootstrapState {
        games: data.games.clone(),
        disks,
        settings: redact_settings_for_frontend(&data.settings),
        last_scan_at: data.last_scan_at.clone(),
        data_path: storage::data_file_path().to_string_lossy().to_string(),
    })
}

#[tauri::command]
fn get_disks() -> Vec<DiskInfo> {
    disks::get_system_disks()
}

#[tauri::command]
fn scan_games(app: AppHandle, state: State<'_, SharedState>) -> Result<ScanResult, String> {
    let (existing_games, settings) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| "Falha ao ler biblioteca atual.".to_string())?;
        (guard.games.clone(), guard.settings.clone())
    };

    let (merged, newly_added, updated, sources_checked) =
        scanner::scan_all_local_games(&existing_games, &settings);
    let scanned_at = Utc::now().to_rfc3339();

    {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| "Falha ao atualizar biblioteca.".to_string())?;
        guard.games = merged.clone();
        guard.last_scan_at = Some(scanned_at.clone());
        storage::save_data(&guard)?;
    }

    if settings.auto_fetch_covers {
        covers::spawn_background_cover_sync(app, Arc::clone(&state.0), false);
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

#[tauri::command]
fn add_manual_game(
    app: AppHandle,
    state: State<'_, SharedState>,
    input: AddManualGameInput,
) -> Result<Game, String> {
    let mut new_game = launcher::create_manual_game(input)?;

    // If user selected a manual cover file, validate & copy into persistent cache
    if let Some(ref manual_src) = new_game.cover_path.clone() {
        if let Ok((cached_path, w, h)) = covers::store_manual_cover(&new_game.id, manual_src) {
            new_game.cover_path = Some(cached_path);
            new_game.cover_width = Some(w);
            new_game.cover_height = Some(h);
            new_game.cover_source = Some("Manual".to_string());
            new_game.manual_cover = true;
        }
    }

    let auto_fetch = {
        let mut guard = state
            .0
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
        covers::spawn_background_cover_sync(app, Arc::clone(&state.0), false);
    }

    Ok(new_game)
}

#[tauri::command]
fn update_game(state: State<'_, SharedState>, input: UpdateGameInput) -> Result<Game, String> {
    let mut guard = state
        .0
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
                game.icon_data_url = icon_extract::extract_exe_icon_data_url(&game.executable_path);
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
            game.cover_source = Some("Manual".to_string());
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

#[tauri::command]
fn set_manual_cover(
    app: AppHandle,
    state: State<'_, SharedState>,
    id: String,
    image_path: String,
) -> Result<Game, String> {
    let (stored_path, w, h) = covers::store_manual_cover(&id, &image_path)?;

    let mut guard = state
        .0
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

    let _ = app.emit(
        "game-cover-updated",
        GameCoverUpdatedPayload {
            game_id: updated.id.clone(),
            cover_path: updated.cover_path.clone(),
            hero_path: updated.hero_path.clone(),
            header_path: updated.header_path.clone(),
            cover_width: updated.cover_width,
            cover_height: updated.cover_height,
            cover_source: updated.cover_source.clone(),
            manual_cover: updated.manual_cover,
        },
    );

    Ok(updated)
}

#[tauri::command]
fn clear_manual_cover(
    app: AppHandle,
    state: State<'_, SharedState>,
    id: String,
) -> Result<Game, String> {
    let updated = {
        let mut guard = state
            .0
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

    let _ = app.emit(
        "game-cover-updated",
        GameCoverUpdatedPayload {
            game_id: updated.id.clone(),
            cover_path: None,
            hero_path: updated.hero_path.clone(),
            header_path: updated.header_path.clone(),
            cover_width: None,
            cover_height: None,
            cover_source: None,
            manual_cover: false,
        },
    );

    Ok(updated)
}

#[tauri::command]
fn fetch_missing_covers(
    app: AppHandle,
    state: State<'_, SharedState>,
    force: Option<bool>,
) -> bool {
    covers::spawn_background_cover_sync(app, Arc::clone(&state.0), force.unwrap_or(false))
}

#[tauri::command]
async fn fetch_game_cover(
    app: AppHandle,
    state: State<'_, SharedState>,
    id: String,
    force: Option<bool>,
) -> Result<Game, String> {
    let (target_game, api_key) = {
        let guard = state
            .0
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

    let force_flag = force.unwrap_or(true);
    let resolved = tauri::async_runtime::spawn_blocking(move || {
        covers::resolve_cover_for_game(&target_game, api_key.as_deref(), force_flag)
    })
    .await
    .map_err(|e| format!("Falha interna ao buscar capa: {}", e))??;

    let Some(res) = resolved else {
        return Err(
            "Nenhuma capa oficial de alta resolução (≥ 600×900) com correspondência confiável foi encontrada para este título."
                .to_string(),
        );
    };

    let updated = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| "Falha ao salvar capa na biblioteca.".to_string())?;
        let game = guard
            .games
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or_else(|| "Jogo não encontrado.".to_string())?;
        game.manual_cover = false;
        covers::apply_resolved_cover(game, &res);
        let cloned = game.clone();
        storage::save_data(&guard)?;
        cloned
    };

    let _ = app.emit(
        "game-cover-updated",
        GameCoverUpdatedPayload {
            game_id: updated.id.clone(),
            cover_path: updated.cover_path.clone(),
            hero_path: updated.hero_path.clone(),
            header_path: updated.header_path.clone(),
            cover_width: updated.cover_width,
            cover_height: updated.cover_height,
            cover_source: updated.cover_source.clone(),
            manual_cover: updated.manual_cover,
        },
    );

    Ok(updated)
}

#[tauri::command]
fn get_cover_cache_stats(state: State<'_, SharedState>) -> Result<CoverCacheStats, String> {
    let has_key = state
        .0
        .lock()
        .map(|g| {
            g.settings
                .steamgriddb_api_key
                .as_deref()
                .map(|k| !k.trim().is_empty())
                .unwrap_or(false)
        })
        .unwrap_or(false);
    Ok(covers::get_cache_stats(has_key))
}

#[tauri::command]
fn clear_cover_cache(state: State<'_, SharedState>) -> Result<usize, String> {
    let removed = covers::clear_auto_cache()?;
    let cache_dir_lower = covers::covers_cache_dir()
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();

    let mut guard = state
        .0
        .lock()
        .map_err(|_| "Falha ao atualizar biblioteca após limpar cache.".to_string())?;

    for g in &mut guard.games {
        if g.manual_cover {
            continue;
        }
        if let Some(ref cp) = g.cover_path {
            if cp.to_ascii_lowercase().starts_with(&cache_dir_lower) && !Path::new(cp).exists() {
                g.cover_path = None;
                g.cover_width = None;
                g.cover_height = None;
                g.cover_source = None;
            }
        }
        if let Some(ref hp) = g.hero_path {
            if hp.to_ascii_lowercase().starts_with(&cache_dir_lower) && !Path::new(hp).exists() {
                g.hero_path = None;
            }
        }
    }
    let _ = storage::save_data(&guard);
    Ok(removed)
}

#[tauri::command]
fn set_steamgriddb_api_key(state: State<'_, SharedState>, api_key: String) -> Result<bool, String> {
    let trimmed = api_key.trim().to_string();
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "Falha ao salvar chave local.".to_string())?;
    guard.settings.steamgriddb_api_key = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    };
    storage::save_data(&guard)?;
    Ok(guard.settings.steamgriddb_api_key.is_some())
}

#[tauri::command]
fn toggle_favorite(state: State<'_, SharedState>, id: String) -> Result<Game, String> {
    let mut guard = state
        .0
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

#[tauri::command]
fn remove_game(state: State<'_, SharedState>, id: String) -> Result<(), String> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "Falha ao acessar biblioteca.".to_string())?;

    let before = guard.games.len();
    guard.games.retain(|g| g.id != id);
    if guard.games.len() == before {
        return Err("Jogo não encontrado.".to_string());
    }
    storage::save_data(&guard)?;
    Ok(())
}

#[tauri::command]
fn launch_game(state: State<'_, SharedState>, id: String) -> Result<u32, String> {
    let game = {
        let guard = state
            .0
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

    {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| "Falha ao atualizar histórico.".to_string())?;
        if let Some(g) = guard.games.iter_mut().find(|g| g.id == id) {
            g.last_played = Some(Utc::now().to_rfc3339());
        }
        let _ = storage::save_data(&guard);
    }

    Ok(pid)
}

#[tauri::command]
fn open_game_folder(path: String) -> Result<(), String> {
    launcher::open_in_explorer(&path)
}

#[tauri::command]
fn update_settings(
    state: State<'_, SharedState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let (prev_autostart, preserved_key) = {
        state
            .0
            .lock()
            .map(|g| (g.settings.start_with_windows, g.settings.steamgriddb_api_key.clone()))
            .unwrap_or((false, None))
    };

    if settings.start_with_windows != prev_autostart {
        launcher::set_windows_autostart(settings.start_with_windows)?;
    }

    let mut clean = settings;
    clean.process_poll_interval_secs = clean.process_poll_interval_secs.clamp(1, 15);
    clean.interface.sanitize();
    // Keep legacy `theme` synchronized with `interface.theme_mode`
    if matches!(clean.theme.as_str(), "dark" | "light" | "auto")
        && clean.theme != clean.interface.theme_mode
    {
        clean.theme = clean.interface.theme_mode.clone();
    } else {
        clean.theme = clean.interface.theme_mode.clone();
    }
    // Preserve backend-only API key (never overwritten by frontend's redacted None)
    clean.steamgriddb_api_key = preserved_key;

    let mut guard = state
        .0
        .lock()
        .map_err(|_| "Falha ao salvar configurações.".to_string())?;
    guard.settings = clean.clone();
    storage::save_data(&guard)?;
    Ok(redact_settings_for_frontend(&clean))
}

#[tauri::command]
fn read_image_data_url(path: String) -> Result<String, String> {
    icon_extract::load_local_image_data_url(&path)
}

#[tauri::command]
fn get_running_status(state: State<'_, SharedState>) -> Result<Vec<String>, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "Falha ao consultar jogos ativos.".to_string())?;
    Ok(guard
        .games
        .iter()
        .filter(|g| g.is_running)
        .map(|g| g.id.clone())
        .collect())
}

#[tauri::command]
fn get_initial_tab() -> Option<String> {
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

fn acquire_single_instance_or_focus() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    let mutex_name: Vec<u16> = OsStr::new("Local\\NexusGameHub_SingleInstance_v1")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let title: Vec<u16> = OsStr::new("Nexus Game Hub")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            if !handle.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(handle);
            }
            return None;
        }
        Some(handle)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _instance_guard = match acquire_single_instance_or_focus() {
        Some(h) => h,
        None => return,
    };

    let mut initial_data = storage::load_data();

    if initial_data.settings.auto_scan_on_startup || initial_data.last_scan_at.is_none() {
        let (merged, _, _, _) =
            scanner::scan_all_local_games(&initial_data.games, &initial_data.settings);
        initial_data.games = merged;
        initial_data.last_scan_at = Some(Utc::now().to_rfc3339());
        let _ = storage::save_data(&initial_data);
    }

    let auto_fetch_covers = initial_data.settings.auto_fetch_covers;
    let shared = Arc::new(Mutex::new(initial_data));
    let shared_for_tracker = Arc::clone(&shared);
    let shared_for_covers = Arc::clone(&shared);
    let shared_for_close = Arc::clone(&shared);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(SharedState(shared))
        .setup(move |app| {
            // Start always-on background playtime monitor thread
            tracker::spawn_background_monitor(app.handle().clone(), shared_for_tracker);

            // Non-blocking background cover fetch for missing or low-res covers
            if auto_fetch_covers {
                covers::spawn_background_cover_sync(app.handle().clone(), shared_for_covers, false);
            }

            // Configure Windows System Tray icon & menu
            let open_item =
                MenuItem::with_id(app, "open", "Abrir Nexus Game Hub", true, None::<&str>)?;
            let scan_item =
                MenuItem::with_id(app, "scan", "Escanear Jogos Locais", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Sair do Nexus", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &scan_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Nexus Game Hub — Monitorando tempo de jogo")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                    "scan" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                        let _ = app.emit("tray-request-scan", ());
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);

            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize_to_tray = shared_for_close
                    .lock()
                    .map(|d| d.settings.minimize_to_tray)
                    .unwrap_or(false);
                if minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            get_disks,
            scan_games,
            add_manual_game,
            update_game,
            set_manual_cover,
            clear_manual_cover,
            fetch_missing_covers,
            fetch_game_cover,
            get_cover_cache_stats,
            clear_cover_cache,
            set_steamgriddb_api_key,
            toggle_favorite,
            remove_game,
            launch_game,
            open_game_folder,
            update_settings,
            read_image_data_url,
            get_running_status,
            get_initial_tab,
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao executar Nexus Game Hub");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GameSource, InterfaceSettings};
    use std::process::Command;
    use std::time::{Duration, Instant};
    use sysinfo::System;

    #[test]
    fn test_real_disks_detection() {
        let detected = disks::get_system_disks();
        println!("[TEST DISKS] Detectados {} disco(s):", detected.len());
        for d in &detected {
            println!(
                "  - {} ({}) [{}] | Livre: {:.2} GB / Total: {:.2} GB ({:.1}% usado)",
                d.disk_type,
                d.letter,
                d.label,
                d.free_bytes as f64 / 1073741824.0,
                d.total_bytes as f64 / 1073741824.0,
                d.used_percent
            );
        }
        assert!(!detected.is_empty(), "Deve detectar ao menos o disco C:");
        let c_drive = detected.iter().find(|d| d.letter == "C:");
        assert!(c_drive.is_some(), "Disco C: deve estar presente");
        let c = c_drive.unwrap();
        assert!(c.total_bytes > 10_000_000_000, "Total do C: deve ser > 10 GB");
        assert!(c.free_bytes <= c.total_bytes, "Livre não pode exceder total");
        assert!(c.disk_type == "SSD" || c.disk_type == "HD");
    }

    #[test]
    fn test_local_scanner_no_fake_games() {
        let settings = AppSettings::default();
        let (games, newly_added, _, sources) = scanner::scan_all_local_games(&[], &settings);
        println!(
            "[TEST SCANNER] Fontes: {:?} | Encontrados: {} jogos reais ({} novos)",
            sources,
            games.len(),
            newly_added
        );
        assert!(sources.contains(&"Steam".to_string()));
        for g in &games {
            assert!(
                Path::new(&g.executable_path).exists(),
                "Todo jogo detectado precisa ter executável real existente: {} -> {}",
                g.title,
                g.executable_path
            );
        }
    }

    #[test]
    fn test_interface_customization_persistence_and_sanitization() {
        let temp_dir =
            std::env::temp_dir().join(format!("nexus_ui_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        std::env::set_var("NEXUS_DATA_DIR", &temp_dir);

        let mut settings = AppSettings::default();
        settings.interface = InterfaceSettings {
            theme_mode: "auto".to_string(),
            accent_color: "#0891b2".to_string(),
            surface_preset: "glacier".to_string(),
            custom_surface_color: "#0b2a4a".to_string(),
            glass_opacity: 0.68,
            glass_blur_px: 24,
            border_radius_px: 18,
            font_scale_pct: 108,
            card_size_px: 210,
            cover_aspect: "2:3".to_string(),
        };
        settings.theme = "auto".to_string();

        let data = AppData {
            version: 2,
            games: Vec::new(),
            settings: settings.clone(),
            last_scan_at: None,
        };
        storage::save_data(&data).expect("Deve salvar personalização");

        let reloaded = storage::load_data();
        assert_eq!(reloaded.settings.interface, settings.interface);
        assert_eq!(reloaded.settings.theme, "auto");

        // Verify out-of-range sanitization
        let mut wild = InterfaceSettings {
            theme_mode: "invalid".to_string(),
            accent_color: "not-a-hex".to_string(),
            surface_preset: "purple".to_string(),
            custom_surface_color: "bad".to_string(),
            glass_opacity: 5.0,
            glass_blur_px: 999,
            border_radius_px: 100,
            font_scale_pct: 500,
            card_size_px: 999,
            cover_aspect: "99:1".to_string(),
        };
        wild.sanitize();
        assert_eq!(wild.theme_mode, "dark");
        assert_eq!(wild.accent_color, "#1261d1");
        assert_eq!(wild.surface_preset, "ocean");
        assert_eq!(wild.glass_opacity, 0.90);
        assert_eq!(wild.glass_blur_px, 32);
        assert_eq!(wild.border_radius_px, 24);
        assert_eq!(wild.font_scale_pct, 120);
        assert_eq!(wild.card_size_px, 240);
        assert_eq!(wild.cover_aspect, "2:3");

        std::env::remove_var("NEXUS_DATA_DIR");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_cover_online_fetch_quality_cache_fallback_and_manual_override() {
        let temp_dir =
            std::env::temp_dir().join(format!("nexus_covers_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        std::env::set_var("NEXUS_DATA_DIR", &temp_dir);

        // 1. Validate strict title matcher prevents hallucinated matches
        assert!(covers::title_match_score("Fortnite", "Fortnite") >= 0.99);
        assert_eq!(
            covers::title_match_score("Fortnite", "Fortnite - Frozen Legends Pack"),
            0.0
        );
        assert_eq!(
            covers::title_match_score("Minecraft Launcher", "Minecraft Legends"),
            0.0
        );
        assert!(covers::title_match_score("GTAV Enhanced", "Grand Theft Auto V Enhanced") >= 0.99);
        assert_eq!(covers::title_match_score("DEATHLOOP", "Burnhouse Lane"), 0.0);

        // 2. Validate portrait image validator rejects tiny/corrupt images
        assert!(covers::validate_portrait_image(b"not an image").is_err());
        let tiny_img = image::RgbaImage::new(200, 300);
        let mut tiny_buf = std::io::Cursor::new(Vec::new());
        tiny_img
            .write_to(&mut tiny_buf, image::ImageFormat::Png)
            .unwrap();
        assert!(
            covers::validate_portrait_image(&tiny_buf.into_inner()).is_err(),
            "Deve rejeitar capas menores que 600x900"
        );

        let make_game = |id: &str, title: &str, source: GameSource| Game {
            id: id.to_string(),
            title: title.to_string(),
            executable_path: String::new(),
            executable_name: String::new(),
            match_executables: Vec::new(),
            install_dir: String::new(),
            source,
            source_id: None,
            category: "Ação".to_string(),
            playtime_seconds: 0,
            last_played: None,
            added_at: Utc::now().to_rfc3339(),
            size_bytes: 0,
            drive_letter: None,
            is_favorite: false,
            is_installed: true,
            cover_path: None,
            hero_path: None,
            header_path: None,
            cover_width: None,
            cover_height: None,
            cover_source: None,
            manual_cover: false,
            icon_data_url: None,
            launch_args: String::new(),
            custom_title: false,
            is_running: false,
            current_session_seconds: 0,
        };

        // 3. Real online fetch for Fortnite (Microsoft Store 1440x2160), DEATHLOOP (Steam 1200x1800), GTAV Enhanced (Steam 1200x1800), Minecraft Launcher (MS 1440x2160)
        for (id, title, src) in [
            ("local:fortnite", "Fortnite", GameSource::LocalFolder),
            ("local:deathloop", "DEATHLOOP", GameSource::LocalFolder),
            ("rockstar:gtav", "GTAV Enhanced", GameSource::Rockstar),
            ("xbox:minecraft", "Minecraft Launcher", GameSource::Xbox),
        ] {
            let game = make_game(id, title, src);
            let res = covers::resolve_cover_for_game(&game, None, false)
                .expect("Consulta online não deve falhar com erro fatal")
                .unwrap_or_else(|| panic!("Deveria encontrar capa oficial para {}", title));

            let w = res.cover_width.unwrap_or(0);
            let h = res.cover_height.unwrap_or(0);
            println!(
                "[TEST COVER] {} -> {}x{} ({}) | from_cache={} | file={:?}",
                title, w, h, res.source, res.from_cache, res.cover_path
            );
            assert!(
                w >= 600 && h >= 900,
                "Capa de {} deve ter >= 600x900, obteve {}x{}",
                title,
                w,
                h
            );
            assert!(
                Path::new(res.cover_path.as_ref().unwrap()).exists(),
                "Arquivo em cache deve existir"
            );

            // 4. Second fetch MUST hit local disk cache without redownloading
            let cached = covers::resolve_cover_for_game(&game, None, false)
                .unwrap()
                .unwrap();
            assert!(
                cached.from_cache,
                "Segunda busca de {} deve reutilizar o cache local",
                title
            );
        }

        // 5. Fallback test: nonexistent custom game MUST NOT hallucinate a random cover
        let unknown = make_game(
            "manual:nonexistent_xyz",
            "XyZ_JogoInexistente_Teste_99481",
            GameSource::Manual,
        );
        let unknown_res = covers::resolve_cover_for_game(&unknown, None, false).unwrap();
        assert!(
            unknown_res.is_none(),
            "Jogo inexistente deve cair no fallback sem inventar correspondência"
        );

        // 6. Manual cover replacement test
        let manual_img_path = temp_dir.join("custom_poster.png");
        let valid_poster = image::RgbaImage::new(600, 900);
        valid_poster.save(&manual_img_path).unwrap();
        let (stored_path, mw, mh) = covers::store_manual_cover(
            "local:fortnite",
            &manual_img_path.to_string_lossy(),
        )
        .expect("Deve armazenar capa manual válida");
        assert_eq!((mw, mh), (600, 900));
        assert!(Path::new(&stored_path).exists());

        let mut manual_game = make_game("local:fortnite", "Fortnite", GameSource::LocalFolder);
        manual_game.manual_cover = true;
        manual_game.cover_path = Some(stored_path);
        assert!(
            !covers::game_needs_cover_resolution(&manual_game, false),
            "Capa manual não deve ser sobrescrita automaticamente"
        );

        std::env::remove_var("NEXUS_DATA_DIR");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_manual_add_launch_and_direct_playtime_tracking() {
        let temp_dir = std::env::temp_dir().join(format!("nexus_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        std::env::set_var("NEXUS_DATA_DIR", &temp_dir);

        let test_exe = temp_dir.join("nexus_test_game_sim.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &test_exe).unwrap();

        let manual = launcher::create_manual_game(AddManualGameInput {
            title: "Nexus Test Game".to_string(),
            executable_path: test_exe.to_string_lossy().to_string(),
            category: Some("Ação".to_string()),
            cover_path: None,
            launch_args: Some("127.0.0.1 -n 5".to_string()),
        })
        .expect("Deve criar jogo manual válido");

        let mut app_data = AppData::default();
        app_data.games.push(manual.clone());
        storage::save_data(&app_data).expect("Deve persistir library.json");

        let pid = launcher::launch_game_process(&manual).expect("Deve iniciar executável pelo Nexus");
        assert!(pid > 0);
        std::thread::sleep(Duration::from_millis(400));
        let _ = Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .output();
        std::thread::sleep(Duration::from_millis(300));

        let mut direct_child = Command::new(&test_exe)
            .args(["127.0.0.1", "-n", "6"])
            .spawn()
            .expect("Deve iniciar jogo diretamente fora do Nexus");

        let mut sys = System::new();
        let mut tracker = tracker::PlaytimeTracker::new();

        for _ in 0..4 {
            let snap = tracker::capture_running_processes(&mut sys);
            let (payload, _) = tracker.process_tick(&mut app_data, &snap, Instant::now());
            assert!(
                payload.active_game_ids.contains(&manual.id),
                "Tracker deve detectar processo aberto diretamente fora do Nexus!"
            );
            std::thread::sleep(Duration::from_millis(900));
        }

        let _ = direct_child.kill();
        let _ = direct_child.wait();
        std::thread::sleep(Duration::from_millis(300));

        let snap_after = tracker::capture_running_processes(&mut sys);
        let (payload_after, persisted) =
            tracker.process_tick(&mut app_data, &snap_after, Instant::now());
        assert!(!payload_after.active_game_ids.contains(&manual.id));
        assert!(persisted, "Deve persistir automaticamente ao encerrar sessão");

        let reloaded = storage::load_data();
        let saved_game = reloaded.games.iter().find(|g| g.id == manual.id).unwrap();
        assert!(saved_game.playtime_seconds >= 2);
        assert!(saved_game.last_played.is_some());

        std::env::remove_var("NEXUS_DATA_DIR");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
